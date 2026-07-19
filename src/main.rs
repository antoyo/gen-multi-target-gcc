//! gen-multi-target-gcc: generates the multi-target GCC patch series.
//!
//! Pipeline: extract -> classify -> plan -> apply -> verify -> export.
//! See the project plan for the full architecture.

use std::path::PathBuf;

use bpaf::{construct, long, OptionParser, Parser};

use gen_multi_target_gcc::classify;
use gen_multi_target_gcc::config::Config;
use gen_multi_target_gcc::doctor;
use gen_multi_target_gcc::error::{self, Result};
use gen_multi_target_gcc::extract;
use gen_multi_target_gcc::phases;
use gen_multi_target_gcc::verify;

// TODO(foundations): drop the allow once dispatch consumes the fields.
#[allow(dead_code)]
#[derive(Debug, Clone)]
enum Command {
    Doctor,
    Extract { check: bool },
    Classify,
    Plan { check_anchors: bool },
    Apply { phase: Option<String>, through: Option<String>, all: bool, dry_run: bool },
    Verify { phase: Option<String>, tier: Tier, baseline: bool, force: bool, generated_only: bool },
    Status,
    Reset { to_phase: Option<String> },
    Rebase { onto: String },
    Export { output: Option<PathBuf>, reroll: Option<u32> },
    Check { range: Option<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tier {
    Quick,
    Bootstrap,
    Full,
}

#[derive(Debug, Clone)]
struct Options {
    config: PathBuf,
    gcc_directory: Option<PathBuf>,
    jobs: Option<usize>,
    command: Command,
}

fn cli() -> OptionParser<Options> {
    let config = long("config")
        .help("Path to gen-multi-target.toml")
        .argument::<PathBuf>("PATH")
        .fallback(PathBuf::from("gen-multi-target.toml"));
    let gcc_directory = long("gcc-directory")
        .help("Override [paths].gcc_directory")
        .argument::<PathBuf>("PATH")
        .optional();
    let jobs = long("jobs")
        .short('j')
        .help("Parallelism for builds and scans (default: nproc)")
        .argument::<usize>("N")
        .optional();

    let doctor = bpaf::pure(Command::Doctor)
        .to_options()
        .descr("Check prerequisites (git, python3 modules, autoconf 2.69, gcc tree)");
    let doctor = doctor.command("doctor");

    let check = long("check")
        .help("Compare regenerated manifests against the committed ones; fail on drift")
        .switch();
    let extract = construct!(Command::Extract { check })
        .to_options()
        .descr("Parse the GCC tree into knowledge manifests (hooks, defmacs, config.gcc, usage)");
    let extract = extract.command("extract");

    let classify = bpaf::pure(Command::Classify)
        .to_options()
        .descr("Merge generated manifests with overrides.toml; report unclassified macros");
    let classify = classify.command("classify");

    let check_anchors = long("check-anchors")
        .help("Dry-run every transform against the current base; report all anchor failures")
        .switch();
    let plan = construct!(Command::Plan { check_anchors })
        .to_options()
        .descr("Print the phase/commit table and application status");
    let plan = plan.command("plan");

    let phase = long("phase").help("Apply a single phase").argument::<String>("ID").optional();
    let through = long("through")
        .help("Apply all phases up to and including ID")
        .argument::<String>("ID")
        .optional();
    let all = long("all").help("Apply all phases").switch();
    let dry_run = long("dry-run")
        .help("Apply in a throwaway worktree, print diffs, discard")
        .switch();
    let apply = construct!(Command::Apply { phase, through, all, dry_run })
        .to_options()
        .descr("Apply phases as commits on the multi-target branch");
    let apply = apply.command("apply");

    let verify_phase = long("phase").help("Verify this phase boundary").argument::<String>("ID").optional();
    let quick = long("quick").help("~15 min: all-gcc builds + byte-identity").switch();
    let bootstrap = long("bootstrap").help("Full bootstrap (hours)").switch();
    let full = long("full").help("Bootstrap + testsuite + compare_tests").switch();
    let tier = construct!(quick, bootstrap, full).map(|(quick, bootstrap, full)| {
        if full {
            Tier::Full
        } else if bootstrap {
            Tier::Bootstrap
        } else {
            let _ = quick; // quick is the default tier
            Tier::Quick
        }
    });
    let baseline = long("baseline")
        .help("Build and test the base commit; store baseline sums and byte manifests")
        .switch();
    let force = long("force").help("Ignore the verify cache").switch();
    let generated_only = long("generated-only")
        .help("Byte-compare only generated sources, not binaries (for commits adding dormant objects)")
        .switch();
    let verify = construct!(Command::Verify { phase(verify_phase), tier, baseline, force, generated_only })
        .to_options()
        .descr("Run validation builds/tests for phase boundaries");
    let verify = verify.command("verify");

    let status = bpaf::pure(Command::Status)
        .to_options()
        .descr("Show branch state, applied phases, cache summary");
    let status = status.command("status");

    let to_phase = long("to-phase")
        .help("Reset to the last commit of this phase instead of the base")
        .argument::<String>("ID")
        .optional();
    let reset = construct!(Command::Reset { to_phase })
        .to_options()
        .descr("Reset the multi-target branch (to base, or --to-phase ID)");
    let reset = reset.command("reset");

    let onto = long("onto").help("New base revision").argument::<String>("REV");
    let rebase = construct!(Command::Rebase { onto })
        .to_options()
        .descr("Re-pin the base revision, re-extract, and replay all phases");
    let rebase = rebase.command("rebase");

    let output = long("output")
        .short('o')
        .help("Output directory for the patch series")
        .argument::<PathBuf>("DIR")
        .optional();
    let reroll = long("reroll").help("Series version N (writes patches/vN)").argument::<u32>("N").optional();
    let export = construct!(Command::Export { output, reroll })
        .to_options()
        .descr("git format-patch the series with a generated cover letter");
    let export = export.command("export");

    let range = bpaf::positional::<String>("REV-RANGE").optional();
    let check_cmd = construct!(Command::Check { range })
        .to_options()
        .descr("Re-run the ChangeLog and GNU-style gates over existing commits");
    let check_cmd = check_cmd.command("check");

    let command = construct!([
        doctor, extract, classify, plan, apply, verify, status, reset, rebase, export, check_cmd
    ]);

    construct!(Options { config, gcc_directory, jobs, command })
        .to_options()
        .descr("Generate the multi-target GCC patch series")
        .version(env!("CARGO_PKG_VERSION"))
}

fn load_config(options: &Options) -> Result<Config> {
    let mut config = Config::load(&options.config)?;
    if let Some(directory_override) = &options.gcc_directory {
        config.gcc_directory = directory_override.clone();
    }
    if options.jobs.is_some() {
        config.jobs = options.jobs;
    }
    Ok(config)
}

fn main() {
    let options = cli().run();

    let outcome = match &options.command {
        Command::Doctor => {
            // doctor works with or without a config file.
            match Config::load(&options.config) {
                Ok(config) => doctor::run(Some(&config)),
                Err(_) if !options.config.exists() => doctor::run(None),
                Err(error) => Err(error),
            }
        }
        Command::Extract { check } => {
            load_config(&options).and_then(|config| extract::run(&config, *check))
        }
        Command::Classify => {
            load_config(&options).and_then(|config| classify::run(&config).map(|_| ()))
        }
        Command::Apply { phase, through, all, dry_run } => {
            load_config(&options).and_then(|config| {
                let selector = if let Some(id) = phase {
                    phases::Selector::One(id.clone())
                } else if let Some(id) = through {
                    phases::Selector::Through(id.clone())
                } else if *all {
                    phases::Selector::All
                } else {
                    return Err(error::Error::other(
                        "apply needs --phase ID, --through ID, or --all",
                    ));
                };
                phases::apply(&config, &selector, *dry_run)
            })
        }
        Command::Plan { check_anchors: _ } => {
            load_config(&options).and_then(|config| phases::plan_table(&config))
        }
        Command::Verify { phase: _, tier, baseline, force, generated_only } => {
            load_config(&options).and_then(|config| {
                let verify_tier = match tier {
                    Tier::Quick => verify::Tier::Quick,
                    Tier::Bootstrap => verify::Tier::Bootstrap,
                    Tier::Full => verify::Tier::Full,
                };
                verify::run(&config, verify_tier, *baseline, *force, *generated_only)
            })
        }
        Command::Status => load_config(&options).and_then(|config| phases::status(&config)),
        Command::Reset { to_phase: None } => {
            load_config(&options).and_then(|config| phases::reset(&config))
        }
        _ => match load_config(&options) {
            Err(error) => Err(error),
            Ok(_config) => Err(error::Error::other(format!(
                "`{}` is not implemented yet (foundations milestone)",
                match &options.command {
                    Command::Reset { .. } => "reset --to-phase",
                    Command::Rebase { .. } => "rebase",
                    Command::Export { .. } => "export",
                    Command::Check { .. } => "check",
                    _ => unreachable!(),
                }
            ))),
        },
    };

    if let Err(error) = outcome {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
