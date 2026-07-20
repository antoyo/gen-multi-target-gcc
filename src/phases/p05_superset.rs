//! Phase p05-superset: the superset headers — the compile-time constants
//! that shape types and global layouts visible to both core and ports.
//! Done after p06 at the user's request.
//!
//! The riskiest phase of the series. Its first area is the machine_mode
//! enum: every target generates its own mode table (machmode.def plus
//! the port's <port>-modes.def), and a multi-target build needs one
//! union enum whose per-target value tables are reached through the
//! descriptor. The union is computed by a new merge step from
//! machine-readable dumps of each target's table; modes whose static
//! properties conflict across targets (the real case: XFmode is the
//! 80-bit intel format with a runtime bytesize adjustment on i386 and
//! the 96-bit motorola format on m68k) are demoted to runtime-variant.
//!
//! Commit 1 adds the dump side: genmodes -X serializes the complete
//! mode table — including the adjustment expressions, which cannot be
//! evaluated at generation time and are recorded as text — in a stable
//! line-oriented form. The merge tool consumes these dumps in the next
//! commit.
//!
//! Facts established by dumping the three prototype targets (x86_64
//! 129 modes, aarch64 404, m68k 42), which the merge design must honor:
//! - XF collides as expected: intel-96 format with three runtime
//!   adjustments on i386 versus a static motorola format on m68k.
//! - m68k's SF and DF use motorola_*_format STATICALLY, not via runtime
//!   resets as the risk register assumed, so the runtime-variant set is
//!   larger than XF alone: mode formats are per-target data wholesale
//!   (REAL_MODE_FORMAT routes through the descriptor).
//! - The wider chains differ per target (x86 TI widens to OI, m68k TI
//!   widens to nothing), so the wider/2xwider tables are per-target
//!   data, not per-mode union properties.
//! - aarch64 contributes 104 nunits adjustment expressions (SVE); all
//!   adjustments dump as text, m68k has none.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Superset;

impl Phase for Superset {
    fn id(&self) -> &'static str {
        "p05-superset"
    }

    fn title(&self) -> &'static str {
        "Superset headers"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![genmodes_dump_commit(), genmodes_merge_commit()])
    }
}

/// Commit 2: genmodes-merge, the union computation. It reads the -X
/// dumps, errors on same-name/different-class modes, classifies every
/// property of every union mode as uniform or per-target (a runtime
/// adjustment makes a property per-target even when the static values
/// agree), and reports the result deterministically. Link chains and
/// floating point formats are per-target data by design. The emission
/// of the union headers and per-target value tables follows with the
/// multi-target build integration; nothing depends on the tool yet, but
/// it is wired as a gen program so `make build/genmodes-merge` works.
fn genmodes_merge_commit() -> CommitPlan {
    let new_tool = Edit::NewFile {
        path: "gcc/genmodes-merge.cc".into(),
        contents: include_str!("../../templates/gcc/genmodes-merge.cc").to_string(),
    };

    let register_gen_program = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p05c2-genprogerr",
            "genprogerr += $(genprogmd) genrtl modes gtype hooks cfn-macros condmd\n",
        ),
        operation: Operation::Replace(
            concat!(
                "genprogerr += $(genprogmd) genrtl modes modes-merge gtype hooks \\\n",
                "\tcfn-macros condmd\n",
            )
            .to_string(),
        ),
    };
    let add_dependencies = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p05c2-dependencies",
            concat!(
                "build/genmodes.o : genmodes.cc $(BCONFIG_H) $(SYSTEM_H) errors.h\t\t\\\n",
                "  $(HASHTAB_H) machmode.def $(extra_modes_file)\n",
            ),
        ),
        operation: Operation::InsertAfter(
            concat!(
                "build/genmodes-merge.o : genmodes-merge.cc $(BCONFIG_H) $(SYSTEM_H)\t\\\n",
                "  errors.h mode-classes.def\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![new_tool, register_gen_program, add_dependencies],
        log: vec![
            LogEntry::new("gcc/genmodes-merge.cc", None, "New file."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("genprogerr"),
                "Add modes-merge.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("build/genmodes-merge.o"),
                "New dependencies.",
            ),
        ],
    };

    CommitPlan {
        slug: "p05-superset/02-genmodes-merge".into(),
        title: "Add genmodes-merge, the mode-table union computation".into(),
        body: vec![
            "The tool reads the genmodes -X dumps of every enabled target \
             and computes the union mode table: a mode appearing with two \
             different classes is a hard error, and every property of \
             every union mode is classified as uniform — all contributing \
             targets agree and none adjusts it at run time — or \
             per-target. The link chains (component, wider, complex) and \
             the floating point formats are per-target data by design: \
             the prototype targets already disagree on both (m68k's SF \
             and DF use the motorola formats statically, and the wider \
             chains diverge at TI). For now the tool reports the union \
             deterministically; the emission of the union headers and \
             the per-target value tables comes with the multi-target \
             build integration. Nothing depends on it yet — it is wired \
             as a gen program so the build can produce it on demand."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 1: genmodes -X. A per-target genmodes binary already embeds
/// its target's complete mode table (EXTRA_MODES_FILE is baked in at
/// build time); the new flag dumps that table in a stable line-oriented
/// form for the merge step.
fn genmodes_dump_commit() -> CommitPlan {
    let add_dump_function = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once("p05c1-dump-function", "/* Master control.  */\n"),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p05-genmodes-dump.cc").to_string(),
        ),
    };

    let declare_flag = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p05c1-flag",
            "  bool gen_header = false, gen_inlines = false, gen_min = false;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  bool gen_header = false, gen_inlines = false, gen_min = false;\n",
                "  bool gen_dump = false;\n",
            )
            .to_string(),
        ),
    };
    let parse_flag = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p05c1-parse",
            concat!(
                "  else if (argc == 2 && !strcmp (argv[1], \"-m\"))\n",
                "    gen_min = true;\n",
                "  else\n",
                "    {\n",
                "      error (\"usage: %s [-h|-i|-m] > file\", progname);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  else if (argc == 2 && !strcmp (argv[1], \"-m\"))\n",
                "    gen_min = true;\n",
                "  else if (argc == 2 && !strcmp (argv[1], \"-X\"))\n",
                "    gen_dump = true;\n",
                "  else\n",
                "    {\n",
                "      error (\"usage: %s [-h|-i|-m|-X] > file\", progname);\n",
            )
            .to_string(),
        ),
    };
    let dispatch_flag = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p05c1-dispatch",
            concat!(
                "  else if (gen_min)\n",
                "    emit_min_insn_modes_c ();\n",
                "  else\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  else if (gen_min)\n",
                "    emit_min_insn_modes_c ();\n",
                "  else if (gen_dump)\n",
                "    emit_mode_dump ();\n",
                "  else\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![add_dump_function, declare_flag, parse_flag, dispatch_flag],
        log: vec![
            LogEntry::new("gcc/genmodes.cc", Some("emit_mode_dump"), "New."),
            LogEntry::new("gcc/genmodes.cc", Some("main"), "Handle -X."),
        ],
    };

    CommitPlan {
        slug: "p05-superset/01-genmodes-dump".into(),
        title: "genmodes: Add a mode-table dump mode".into(),
        body: vec![
            "A multi-target build computes one union machine_mode enum \
             from the mode tables of every enabled target, and each \
             target's table lives inside its own genmodes binary \
             (EXTRA_MODES_FILE is baked in at build time). The new -X \
             flag dumps the complete table — every mode's static \
             properties and links, plus the ADJUST_* expressions, which \
             cannot be evaluated at generation time and are therefore \
             recorded as text — in a stable line-oriented form. The \
             merge step consumes these dumps; nothing in a single-target \
             build uses the flag."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // The [-h|-i|-m|-X] usage text sits inside a string literal.
        style_allowances: vec!["there should be no space before a left square bracket"],
    }
}
