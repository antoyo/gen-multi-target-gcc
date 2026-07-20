//! Per-commit gates: GNU style on the staged diff, ChangeLog format on the
//! commit message. A gate failure is by definition a tool bug — the
//! generator produced nonconforming output.

use crate::config::Config;
use crate::error::{Error, Result};
use crate::shexec;

/// Run `contrib/check_GNU_style.py` over a diff. Any reported error fails
/// (the script's exit code is not a reliable signal; its output is).
pub fn style_gate(
    config: &Config,
    commit_slug: &str,
    diff: &str,
    allowances: &[&str],
) -> Result<()> {
    if diff.trim().is_empty() {
        return Ok(());
    }
    let captured = shexec::run_with_stdin(
        &config.gcc_directory,
        &config.python3,
        &["contrib/check_GNU_style.py", "-"],
        Some(diff),
    )?;
    let output = format!("{}{}", captured.stdout, captured.stderr);
    // The checker exits nonzero when it reports errors; only a failure
    // without parseable error blocks is a genuine script breakage.
    if !captured.success() && !output.contains("=== ERROR type #") {
        return Err(Error::GateFailure {
            gate: "check_GNU_style.py".into(),
            commit_slug: commit_slug.to_string(),
            output,
        });
    }
    // Drop error blocks whose check title the commit explicitly allows
    // (string-literal false positives); any remaining content fails.
    let mut remaining = Vec::new();
    let mut in_allowed_block = false;
    for line in output.lines() {
        if let Some(header) = line.strip_prefix("=== ERROR type #") {
            let title = header.split_once(": ").map(|parts| parts.1).unwrap_or(header);
            let title = title.rsplit_once(" (").map(|parts| parts.0).unwrap_or(title);
            in_allowed_block = allowances.iter().any(|allowance| *allowance == title);
            if in_allowed_block {
                println!("  style gate: allowing \"{title}\" for {commit_slug}");
            }
        }
        if !in_allowed_block && !line.trim().is_empty() {
            remaining.push(line.to_string());
        }
    }
    if !remaining.is_empty() {
        return Err(Error::GateFailure {
            gate: "check_GNU_style.py".into(),
            commit_slug: commit_slug.to_string(),
            output: remaining.join("\n"),
        });
    }
    Ok(())
}

/// Run `contrib/gcc-changelog/git_check_commit.py` on a revision.
pub fn changelog_gate(config: &Config, commit_slug: &str, revision: &str) -> Result<()> {
    let captured = shexec::run(
        &config.gcc_directory,
        &config.python3,
        &["contrib/gcc-changelog/git_check_commit.py", revision],
    )?;
    let output = format!("{}{}", captured.stdout, captured.stderr);
    if !captured.success() || output.contains("ERR") {
        return Err(Error::GateFailure {
            gate: "git_check_commit.py".into(),
            commit_slug: commit_slug.to_string(),
            output,
        });
    }
    Ok(())
}
