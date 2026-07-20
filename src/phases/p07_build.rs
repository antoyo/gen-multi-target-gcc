//! Phase p07-mt-build: the multi-target build machinery — the per-target
//! generator runs, the union header emission, and the glue that consumes
//! everything p05 prepared. Its keystone gate is the self-mode build:
//! --enable-multi-target with only the primary target must bootstrap
//! through the multi-target code paths.
//!
//! Commit 1 captures each enabled target's config.gcc output at
//! configure time as mt-config-<tag>.sh in the gcc build directory:
//! the per-target variable sets (tm_file, md_file, extra_options,
//! extra_modes, ...) that every later piece of machinery consumes.
//! Tags — the first triplet component, sanitized — name the per-target
//! build directories and generated symbols.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct MultiTargetBuild;

impl Phase for MultiTargetBuild {
    fn id(&self) -> &'static str {
        "p07-mt-build"
    }

    fn title(&self) -> &'static str {
        "Multi-target build machinery"
    }

    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![capture_config_commit(config)])
    }
}

/// Commit 1: mt-config-<tag>.sh capture. The primary target's variables
/// are emitted from the main configuration's own values (a pristine
/// re-run would lose its with_* defaults); secondaries are sourced in
/// the same pristine subshell as the readiness probe, with the same
/// defaulting rules the main configuration applies (tm_file, md_file,
/// out_file, tmake_file, the initfini-array and dwarf2 appends). Both
/// capture the pre-defaults.h state: configure's late uniform appends
/// are the consumer's to replicate, identically for every target.
fn capture_config_commit(config: &Config) -> CommitPlan {
    let add_capture_function = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c1-capture-function",
            "    echo $multi_target_ready )\n}\n",
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-configure-capture-function.ac"
            )
            .to_string(),
        ),
    };
    let add_capture_loop = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c1-capture-loop",
            concat!(
                "if test $mt_count -gt 0; then\n",
                "  AC_MSG_NOTICE([building secondary targets: ",
                "$multi_target_triples])\n",
                "fi\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p07-configure-capture-loop.ac")
                .to_string(),
        ),
    };

    let add_makefile_variable = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c1-makefile-tags",
            "multi_target_triples=@multi_target_triples@\n",
        ),
        operation: Operation::InsertAfter(
            "multi_target_tags=@multi_target_tags@\n".to_string(),
        ),
    };

    let regenerate_configure = Edit::Command {
        working_directory: "gcc".into(),
        program: config.autoconf269.clone(),
        arguments: vec![],
    };

    let transform = Transform {
        edits: vec![
            add_capture_function,
            add_capture_loop,
            add_makefile_variable,
            regenerate_configure,
        ],
        log: vec![
            LogEntry::new(
                "gcc/configure.ac",
                Some("mt_capture_config"),
                "New; capture every enabled target's config.gcc output as \
                 mt-config-<tag>.sh and substitute multi_target_tags.",
            ),
            LogEntry::new("gcc/configure", None, "Regenerate."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("multi_target_tags"),
                "New substituted variable.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/01-capture-config".into(),
        title: "configure: Capture each enabled target's config.gcc output"
            .into(),
        body: vec![
            "The multi-target build machinery needs every enabled \
             target's config.gcc variables — tm_file, md_file, \
             extra_options, extra_modes and the rest — so configure now \
             writes them as mt-config-<tag>.sh files in the gcc build \
             directory, one per enabled target including the primary. \
             The tag, the first triplet component sanitized to an \
             identifier, names the per-target build directories and \
             generated symbols, and two targets sharing a tag is an \
             error. The primary's variables are emitted from the main \
             configuration's own values, since a pristine re-run would \
             lose its legitimate with_* defaults; secondary targets are \
             sourced in the same pristine subshell as the readiness \
             probe, with the same defaulting rules the main \
             configuration applies. Both capture the state before \
             configure's late uniform appends (defaults.h, tm-preds.h), \
             which the consumers replicate identically for every \
             target. Single-target builds write nothing."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
