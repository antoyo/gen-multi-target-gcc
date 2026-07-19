//! Build/test verification tiers.
//!
//! Quick tier ("Class I" evidence): `make all-gcc` of the branch in a
//! persistent non-bootstrap build directory, then byte-identity comparison of
//! generated files and compiler binaries against a stored baseline built —
//! at the pinned base revision — in the SAME build directory from the SAME
//! source path (paths are embedded in artifacts, so both sides must match).
//! The baseline is hashed after a null rebuild too: files unstable across
//! identical rebuilds are dropped from the manifest automatically.
//!
//! Bootstrap tier: full `make bootstrap` in a separate build directory
//! (hours; includes GCC's own stage2/stage3 comparison).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::gitio::Git;
use crate::knowledge::TomlWriter;
use crate::shexec;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Quick,
    Bootstrap,
    Full,
}

/// Configure flags shared by the quick tier and its baseline.
const QUICK_CONFIGURE_FLAGS: &[&str] = &[
    "--enable-languages=c,c++",
    "--disable-multilib",
    "--disable-nls",
    "--disable-bootstrap",
    "--with-pkgversion=mtg-quick",
];

const BOOTSTRAP_CONFIGURE_FLAGS: &[&str] = &[
    "--enable-languages=c,c++",
    "--disable-multilib",
    "--disable-nls",
    "--with-pkgversion=mtg-bootstrap",
];

/// Stable, dependency-free content hash (FNV-1a 64). Collision resistance
/// against accidents, not adversaries — exactly what byte-identity needs.
fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn jobs(config: &Config) -> String {
    // Default leaves two cores free: a full-width GCC build can freeze an
    // interactive machine.
    let count = config.jobs.unwrap_or_else(|| {
        std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(2).max(1))
    });
    format!("-j{count}")
}

fn log_path(config: &Config, name: &str) -> Result<PathBuf> {
    let directory = config.state_directory.join("logs");
    std::fs::create_dir_all(&directory).map_err(|error| Error::io(&directory, error))?;
    Ok(directory.join(name))
}

/// Run a build step with stdout+stderr streamed to a log file (so long
/// builds can be monitored with `tail -f`); on failure the error carries the
/// log tail.
fn run_logged(directory: &Path, program: &str, arguments: &[&str], log: &Path) -> Result<()> {
    let file = std::fs::File::create(log).map_err(|error| Error::io(log, error))?;
    let file_for_stderr = file.try_clone().map_err(|error| Error::io(log, error))?;
    let status = std::process::Command::new(program)
        .args(arguments)
        .current_dir(directory)
        .stdin(std::process::Stdio::null())
        .stdout(file)
        .stderr(file_for_stderr)
        .status()
        .map_err(|error| Error::other(format!("cannot spawn {program}: {error}")))?;
    if status.success() {
        Ok(())
    } else {
        let contents = std::fs::read_to_string(log).unwrap_or_default();
        let lines: Vec<&str> = contents.lines().collect();
        let tail = lines[lines.len().saturating_sub(25)..].join("\n");
        Err(Error::other(format!(
            "{program} {} failed in {} (full log: {})\n{tail}",
            arguments.join(" "),
            directory.display(),
            log.display()
        )))
    }
}

/// The artifacts whose bytes must not change for Class I commits: generated
/// sources/headers in <build>/gcc plus the compiler binaries.
fn artifact_paths(build_gcc: &Path) -> Result<Vec<PathBuf>> {
    const EXACT_NAMES: &[&str] = &[
        "tm.h",
        "tm_p.h",
        "tm_d.h",
        "options.h",
        "options.cc",
        "options-save.cc",
        "options-urls.cc",
        "target-hooks-def.h",
        "common-target-hooks-def.h",
        "c-family-target-hooks-def.h",
        "insn-constants.h",
        "configargs.h",
        "cc1",
        "cc1plus",
        "xgcc",
        "cpp",
    ];
    let mut paths = Vec::new();
    let entries = std::fs::read_dir(build_gcc).map_err(|error| Error::io(build_gcc, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| Error::io(build_gcc, error))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let generated_source = name.starts_with("insn-")
            && (name.ends_with(".h") || name.ends_with(".cc"));
        if generated_source || EXACT_NAMES.contains(&name.as_str()) {
            paths.push(entry.path());
        }
    }
    paths.sort();
    Ok(paths)
}

/// Hash every artifact; keys are file names within <build>/gcc.
fn hash_artifacts(build_gcc: &Path) -> Result<BTreeMap<String, u64>> {
    let mut hashes = BTreeMap::new();
    for path in artifact_paths(build_gcc)? {
        let bytes = std::fs::read(&path).map_err(|error| Error::io(&path, error))?;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        hashes.insert(name, fnv1a_64(&bytes));
    }
    Ok(hashes)
}

fn baseline_manifest_path(config: &Config) -> PathBuf {
    config.state_directory.join("baselines/quick.toml")
}

fn save_baseline(path: &Path, base_revision: &str, hashes: &BTreeMap<String, u64>) -> Result<()> {
    let mut writer = TomlWriter::new(
        "Quick-tier byte-identity baseline. Managed by `verify --baseline`.",
    );
    writer.string("base_revision", base_revision);
    for (name, hash) in hashes {
        writer.table_header("file");
        writer.string("name", name);
        writer.string("hash", &format!("{hash:016x}"));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| Error::io(parent, error))?;
    }
    std::fs::write(path, writer.finish()).map_err(|error| Error::io(path, error))
}

fn load_baseline(path: &Path) -> Result<(String, BTreeMap<String, u64>)> {
    let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    let toml = boml::parse(&text).map_err(|parse_failure| Error::Parse {
        file: path.to_path_buf(),
        line: 0,
        message: format!("TOML parse error: {:?}", parse_failure.kind),
    })?;
    let base_revision = toml.get_string("base_revision").unwrap_or("").to_string();
    let mut hashes = BTreeMap::new();
    if let Ok(array) = toml.get_array("file") {
        for value in array.iter() {
            let Some(table) = value.as_table() else { continue };
            let name = table.get_string("name").unwrap_or("").to_string();
            let hash_text = table.get_string("hash").unwrap_or("0");
            let hash = u64::from_str_radix(hash_text, 16).unwrap_or(0);
            hashes.insert(name, hash);
        }
    }
    Ok((base_revision, hashes))
}

/// Ensure the build directory exists and is configured against the gcc tree.
/// With `force`, configure is re-run even if a Makefile exists — required
/// after the source's `configure` changed: letting make run `config.status
/// --recheck` instead would append `--no-create --no-recursion` to the
/// recorded arguments in configargs.h, breaking byte-comparability of the
/// binaries that embed it.
fn ensure_configured(
    config: &Config,
    build_directory: &Path,
    flags: &[&str],
    log_name: &str,
    force: bool,
) -> Result<()> {
    if build_directory.join("Makefile").is_file() && !force {
        return Ok(());
    }
    std::fs::create_dir_all(build_directory)
        .map_err(|error| Error::io(build_directory, error))?;
    let configure = config
        .gcc_directory
        .canonicalize()
        .map_err(|error| Error::io(&config.gcc_directory, error))?
        .join("configure");
    let configure_text = configure.to_string_lossy().into_owned();
    let mut arguments = vec![configure_text.as_str()];
    arguments.extend_from_slice(flags);
    println!("configuring {} ...", build_directory.display());
    run_logged(build_directory, "sh", &arguments, &log_path(config, log_name)?)
}

fn make_all_gcc(config: &Config, build_directory: &Path, log_name: &str) -> Result<()> {
    let parallel = jobs(config);
    println!("make {parallel} all-gcc in {} ...", build_directory.display());
    run_logged(
        build_directory,
        "make",
        &[parallel.as_str(), "all-gcc"],
        &log_path(config, log_name)?,
    )
}

/// Capture the quick-tier baseline at the pinned base revision.
pub fn baseline(config: &Config, force: bool) -> Result<()> {
    let manifest_path = baseline_manifest_path(config);
    if manifest_path.is_file() && !force {
        let (recorded_base, hashes) = load_baseline(&manifest_path)?;
        if recorded_base == config.base_revision {
            println!(
                "baseline already captured for {} ({} files); use --force to redo",
                &recorded_base[..12.min(recorded_base.len())],
                hashes.len()
            );
            return Ok(());
        }
    }

    let git = Git::new(&config.gcc_directory);
    if !git.is_clean()? {
        return Err(Error::other("gcc tree has uncommitted changes"));
    }
    let previous = git.current_branch()?;
    println!("checking out base {} (detached)", &config.base_revision[..12]);
    git.checkout(&config.base_revision)?;

    let outcome = (|| -> Result<BTreeMap<String, u64>> {
        let build_directory = config.state_directory.join("builds/quick");
        ensure_configured(config, &build_directory, QUICK_CONFIGURE_FLAGS, "configure-quick.log", false)?;
        make_all_gcc(config, &build_directory, "baseline-build.log")?;
        let build_gcc = build_directory.join("gcc");
        let first = hash_artifacts(&build_gcc)?;

        // Null rebuild: drop files that are unstable across identical builds.
        println!("null rebuild for stability filtering ...");
        make_all_gcc(config, &build_directory, "baseline-null-rebuild.log")?;
        let second = hash_artifacts(&build_gcc)?;

        // Recheck rebuild: series commits regenerate `configure`, which makes
        // the gcc-subdirectory Makefile re-run `config.status --recheck` with
        // `--no-create --no-recursion` appended — regenerating configargs.h
        // (and the binaries embedding it) with that longer argument string.
        // Touch the source configure scripts so the baseline goes through the
        // exact same recheck path; hashes are captured in post-recheck state
        // on both sides.
        println!("recheck rebuild (touching source configure) ...");
        shexec::check(
            &config.gcc_directory,
            "touch",
            &["configure", "gcc/configure"],
        )?;
        make_all_gcc(config, &build_directory, "baseline-recheck-rebuild.log")?;
        let third = hash_artifacts(&build_gcc)?;

        let mut stable = BTreeMap::new();
        let mut dropped = Vec::new();
        for (name, hash) in first {
            let null_stable = second.get(&name) == Some(&hash);
            match third.get(&name) {
                // Keep the post-recheck hash; require only that the null
                // rebuild did not change the file (true instability).
                Some(third_hash) if null_stable => {
                    stable.insert(name, *third_hash);
                }
                _ => dropped.push(name),
            }
        }
        if !dropped.is_empty() {
            println!("dropped unstable artifacts: {}", dropped.join(", "));
        }
        Ok(stable)
    })();

    // Always restore the branch checkout, then propagate the result.
    if previous != "HEAD" {
        git.checkout(&previous)?;
        println!("restored checkout of {previous}");
    }
    let stable = outcome?;
    save_baseline(&manifest_path, &config.base_revision, &stable)?;
    println!("baseline captured: {} stable artifacts -> {}", stable.len(), manifest_path.display());
    Ok(())
}

/// Quick tier for the current branch state.
pub fn quick(config: &Config, generated_only: bool) -> Result<()> {
    let manifest_path = baseline_manifest_path(config);
    if !manifest_path.is_file() {
        return Err(Error::other("no baseline captured yet — run `verify --baseline` first"));
    }
    let (recorded_base, baseline_hashes) = load_baseline(&manifest_path)?;
    if recorded_base != config.base_revision {
        return Err(Error::other(format!(
            "baseline was captured at {} but config pins {} — re-run `verify --baseline --force`",
            recorded_base, config.base_revision
        )));
    }

    let git = Git::new(&config.gcc_directory);
    let branch = git.current_branch()?;
    if branch != config.branch {
        return Err(Error::other(format!(
            "gcc tree is on {branch}, expected {} — run `apply` first",
            config.branch
        )));
    }

    let build_directory = config.state_directory.join("builds/quick");
    ensure_configured(config, &build_directory, QUICK_CONFIGURE_FLAGS, "configure-quick.log", false)?;
    make_all_gcc(config, &build_directory, "quick-build.log")?;

    let current = hash_artifacts(&build_directory.join("gcc"))?;
    let expected_changes = crate::phases::expected_artifact_changes(config)?;
    let mut differing = Vec::new();
    let mut expected_differing = Vec::new();
    let mut missing = Vec::new();
    let mut identical = 0usize;
    const BINARY_ARTIFACTS: &[&str] = &["cc1", "cc1plus", "xgcc", "cpp", "configargs.h"];
    for (name, baseline_hash) in &baseline_hashes {
        if generated_only && BINARY_ARTIFACTS.contains(&name.as_str()) {
            continue;
        }
        match current.get(name) {
            Some(current_hash) if current_hash == baseline_hash => identical += 1,
            Some(_) if expected_changes.iter().any(|expected| expected == name) => {
                expected_differing.push(name.clone())
            }
            Some(_) => differing.push(name.clone()),
            None => missing.push(name.clone()),
        }
    }

    println!(
        "byte-identity vs baseline: {identical} identical, {} differing, {} missing",
        differing.len(),
        missing.len()
    );
    if !expected_differing.is_empty() {
        println!(
            "expected changes declared by applied commits: {}",
            expected_differing.join(", ")
        );
    }
    if differing.is_empty() && missing.is_empty() {
        println!("quick tier PASSED: all-gcc builds and all baseline artifacts are byte-identical");
        Ok(())
    } else {
        for name in &differing {
            println!("  differs: {name}");
        }
        for name in &missing {
            println!("  missing: {name}");
        }
        Err(Error::other(
            "byte-identity check failed — a supposedly dormant commit changed generated output",
        ))
    }
}

/// Bootstrap tier: full 3-stage bootstrap of the branch (hours).
pub fn bootstrap(config: &Config) -> Result<()> {
    let git = Git::new(&config.gcc_directory);
    let branch = git.current_branch()?;
    if branch != config.branch {
        return Err(Error::other(format!(
            "gcc tree is on {branch}, expected {} — run `apply` first",
            config.branch
        )));
    }
    let build_directory = config.state_directory.join("builds/bootstrap");
    ensure_configured(
        config,
        &build_directory,
        BOOTSTRAP_CONFIGURE_FLAGS,
        "configure-bootstrap.log",
        false,
    )?;
    let parallel = jobs(config);
    println!("make {parallel} bootstrap in {} (this takes hours) ...", build_directory.display());
    run_logged(
        &build_directory,
        "make",
        &[parallel.as_str(), "bootstrap"],
        &log_path(config, "bootstrap.log")?,
    )?;
    println!("bootstrap PASSED (stage2/stage3 comparison included)");
    Ok(())
}

pub fn run(
    config: &Config,
    tier: Tier,
    want_baseline: bool,
    force: bool,
    generated_only: bool,
) -> Result<()> {
    if want_baseline {
        return baseline(config, force);
    }
    match tier {
        Tier::Quick => quick(config, generated_only),
        Tier::Bootstrap => bootstrap(config),
        Tier::Full => Err(Error::other(
            "`verify --full` (bootstrap + testsuite + compare_tests) is not implemented yet; \
             run --bootstrap and `make -k check` manually for now",
        )),
    }
}
