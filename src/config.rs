//! `gen-multi-target.toml` loading (via boml — zero-dep TOML reader).

use std::path::{Path, PathBuf};

use boml::table::TomlTable;

use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub struct Config {
    /// Absolute path of the config file itself (paths are resolved relative to it).
    pub config_path: PathBuf,
    /// GCC source tree (top level, containing gcc/, libgcc/, ...).
    pub gcc_directory: PathBuf,
    /// State directory (build dirs, caches, logs). Gitignored.
    pub state_directory: PathBuf,
    /// Work branch in the GCC repo.
    pub branch: String,
    /// Pinned base revision the series is built on.
    pub base_revision: String,
    /// Enabled target triples; first entry is the primary/default target.
    pub targets: Vec<String>,
    /// Co-Authored-By trailers for generated GCC commits.
    pub co_authors: Vec<String>,
    /// python3 interpreter (for contrib/ checkers).
    pub python3: String,
    /// autoconf 2.69 binary name (needed only by the configure phase).
    pub autoconf269: String,
    /// Parallel jobs for builds (None = nproc).
    pub jobs: Option<usize>,
}

impl Config {
    pub fn load(path: &Path) -> Result<Config> {
        let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
        let toml = boml::parse(&text).map_err(|parse_failure| Error::Config {
            path: path.to_path_buf(),
            message: format!("TOML parse error: {:?}", parse_failure.kind),
        })?;

        let config_path = path
            .canonicalize()
            .map_err(|error| Error::io(path, error))?;
        let base = config_path.parent().expect("config file has a parent").to_path_buf();

        let get_string_key = |table: &TomlTable<'_>, section: &str, key: &str| -> Result<String> {
            table.get_string(key).map(str::to_string).map_err(|_| Error::Config {
                path: path.to_path_buf(),
                message: format!("missing or non-string key `{key}` in [{section}]"),
            })
        };

        let paths = toml.get_table("paths").map_err(|_| Error::Config {
            path: path.to_path_buf(),
            message: "missing [paths] section".into(),
        })?;
        let gcc_directory = resolve(&base, &get_string_key(paths, "paths", "gcc_directory")?);
        let state_directory = resolve(
            &base,
            &paths.get_string("state_directory").unwrap_or("state").to_string(),
        );

        let git = toml.get_table("git").map_err(|_| Error::Config {
            path: path.to_path_buf(),
            message: "missing [git] section".into(),
        })?;
        let branch = git.get_string("branch").unwrap_or("multi-target").to_string();
        let base_revision = get_string_key(git, "git", "base_revision")?;
        let co_authors = match git.get_array("co_authors") {
            Ok(array) => array
                .iter()
                .filter_map(|value| value.as_string().map(str::to_string))
                .collect(),
            Err(_) => vec!["Claude Fable 5 <noreply@anthropic.com>".to_string()],
        };

        let targets_table = toml.get_table("targets").map_err(|_| Error::Config {
            path: path.to_path_buf(),
            message: "missing [targets] section".into(),
        })?;
        let mut targets = Vec::new();
        let array = targets_table.get_array("enabled").map_err(|_| Error::Config {
            path: path.to_path_buf(),
            message: "missing or non-array `enabled` in [targets]".into(),
        })?;
        for value in array.iter() {
            let entry = value.as_string().ok_or_else(|| Error::Config {
                path: path.to_path_buf(),
                message: "[targets] enabled entries must be strings".into(),
            })?;
            targets.push(entry.to_string());
        }
        if targets.is_empty() {
            return Err(Error::Config {
                path: path.to_path_buf(),
                message: "[targets] enabled must list at least the primary target".into(),
            });
        }

        let (mut python3, autoconf269, jobs) = match toml.get_table("tools") {
            Ok(tools) => (
                tools.get_string("python3").unwrap_or("python3").to_string(),
                tools.get_string("autoconf269").unwrap_or("autoconf-2.69").to_string(),
                tools.get_integer("jobs").ok().map(|jobs_value| jobs_value as usize),
            ),
            Err(_) => ("python3".to_string(), "autoconf-2.69".to_string(), None),
        };
        // Tool entries containing a path separator are resolved relative to
        // the config file, like other paths.
        if python3.contains('/') {
            python3 = resolve(&base, &python3).to_string_lossy().into_owned();
        } else if python3 == "python3" {
            // Prefer the project venv (state/pyenv) when it exists: it carries
            // the unidiff/termcolor modules the style gate needs.
            let venv_python = state_directory.join("pyenv/bin/python3");
            if venv_python.is_file() {
                python3 = venv_python.to_string_lossy().into_owned();
            }
        }

        Ok(Config {
            config_path,
            gcc_directory,
            state_directory,
            branch,
            base_revision,
            targets,
            co_authors,
            python3,
            autoconf269,
            jobs,
        })
    }

    /// Primary (configure-time default) target triple.
    pub fn primary_target(&self) -> &str {
        &self.targets[0]
    }

    /// Short tag for a triple: the CPU part (`x86_64-pc-linux-gnu` -> `x86_64`).
    pub fn tag(triple: &str) -> &str {
        triple.split('-').next().unwrap_or(triple)
    }
}

fn resolve(base: &Path, path_text: &str) -> PathBuf {
    let path = Path::new(path_text);
    if path.is_absolute() { path.to_path_buf() } else { base.join(path) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_extraction() {
        assert_eq!(Config::tag("x86_64-pc-linux-gnu"), "x86_64");
        assert_eq!(Config::tag("aarch64-unknown-linux-gnu"), "aarch64");
        assert_eq!(Config::tag("m68k-linux-gnu"), "m68k");
    }
}
