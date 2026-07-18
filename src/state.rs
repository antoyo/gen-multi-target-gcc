//! Applied-series state: which planned commits exist on the branch.
//! Stored as TOML under the state directory (gitignored).

use std::path::{Path, PathBuf};

use crate::config::Config;
use crate::error::{Error, Result};
use crate::knowledge::TomlWriter;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppliedCommit {
    pub slug: String,
    pub sha: String,
    /// Git tree hash of the commit (content identity).
    pub tree: String,
}

#[derive(Clone, Debug, Default)]
pub struct AppliedState {
    pub base_revision: String,
    pub commits: Vec<AppliedCommit>,
}

pub fn state_path(config: &Config) -> PathBuf {
    config.state_directory.join("applied.toml")
}

pub fn load(path: &Path) -> Result<AppliedState> {
    if !path.is_file() {
        return Ok(AppliedState::default());
    }
    let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    let toml = boml::parse(&text).map_err(|parse_failure| Error::Parse {
        file: path.to_path_buf(),
        line: 0,
        message: format!("TOML parse error: {:?}", parse_failure.kind),
    })?;
    let mut state = AppliedState {
        base_revision: toml.get_string("base_revision").unwrap_or("").to_string(),
        commits: Vec::new(),
    };
    if let Ok(array) = toml.get_array("commit") {
        for value in array.iter() {
            let Some(table) = value.as_table() else { continue };
            state.commits.push(AppliedCommit {
                slug: table.get_string("slug").unwrap_or("").to_string(),
                sha: table.get_string("sha").unwrap_or("").to_string(),
                tree: table.get_string("tree").unwrap_or("").to_string(),
            });
        }
    }
    Ok(state)
}

pub fn save(path: &Path, state: &AppliedState) -> Result<()> {
    let mut writer = TomlWriter::new("Applied multi-target series state. Managed by `apply`.");
    writer.string("base_revision", &state.base_revision);
    for commit in &state.commits {
        writer.table_header("commit");
        writer.string("slug", &commit.slug);
        writer.string("sha", &commit.sha);
        writer.string("tree", &commit.tree);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| Error::io(parent, error))?;
    }
    std::fs::write(path, writer.finish()).map_err(|error| Error::io(path, error))
}
