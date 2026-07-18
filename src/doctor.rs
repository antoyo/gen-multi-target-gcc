//! `doctor`: check prerequisites and report actionable fixes.

use std::path::Path;

use crate::config::Config;
use crate::error::Result;
use crate::gitio::Git;
use crate::shexec;

enum Status {
    Ok(String),
    Warn(String),
    Fail(String),
}

pub fn run(config: Option<&Config>) -> Result<()> {
    let mut checks: Vec<(&str, Status)> = Vec::new();
    let current_directory = Path::new(".");

    // git
    checks.push((
        "git",
        match shexec::run(current_directory, "git", &["--version"]) {
            Ok(captured) if captured.success() => Status::Ok(captured.stdout.trim().to_string()),
            _ => Status::Fail("git not found on PATH".into()),
        },
    ));

    // python3 + pip modules needed by contrib/check_GNU_style.py
    let python3 = config.map_or("python3", |config_value| config_value.python3.as_str());
    match shexec::run(current_directory, python3, &["--version"]) {
        Ok(captured) if captured.success() => {
            checks.push(("python3", Status::Ok(format!("{python3}: {}", captured.stdout.trim()))));
            let imports = shexec::run(current_directory, python3, &["-c", "import unidiff, termcolor, git"]);
            let venv_hint = config.map_or_else(
                || "state/pyenv".to_string(),
                |config_value| config_value.state_directory.join("pyenv").display().to_string(),
            );
            checks.push((
                "python3 modules (unidiff, termcolor, GitPython)",
                match imports {
                    Ok(captured) if captured.success() => Status::Ok("importable".into()),
                    _ => Status::Fail(format!(
                        "missing; contrib/check_GNU_style.py needs them. Fix: python3 -m venv {venv_hint} && {venv_hint}/bin/pip install unidiff termcolor GitPython"
                    )),
                },
            ));
        }
        _ => checks.push(("python3", Status::Fail(format!("{python3} not found")))),
    }

    // Host compilers for GCC builds.
    for tool in ["gcc", "g++", "make"] {
        checks.push((
            match tool {
                "gcc" => "host gcc",
                "g++" => "host g++",
                _ => "make",
            },
            match shexec::run(current_directory, tool, &["--version"]) {
                Ok(captured) if captured.success() => {
                    Status::Ok(captured.stdout.lines().next().unwrap_or("").to_string())
                }
                _ => Status::Fail(format!("{tool} not found on PATH")),
            },
        ));
    }

    // ccache: strongly recommended for reference-compiler rebuilds.
    checks.push((
        "ccache",
        if shexec::available("ccache", &["--version"]) {
            Status::Ok("available".into())
        } else {
            Status::Warn("not found; golden-harness reference rebuilds will be slow".into())
        },
    ));

    // DejaGNU for `make check`.
    checks.push((
        "dejagnu (runtest)",
        if shexec::available("runtest", &["--version"]) {
            Status::Ok("available".into())
        } else {
            Status::Warn("not found; `verify --full` needs dejagnu installed".into())
        },
    ));

    if let Some(config_value) = config {
        // autoconf pinned at exactly 2.69 (GCC's config/override.m4 pin); only
        // the configure phase needs it.
        let autoconf_probe = shexec::run(current_directory, &config_value.autoconf269, &["--version"]);
        checks.push((
            "autoconf 2.69",
            match autoconf_probe {
                Ok(captured) if captured.success() && captured.stdout.contains("2.69") => Status::Ok(format!(
                    "{} is autoconf 2.69",
                    config_value.autoconf269
                )),
                Ok(captured) if captured.success() => Status::Warn(format!(
                    "{} is not version 2.69; needed only by the configure phase (p01/p09)",
                    config_value.autoconf269
                )),
                _ => Status::Warn(format!(
                    "{} not found; needed only by the configure phase. Set [tools] autoconf269.",
                    config_value.autoconf269
                )),
            },
        ));

        // GCC tree sanity.
        let git = Git::new(&config_value.gcc_directory);
        let base_version_file = config_value.gcc_directory.join("gcc/BASE-VER");
        checks.push((
            "gcc tree",
            if !config_value.gcc_directory.is_dir() {
                Status::Fail(format!("{} does not exist", config_value.gcc_directory.display()))
            } else if !git.is_repo() {
                Status::Fail(format!("{} is not a git repository", config_value.gcc_directory.display()))
            } else {
                match std::fs::read_to_string(&base_version_file) {
                    Ok(version) => Status::Ok(format!(
                        "{} (GCC {})",
                        config_value.gcc_directory.display(),
                        version.trim()
                    )),
                    Err(_) => Status::Fail(format!(
                        "{} exists but gcc/BASE-VER is missing — not a GCC tree?",
                        config_value.gcc_directory.display()
                    )),
                }
            },
        ));

        // Base revision resolvable.
        checks.push((
            "base_revision",
            match git.rev_parse(&config_value.base_revision) {
                Ok(sha) => Status::Ok(format!("{} -> {}", config_value.base_revision, &sha[..12.min(sha.len())])),
                Err(_) => Status::Fail(format!(
                    "base_revision {} does not resolve in the gcc repo",
                    config_value.base_revision
                )),
            },
        ));

        // contrib checkers present.
        for relative_path in ["contrib/gcc-changelog/git_check_commit.py", "contrib/check_GNU_style.py"] {
            checks.push((
                relative_path,
                if config_value.gcc_directory.join(relative_path).is_file() {
                    Status::Ok("present".into())
                } else {
                    Status::Fail(format!("missing from {}", config_value.gcc_directory.display()))
                },
            ));
        }

        // State dir writable.
        checks.push((
            "state dir",
            match std::fs::create_dir_all(&config_value.state_directory) {
                Ok(()) => Status::Ok(format!("{}", config_value.state_directory.display())),
                Err(error) => Status::Fail(format!("cannot create {}: {error}", config_value.state_directory.display())),
            },
        ));

        checks.push((
            "targets",
            Status::Ok(format!(
                "primary {} + {} secondary",
                config_value.primary_target(),
                config_value.targets.len() - 1
            )),
        ));
    } else {
        checks.push((
            "config",
            Status::Warn("no gen-multi-target.toml found; tree-specific checks skipped".into()),
        ));
    }

    let mut failed = 0usize;
    for (name, status) in &checks {
        let (tag, message) = match status {
            Status::Ok(message) => ("  ok  ", message),
            Status::Warn(message) => (" warn ", message),
            Status::Fail(message) => {
                failed += 1;
                (" FAIL ", message)
            }
        };
        println!("[{tag}] {name}: {message}");
    }

    if failed > 0 {
        Err(crate::error::Error::other(format!("{failed} check(s) failed")))
    } else {
        println!("\nAll required checks passed.");
        Ok(())
    }
}
