//! Subprocess helpers: run, capture, check.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::error::{Error, Result};

/// The captured result of a finished command.
pub struct Captured {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Captured {
    pub fn success(&self) -> bool {
        self.status == Some(0)
    }
}

fn command_line(program: &str, arguments: &[&str]) -> String {
    let mut rendered = String::from(program);
    for argument in arguments {
        rendered.push(' ');
        if argument.contains(' ') {
            rendered.push('\'');
            rendered.push_str(argument);
            rendered.push('\'');
        } else {
            rendered.push_str(argument);
        }
    }
    rendered
}

fn to_captured(output: Output) -> Captured {
    Captured {
        status: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// Run a command in `dir`, capturing stdout/stderr. Does not fail on non-zero
/// exit; inspect `Captured::success`.
pub fn run(directory: &Path, program: &str, arguments: &[&str]) -> Result<Captured> {
    run_with_stdin(directory, program, arguments, None)
}

/// Like `run`, optionally feeding `stdin_data` to the child's stdin.
pub fn run_with_stdin(
    directory: &Path,
    program: &str,
    arguments: &[&str],
    stdin_data: Option<&str>,
) -> Result<Captured> {
    let mut command = Command::new(program);
    command.args(arguments).current_dir(directory).stdout(Stdio::piped()).stderr(Stdio::piped());
    command.stdin(if stdin_data.is_some() { Stdio::piped() } else { Stdio::null() });

    let mut child = command
        .spawn()
        .map_err(|error| Error::other(format!("cannot spawn {}: {error}", command_line(program, arguments))))?;

    if let Some(data) = stdin_data {
        use std::io::Write;
        let mut stdin = child.stdin.take().expect("stdin was piped");
        stdin
            .write_all(data.as_bytes())
            .map_err(|error| Error::other(format!("writing stdin of {program}: {error}")))?;
        // Drop closes the pipe so the child sees EOF.
    }

    let output = child
        .wait_with_output()
        .map_err(|error| Error::other(format!("waiting for {}: {error}", command_line(program, arguments))))?;
    Ok(to_captured(output))
}

/// Run and fail with a `Subprocess` error (including a stderr tail) on
/// non-zero exit. Returns stdout.
pub fn check(directory: &Path, program: &str, arguments: &[&str]) -> Result<String> {
    let captured = run(directory, program, arguments)?;
    if captured.success() {
        Ok(captured.stdout)
    } else {
        let tail: String = {
            let combined = if captured.stderr.trim().is_empty() { &captured.stdout } else { &captured.stderr };
            let lines: Vec<&str> = combined.lines().collect();
            let start = lines.len().saturating_sub(30);
            lines[start..].join("\n")
        };
        Err(Error::Subprocess {
            command_line: command_line(program, arguments),
            status: captured.status,
            stderr_tail: tail,
        })
    }
}

/// True if `program` resolves on PATH and runs (`--version` convention not
/// assumed; we only try to spawn with the given probe arguments).
pub fn available(program: &str, probe_arguments: &[&str]) -> bool {
    Command::new(program)
        .args(probe_arguments)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .status()
        .is_ok()
}
