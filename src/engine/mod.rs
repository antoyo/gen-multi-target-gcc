//! Transform engine: the edit primitives phases are built from.
//!
//! Currently implemented: anchored edits and new-file emission. The
//! structured Makefile/config.gcc editors and scan-driven rewrites arrive
//! with the phases that first need them.

pub mod anchor;

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// One `\t* file (symbol): what.` ChangeLog line, attached to the transform
/// that causes it.
#[derive(Clone, Debug)]
pub struct LogEntry {
    /// Path relative to the GCC top level (e.g. `gcc/toplev.cc`).
    pub file: PathBuf,
    /// Symbol/function for the parenthesized annotation, if any.
    pub symbol: Option<String>,
    /// Description, a sentence ending with a period.
    pub what: String,
}

impl LogEntry {
    pub fn new(file: impl Into<PathBuf>, symbol: Option<&str>, what: impl Into<String>) -> Self {
        LogEntry { file: file.into(), symbol: symbol.map(str::to_string), what: what.into() }
    }
}

#[derive(Clone, Debug)]
pub enum Edit {
    /// Anchored edit inside an existing file (path relative to GCC top level).
    Anchored { file: PathBuf, anchor: anchor::Anchor, operation: anchor::Operation },
    /// Create a new file with the given contents (must not already exist).
    NewFile { path: PathBuf, contents: String },
    /// Run a command inside the tree (regeneration steps like autoconf).
    /// `working_directory` is relative to the GCC top level.
    Command { working_directory: PathBuf, program: String, arguments: Vec<String> },
}

/// One logical change: a set of edits plus its ChangeLog metadata.
#[derive(Clone, Debug)]
pub struct Transform {
    pub edits: Vec<Edit>,
    pub log: Vec<LogEntry>,
}

/// Apply a single edit against the tree rooted at `root`. `phase` is used for
/// error reporting only.
pub fn apply_edit(root: &Path, edit: &Edit, phase: &str) -> Result<()> {
    match edit {
        Edit::Anchored { file, anchor, operation } => {
            let path = root.join(file);
            let content = std::fs::read_to_string(&path).map_err(|error| Error::io(&path, error))?;
            let output = anchor::apply(&content, anchor, operation, file, phase)?;
            std::fs::write(&path, output).map_err(|error| Error::io(&path, error))?;
            Ok(())
        }
        Edit::NewFile { path, contents } => {
            let full = root.join(path);
            if full.exists() {
                return Err(Error::other(format!(
                    "phase {phase}: NewFile target already exists: {}",
                    full.display()
                )));
            }
            if let Some(parent) = full.parent() {
                std::fs::create_dir_all(parent).map_err(|error| Error::io(parent, error))?;
            }
            std::fs::write(&full, contents).map_err(|error| Error::io(&full, error))?;
            Ok(())
        }
        Edit::Command { working_directory, program, arguments } => {
            let directory = root.join(working_directory);
            let argument_slices: Vec<&str> =
                arguments.iter().map(String::as_str).collect();
            crate::shexec::check(&directory, program, &argument_slices).map(|_| ())
        }
    }
}

/// Apply a whole transform.
pub fn apply_transform(root: &Path, transform: &Transform, phase: &str) -> Result<()> {
    for edit in &transform.edits {
        apply_edit(root, edit, phase)?;
    }
    Ok(())
}
