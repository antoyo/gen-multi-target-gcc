//! Crate-wide error type. Hand-rolled by design: no anyhow/thiserror.

use std::fmt;
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

/// Best fuzzy match reported when an anchor fails to bind (diagnostic only).
#[derive(Debug)]
pub struct NearestMatch {
    pub line: u32,
    pub similarity: f64,
    pub snippet: String,
}

#[derive(Debug)]
pub enum Error {
    /// I/O error with the path that caused it.
    Io { path: PathBuf, source: std::io::Error },
    /// An anchored edit did not bind exactly as expected.
    AnchorDrift {
        phase: String,
        anchor_id: String,
        file: PathBuf,
        expected: usize,
        found: usize,
        needle: String,
        nearest: Option<NearestMatch>,
    },
    /// A scan-driven rewrite found a different number of sites than the manifest expects.
    CountMismatch {
        phase: String,
        what: String,
        file: Option<PathBuf>,
        expected: usize,
        found: usize,
    },
    /// A per-commit gate (GNU style, ChangeLog checker) rejected generated output.
    GateFailure { gate: String, commit_slug: String, output: String },
    /// A subprocess exited unsuccessfully.
    Subprocess { command_line: String, status: Option<i32>, stderr_tail: String },
    /// Configuration file problems.
    Config { path: PathBuf, message: String },
    /// Parse error in a file we read (target.def, tm.texi.in, manifests, ...).
    Parse { file: PathBuf, line: u32, message: String },
    /// Git operation failure.
    Git { command_line: String, output: String },
    /// Anything else, with context.
    Other(String),
}

impl Error {
    /// Wrap an I/O error with its path.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Error::Io { path: path.into(), source }
    }

    pub fn other(message: impl Into<String>) -> Self {
        Error::Other(message.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => {
                write!(formatter, "{}: {}", path.display(), source)
            }
            Error::AnchorDrift { phase, anchor_id, file, expected, found, needle, nearest } => {
                writeln!(formatter, "error[anchor-drift]: phase {phase}")?;
                writeln!(formatter, "  anchor:   {anchor_id}")?;
                writeln!(formatter, "  file:     {}", file.display())?;
                writeln!(formatter, "  expected: exactly {expected} occurrence(s) -- found {found}")?;
                writeln!(formatter, "  needle:")?;
                for line in needle.lines() {
                    writeln!(formatter, "      | {line}")?;
                }
                if let Some(nearest_match) = nearest {
                    writeln!(formatter, "  nearest match: line {} (similarity {:.2})", nearest_match.line, nearest_match.similarity)?;
                    for line in nearest_match.snippet.lines() {
                        writeln!(formatter, "      | {line}")?;
                    }
                }
                write!(formatter, "  fix: update the anchor (id above) in the phase source, then re-run apply --dry-run")
            }
            Error::CountMismatch { phase, what, file, expected, found } => {
                write!(formatter, "error[count-mismatch]: phase {phase}: {what}: expected {expected} site(s), found {found}")?;
                if let Some(file_path) = file {
                    write!(formatter, " in {}", file_path.display())?;
                }
                write!(formatter, "\n  fix: re-run `extract` and review the manifest, or pass --allow-count-drift")
            }
            Error::GateFailure { gate, commit_slug, output } => {
                write!(formatter, "error[gate]: {gate} rejected commit {commit_slug} (this is a tool bug: the generator produced nonconforming output)\n{output}")
            }
            Error::Subprocess { command_line, status, stderr_tail } => {
                match status {
                    Some(code) => write!(formatter, "command failed (exit {code}): {command_line}\n{stderr_tail}"),
                    None => write!(formatter, "command killed by signal: {command_line}\n{stderr_tail}"),
                }
            }
            Error::Config { path, message } => write!(formatter, "config {}: {message}", path.display()),
            Error::Parse { file, line, message } => {
                write!(formatter, "{}:{line}: parse error: {message}", file.display())
            }
            Error::Git { command_line, output } => write!(formatter, "git failed: {command_line}\n{output}"),
            Error::Other(message) => write!(formatter, "{message}"),
        }
    }
}

impl std::error::Error for Error {}
