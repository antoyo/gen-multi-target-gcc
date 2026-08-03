//! The phase framework: each phase plans a sequence of commits; `apply`
//! replays them onto the work branch with per-commit gates, recording state
//! for resume.

mod p00_preparation;
mod p01_configure;
mod p02_registry;
mod p03_accessors;
mod p04_md_hooks;
mod p05_superset;
mod p06_options;
mod p07_build;
mod p08_activate;
mod p09_driver;
mod p10_docs;
mod p11_jit;
mod p12_porting;

use crate::changelog::{self, ChangeLogLocations};
use crate::config::Config;
use crate::engine::{self, Transform};
use crate::error::{Error, Result};
use crate::gates;
use crate::gitio::Git;
use crate::state::{self, AppliedCommit};

/// One planned commit: metadata plus the transforms that produce it.
pub struct CommitPlan {
    /// Stable review identifier: `<phase>/<NN>-<slug>`.
    pub slug: String,
    /// Commit title (first line).
    pub title: String,
    /// Free-text paragraphs between the title and the ChangeLog blocks.
    pub body: Vec<String>,
    pub transforms: Vec<Transform>,
    /// Baseline artifacts this commit legitimately changes in a default
    /// build (e.g. a target-insns.def entry changes insn-target-def.h).
    /// The byte-identity tiers accept differences in exactly these.
    pub changes_artifacts: Vec<&'static str>,
    /// check_GNU_style.py error titles this commit explicitly allows
    /// (false positives inside string literals).
    pub style_allowances: Vec<&'static str>,
}

pub trait Phase {
    /// Stable phase identifier (e.g. `p00-prep`).
    fn id(&self) -> &'static str;
    fn title(&self) -> &'static str;
    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>>;
}

/// All phases, in series order.
pub fn registry() -> Vec<Box<dyn Phase>> {
    vec![
        Box::new(p00_preparation::Preparation),
        Box::new(p01_configure::ConfigurePlumbing),
        Box::new(p02_registry::RegistrySkeleton),
        Box::new(p03_accessors::Accessors),
        Box::new(p04_md_hooks::MdHooks),
        Box::new(p06_options::Options),
        Box::new(p05_superset::Superset),
        Box::new(p07_build::MultiTargetBuild),
        Box::new(p08_activate::Activation),
        Box::new(p09_driver::Driver),
        Box::new(p10_docs::Documentation),
        Box::new(p11_jit::Jit),
        Box::new(p12_porting::Porting),
    ]
}

/// Which phases to apply.
pub enum Selector {
    One(String),
    Through(String),
    All,
}

impl Selector {
    fn includes(&self, id: &str, reached_end: &mut bool) -> bool {
        match self {
            Selector::All => true,
            Selector::One(wanted) => wanted == id,
            Selector::Through(last) => {
                if *reached_end {
                    return false;
                }
                if last == id {
                    *reached_end = true;
                }
                true
            }
        }
    }
}

/// Prepare the work branch: repository must be clean; create the branch at
/// the pinned base revision if missing; check it out.
fn prepare_branch(config: &Config, git: &Git) -> Result<()> {
    if !git.is_repo() {
        return Err(Error::other(format!(
            "{} is not a git repository",
            config.gcc_directory.display()
        )));
    }
    if !git.is_clean()? {
        return Err(Error::other(format!(
            "{} has uncommitted changes; commit or stash them first (apply never auto-stashes)",
            config.gcc_directory.display()
        )));
    }
    if !git.branch_exists(&config.branch) {
        git.create_branch(&config.branch, &config.base_revision)?;
        println!(
            "created branch {} at {}",
            config.branch,
            &config.base_revision[..12.min(config.base_revision.len())]
        );
    }
    let current = git.current_branch()?;
    if current != config.branch {
        git.checkout(&config.branch)?;
        println!("checked out {}", config.branch);
    }
    Ok(())
}

/// Is the recorded commit still present on the branch?
/// The union of `changes_artifacts` over every commit that is applied on
/// the current branch: the byte-identity tiers accept differences in
/// exactly these baseline artifacts.
pub fn expected_artifact_changes(config: &Config) -> Result<Vec<String>> {
    let git = Git::new(&config.gcc_directory);
    let applied_state = state::load(&state::state_path(config))?;
    let mut names: Vec<String> = Vec::new();
    for phase in registry() {
        for commit_plan in phase.plan(config)? {
            let state_entry =
                applied_state.commits.iter().find(|entry| entry.slug == commit_plan.slug);
            if !already_applied(&git, state_entry) {
                continue;
            }
            for name in &commit_plan.changes_artifacts {
                if !names.iter().any(|existing| existing == name) {
                    names.push((*name).to_string());
                }
            }
        }
    }
    Ok(names)
}

fn already_applied(git: &Git, state_entry: Option<&AppliedCommit>) -> bool {
    let Some(entry) = state_entry else { return false };
    if entry.sha.is_empty() {
        return false;
    }
    crate::shexec::run(
        git.directory(),
        "git",
        &["merge-base", "--is-ancestor", &entry.sha, "HEAD"],
    )
    .map(|captured| captured.success())
    .unwrap_or(false)
}

/// Apply the selected phases as commits on the work branch.
pub fn apply(config: &Config, selector: &Selector, dry_run: bool) -> Result<()> {
    let git = Git::new(&config.gcc_directory);
    prepare_branch(config, &git)?;

    let locations = ChangeLogLocations::load(&config.gcc_directory)?;
    let state_path = state::state_path(config);
    let mut applied_state = state::load(&state_path)?;
    if applied_state.base_revision.is_empty() {
        applied_state.base_revision = config.base_revision.clone();
    } else if applied_state.base_revision != config.base_revision {
        return Err(Error::other(format!(
            "state was recorded against base {} but config pins {} — run `reset` or `rebase`",
            applied_state.base_revision, config.base_revision
        )));
    }

    let mut reached_end = false;
    let mut applied_now = 0usize;
    for phase in registry() {
        if !selector.includes(phase.id(), &mut reached_end) {
            continue;
        }
        println!("phase {} — {}", phase.id(), phase.title());
        for commit_plan in phase.plan(config)? {
            let state_entry =
                applied_state.commits.iter().find(|entry| entry.slug == commit_plan.slug);
            if already_applied(&git, state_entry) {
                println!("  {} already applied ({})", commit_plan.slug, &state_entry.unwrap().sha[..12]);
                continue;
            }

            println!("  applying {}", commit_plan.slug);
            // On any failure below, restore a clean worktree before
            // propagating: a half-applied tree would block the next run.
            let attempt = apply_one_commit(config, &git, &locations, phase.id(), &commit_plan, dry_run);
            let sha = match attempt {
                Ok(outcome) => outcome,
                Err(error) => {
                    let _ = git.reset_hard("HEAD");
                    eprintln!("  (worktree reset to HEAD after failure)");
                    return Err(error);
                }
            };
            let Some(sha) = sha else { continue }; // dry run
            let tree = git.tree_hash(&sha)?;
            println!("  committed {} as {}", commit_plan.slug, &sha[..12]);

            applied_state.commits.retain(|entry| entry.slug != commit_plan.slug);
            applied_state.commits.push(AppliedCommit { slug: commit_plan.slug.clone(), sha, tree });
            state::save(&state_path, &applied_state)?;
            applied_now += 1;
        }
    }
    if !dry_run {
        println!("done: {applied_now} commit(s) applied");
    }
    Ok(())
}

/// Apply, gate, and (unless dry-run) commit one planned commit. Returns the
/// new sha, or None for a dry run.
fn apply_one_commit(
    config: &Config,
    git: &Git,
    locations: &ChangeLogLocations,
    phase_id: &str,
    commit_plan: &CommitPlan,
    dry_run: bool,
) -> Result<Option<String>> {
    for transform in &commit_plan.transforms {
        engine::apply_transform(&config.gcc_directory, transform, phase_id)?;
    }
    git.add_all()?;

    // Style gate over the staged diff of C/C++-family sources only:
    // check_GNU_style.py targets GNU C style; shell fragments (config.gcc),
    // m4 (configure.ac), texinfo, and regenerated files would false-positive.
    let log_entries: Vec<engine::LogEntry> = commit_plan
        .transforms
        .iter()
        .flat_map(|transform| transform.log.iter().cloned())
        .collect();
    let style_paths: Vec<String> = log_entries
        .iter()
        .filter(|entry| entry.what.trim() != "Regenerate.")
        .filter(|entry| {
            matches!(
                entry.file.extension().and_then(|extension| extension.to_str()),
                Some("c" | "cc" | "h" | "def")
            )
        })
        .map(|entry| entry.file.to_string_lossy().into_owned())
        .collect();
    if !style_paths.is_empty() {
        let mut diff_arguments = vec!["diff", "--cached", "--"];
        for path in &style_paths {
            diff_arguments.push(path);
        }
        let style_diff = crate::shexec::check(git.directory(), "git", &diff_arguments)?;
        gates::style_gate(config, &commit_plan.slug, &style_diff,
                          &commit_plan.style_allowances)?;
    }

    let message = changelog::build_message(
        locations,
        &commit_plan.title,
        &commit_plan.body,
        &log_entries,
        &config.co_authors,
    )?;

    if dry_run {
        let full_diff = git.staged_diff()?;
        println!("--- dry run: {} ---", commit_plan.slug);
        println!("{message}");
        println!("{full_diff}");
        git.reset_hard("HEAD")?;
        return Ok(None);
    }

    let sha = git.commit(&message)?;
    if let Err(gate_error) = gates::changelog_gate(config, &commit_plan.slug, "HEAD") {
        git.reset_hard("HEAD~1")?;
        return Err(gate_error);
    }
    Ok(Some(sha))
}

/// Print the phase/commit table with applied status.
pub fn plan_table(config: &Config) -> Result<()> {
    let git = Git::new(&config.gcc_directory);
    let applied_state = state::load(&state::state_path(config))?;
    for phase in registry() {
        println!("{} — {}", phase.id(), phase.title());
        for commit_plan in phase.plan(config)? {
            let state_entry =
                applied_state.commits.iter().find(|entry| entry.slug == commit_plan.slug);
            let status = if already_applied(&git, state_entry) {
                format!("applied {}", &state_entry.unwrap().sha[..12])
            } else {
                "pending".to_string()
            };
            println!("  [{status:>20}] {}  {}", commit_plan.slug, commit_plan.title);
        }
    }
    Ok(())
}

/// Reset the work branch to the base revision and clear the state.
pub fn reset(config: &Config) -> Result<()> {
    let git = Git::new(&config.gcc_directory);
    prepare_branch(config, &git)?;
    git.reset_hard(&config.base_revision)?;
    let state_path = state::state_path(config);
    if state_path.exists() {
        std::fs::remove_file(&state_path).map_err(|error| Error::io(&state_path, error))?;
    }
    println!(
        "reset {} to {}",
        config.branch,
        &config.base_revision[..12.min(config.base_revision.len())]
    );
    Ok(())
}

/// Show branch and applied status.
pub fn status(config: &Config) -> Result<()> {
    let git = Git::new(&config.gcc_directory);
    let applied_state = state::load(&state::state_path(config))?;
    println!("gcc tree:  {}", config.gcc_directory.display());
    println!("branch:    {} (config)", config.branch);
    if git.is_repo() {
        println!("checked out: {}", git.current_branch()?);
        println!("clean:     {}", git.is_clean()?);
    }
    println!("base:      {}", config.base_revision);
    println!("applied commits: {}", applied_state.commits.len());
    for entry in &applied_state.commits {
        let live = already_applied(&git, Some(entry));
        println!(
            "  {} {} {}",
            if live { "ok " } else { "GONE" },
            &entry.sha[..12.min(entry.sha.len())],
            entry.slug
        );
    }
    Ok(())
}
