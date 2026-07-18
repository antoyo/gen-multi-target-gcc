//! Thin wrapper over the `git` CLI (deliberately not libgit2: we need
//! worktrees, format-patch, range-diff, and behavior identical to the git the
//! user inspects the repo with).

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::shexec;

pub struct Git {
    directory: PathBuf,
}

impl Git {
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Git { directory: directory.into() }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    fn run(&self, arguments: &[&str]) -> Result<String> {
        let captured = shexec::run(&self.directory, "git", arguments)?;
        if captured.success() {
            Ok(captured.stdout)
        } else {
            let mut command_line = String::from("git");
            for argument in arguments {
                command_line.push(' ');
                command_line.push_str(argument);
            }
            Err(Error::Git {
                command_line: format!("git -C {} {}", self.directory.display(), &command_line[4..]),
                output: captured.stderr,
            })
        }
    }

    pub fn is_repo(&self) -> bool {
        shexec::run(&self.directory, "git", &["rev-parse", "--git-dir"])
            .map(|c| c.success())
            .unwrap_or(false)
    }

    pub fn rev_parse(&self, revision: &str) -> Result<String> {
        Ok(self.run(&["rev-parse", "--verify", revision])?.trim().to_string())
    }

    /// The tree hash of a commit-ish (content identity, independent of commit
    /// metadata — the key for fingerprints and verify caching).
    pub fn tree_hash(&self, revision: &str) -> Result<String> {
        self.rev_parse(&format!("{revision}^{{tree}}"))
    }

    pub fn current_branch(&self) -> Result<String> {
        Ok(self.run(&["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string())
    }

    pub fn is_clean(&self) -> Result<bool> {
        Ok(self.run(&["status", "--porcelain"])?.trim().is_empty())
    }

    pub fn branch_exists(&self, name: &str) -> bool {
        self.rev_parse(&format!("refs/heads/{name}")).is_ok()
    }

    pub fn create_branch(&self, name: &str, at: &str) -> Result<()> {
        self.run(&["branch", name, at]).map(|_| ())
    }

    pub fn checkout(&self, revision: &str) -> Result<()> {
        self.run(&["checkout", "--quiet", revision]).map(|_| ())
    }

    pub fn reset_hard(&self, revision: &str) -> Result<()> {
        self.run(&["reset", "--hard", "--quiet", revision]).map(|_| ())
    }

    pub fn add_all(&self) -> Result<()> {
        self.run(&["add", "--all"]).map(|_| ())
    }

    pub fn staged_diff(&self) -> Result<String> {
        self.run(&["diff", "--cached"])
    }

    /// Commit staged changes with `message`; returns the new commit sha.
    pub fn commit(&self, message: &str) -> Result<String> {
        self.run(&["commit", "--quiet", "-m", message])?;
        self.rev_parse("HEAD")
    }

    pub fn log_oneline(&self, range: &str, limit: usize) -> Result<String> {
        let limit_flag = format!("-{limit}");
        self.run(&["log", "--oneline", &limit_flag, range])
    }

    pub fn worktree_add(&self, path: &Path, revision: &str) -> Result<()> {
        let path_string = path.to_string_lossy().into_owned();
        self.run(&["worktree", "add", "--detach", &path_string, revision]).map(|_| ())
    }

    pub fn worktree_remove(&self, path: &Path) -> Result<()> {
        let path_string = path.to_string_lossy().into_owned();
        self.run(&["worktree", "remove", "--force", &path_string]).map(|_| ())
    }

    pub fn format_patch(&self, base: &str, output_directory: &Path) -> Result<String> {
        let output_string = output_directory.to_string_lossy().into_owned();
        let range = format!("{base}..HEAD");
        self.run(&["format-patch", "--base", base, "-o", &output_string, &range])
    }
}
