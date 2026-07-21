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
        Ok(vec![
            capture_config_commit(config),
            mode_machinery_commit(),
            tm_header_commit(config),
        ])
    }
}

/// Commit 2: the per-target mode machinery as Makefile rules. Each
/// enabled target gets a genmodes built against its own modes file
/// (MT_EXTRA_MODES_FILE overrides the configured target's, stringized
/// in genmodes.cc so the recipe passes a bare path), its -X dump, and
/// its insn-modes-data.cc; the union headers and the report come from
/// genmodes-merge over all dumps. Static pattern rules with the tag as
/// the stem; everything sits behind ifneq (multi_target_tags,), inert
/// in single-target builds. The phony mt-check-modes target is the
/// in-tree mode-merge gate.
fn mode_machinery_commit() -> CommitPlan {
    let genmodes_override = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c2-genmodes-override",
            concat!(
                "#ifdef EXTRA_MODES_FILE\n",
                "# define HAVE_EXTRA_MODES 1\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifdef MT_EXTRA_MODES_FILE\n",
                "/* A multi-target build compiles one genmodes per enabled target,\n",
                "   each against its own modes file; the build passes the path\n",
                "   unquoted.  */\n",
                "# undef EXTRA_MODES_FILE\n",
                "# define MT_STRINGIFY_1(path) #path\n",
                "# define MT_STRINGIFY(path) MT_STRINGIFY_1 (path)\n",
                "# define EXTRA_MODES_FILE MT_STRINGIFY (MT_EXTRA_MODES_FILE)\n",
                "#endif\n",
                "\n",
                "#ifdef EXTRA_MODES_FILE\n",
                "# define HAVE_EXTRA_MODES 1\n",
            )
            .to_string(),
        ),
    };

    let add_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c2-makefile-rules",
            concat!(
                "\t$(SHELL) $(srcdir)/../move-if-change tmp-min-modes.cc ",
                "min-insn-modes.cc\n",
                "\t$(STAMP) s-modes-m\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-mode-machinery.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![genmodes_override, add_rules],
        log: vec![
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("EXTRA_MODES_FILE"),
                "Honor an MT_EXTRA_MODES_FILE override.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-modes"),
                "New target, with the per-target genmodes, dump, union and \
                 value-table rules behind it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/02-mode-machinery".into(),
        title: "Build the per-target mode machinery in multi-target builds"
            .into(),
        body: vec![
            "Each enabled target gets its own genmodes, compiled against \
             the target's modes file from the captured configuration: \
             MT_EXTRA_MODES_FILE overrides the configured target's \
             EXTRA_MODES_FILE and is stringized inside genmodes.cc, so \
             the recipe passes a bare path and no quoting travels \
             through make and the shell. The target's -X dump, the \
             union insn-modes.h and insn-modes-inline.h, the union \
             report and the per-target insn-modes-data.cc files all \
             become ordinary build products under mt-<tag>/ and \
             build/mt-<tag>/, written with move-if-change; the phony \
             mt-check-modes target builds them all and is the in-tree \
             mode-merge gate. The rules are static pattern rules with \
             the tag as the stem, sit behind ifneq (multi_target_tags,) \
             and are inert in single-target builds, where mt-check-modes \
             only reports that there is nothing to check. Nothing \
             consumes the union headers yet; the core header swap is a \
             separate step."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // A function-like macro definition cannot have a space before
        // its parameter list; the checker flags it anyway.
        style_allowances: vec![
            "there should be exactly one space between function name and \
             parenthesis",
        ],
    }
}

/// Commit 3: per-target tm.h generation. The mkconfig.sh inputs become
/// final only at the end of configure — tm_defines and
/// target_cpu_default keep gaining conditional, primary-target-policy
/// appends after the capture (x86 --enable-cld, aarch64 branch
/// protection, mips/hpux target_cpu_default edits) — so configure now
/// finishes each mt-config file late with mt_tm_include_list,
/// mt_tm_defines_final and mt_target_cpu_default_final. The primary's
/// values are the main configuration's own finals, making self-mode
/// mt-<tag>/tm.h byte-identical to the build's tm.h by construction;
/// a secondary's captured values are already final. The Makefile rule
/// sources the mt-config file and runs mkconfig.sh inside mt-<tag>/,
/// because mkconfig.sh derives the header guard and the tm.h-only
/// insn-flags.h glue from the output file name and writes its cs-
/// stamp in the working directory.
fn tm_header_commit(config: &Config) -> CommitPlan {
    let finish_capture = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c3-finish-capture",
            "AC_SUBST(target_cpu_default)\n",
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-configure-finish-capture.ac"
            )
            .to_string(),
        ),
    };

    let add_tm_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c3-makefile-tm-rules",
            concat!(
                ".PHONY: mt-check-modes\n",
                "mt-check-modes:\n",
                "\t@echo \"mt-check-modes: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-tm-headers.txt"
            )
            .to_string(),
        ),
    };

    let regenerate_configure = Edit::Command {
        working_directory: "gcc".into(),
        program: config.autoconf269.clone(),
        arguments: vec![],
    };

    let transform = Transform {
        edits: vec![finish_capture, add_tm_rules, regenerate_configure],
        log: vec![
            LogEntry::new(
                "gcc/configure.ac",
                None,
                "Append the mkconfig.sh inputs — the final include list, \
                 tm_defines and target_cpu_default — to each mt-config \
                 file at the end of configure.",
            ),
            LogEntry::new("gcc/configure", None, "Regenerate."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-tm"),
                "New target; generate mt-<tag>/tm.h from the captured \
                 configuration.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/03-tm-headers".into(),
        title: "Generate each enabled target's tm.h in multi-target builds"
            .into(),
        body: vec![
            "The per-target generator and compilation steps all need the \
             target's tm.h, so multi-target builds now generate one per \
             enabled target, as mt-<tag>/tm.h, with the same mkconfig.sh \
             that produces the build's own tm.h. mkconfig.sh derives the \
             header guard and the tm.h-only insn-flags.h and insn-modes.h \
             glue from the output file name and writes its cs- stamp into \
             the working directory, so the rule runs it inside mt-<tag>/ \
             and the generated headers come out exactly like the build's \
             own; the plain options.h and insn-constants.h include names \
             resolve to the per-target files through the include path \
             once those exist. Its inputs become final only at the end \
             of configure — tm_defines and target_cpu_default keep \
             gaining conditional appends after the capture, from \
             configure options that are policy for the configured target \
             only — so configure now finishes each mt-config file with \
             the include list, tm_defines and target_cpu_default the \
             rule consumes. The primary target's values are the main \
             configuration's own final values, and its generated tm.h \
             is therefore byte-identical to the build's tm.h; a \
             secondary target's captured values are already final and \
             get the same defaults.h append and include-list \
             transformation the main configuration applies. The phony \
             mt-check-tm target generates every enabled target's tm.h \
             and reports that there is nothing to check in single-target \
             builds."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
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
