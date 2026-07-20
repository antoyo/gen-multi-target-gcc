//! Phase p00-prep: preparatory cleanups with no functional change.
//!
//! First commit: drop configure.ac's clearing of `target_gtfiles` before
//! sourcing config.gcc. config.gcc has initialized the variable itself since
//! 2002 (r56634, commit 6ab185d6a53), making the assignment dead — and the
//! multi-target series will source config.gcc once per enabled target, where
//! stray caller-side state would be a trap.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};
use crate::changelog::regenerate_entry;

pub struct Preparation;

impl Phase for Preparation {
    fn id(&self) -> &'static str {
        "p00-prep"
    }

    fn title(&self) -> &'static str {
        "Preparatory cleanups (no functional change)"
    }

    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![configure_gtfiles_commit(config)])
    }
}

fn configure_gtfiles_commit(config: &Config) -> CommitPlan {
    let remove_clear = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p00-configure-ac-gtfiles-clear",
            "target_gtfiles=\n\n# Collect target-machine-specific information.\n",
        ),
        operation: Operation::Replace(
            "# Collect target-machine-specific information.\n".to_string(),
        ),
    };
    let regenerate = Edit::Command {
        working_directory: "gcc".into(),
        program: config.autoconf269.clone(),
        arguments: vec![],
    };

    let transform = Transform {
        edits: vec![remove_clear, regenerate],
        log: vec![
            LogEntry::new(
                "gcc/configure.ac",
                None,
                "Do not clear target_gtfiles before sourcing config.gcc; \
                 config.gcc initializes it itself.",
            ),
            regenerate_entry("gcc/configure"),
        ],
    };

    CommitPlan {
        slug: "p00-prep/01-configure-gtfiles".into(),
        title: "configure: Drop redundant clearing of target_gtfiles".into(),
        body: vec![
            "config.gcc has initialized target_gtfiles at the top of its output \
             variable block since 2002 (6ab185d6a53), so clearing it in \
             configure.ac before sourcing config.gcc is dead code. Removing it \
             also makes config.gcc's interface self-contained, which matters \
             once it is sourced more than once per configuration."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
