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
//!
//! Established by commit 3's compile check: insn-modes-inline.h bakes
//! the CONST_MODE_* constness into its function-local extern
//! declarations, so the union insn-modes.h must be paired with a
//! constness-matched inline header — the merge tool emits it in a
//! later commit (validated meanwhile with a hand-matched one).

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
        Ok(vec![
            genmodes_dump_commit(),
            genmodes_merge_commit(),
            union_header_commit(),
            union_inline_header_commit(),
            target_mode_tables_commit(),
            max_hard_registers_commit(),
            target_format_tables_commit(),
            poly_int_conversion_commit(),
        ])
    }
}

/// Commit 8: the poly_int seam. The plan's "checked conversion" already
/// exists upstream: POLY_INT_CONVERSION gates poly_int's operator C
/// (gcc_checking_assert (is_constant ())), and coretypes.h enables it
/// for target code of single-coefficient builds only — core never sees
/// it, which is exactly the containment the multi-target design needs.
/// The commit therefore only widens the condition: target code of a
/// port whose NATIVE coefficient count is 1 keeps the conversion in a
/// multi-target build whose build-wide count is the maximum (2 with
/// aarch64), with the assert catching any value that actually uses the
/// higher coefficients. MT_NATIVE_POLY_COEFFS is defined by the
/// multi-target build glue in the port's tm context; no current build
/// defines it, so this is preprocessor-identical everywhere today.
fn poly_int_conversion_commit() -> CommitPlan {
    let widen_condition = Edit::Anchored {
        file: "gcc/coretypes.h".into(),
        anchor: Anchor::once(
            "p05c8-condition",
            concat!(
                "/* On targets that don't need polynomial offsets, target-specific code\n",
                "   should be able to treat poly_int like a normal constant, with a\n",
                "   conversion operator going from the former to the latter.  We also\n",
                "   allow this for gencondmd.cc for all targets, so that we can treat\n",
                "   machine_modes as enums without causing build failures.  */\n",
                "#if (defined (IN_TARGET_CODE) \\\n",
                "     && (defined (USE_ENUM_MODES) || NUM_POLY_INT_COEFFS == 1))\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* On targets that don't need polynomial offsets, target-specific code\n",
                "   should be able to treat poly_int like a normal constant, with a\n",
                "   conversion operator going from the former to the latter.  We also\n",
                "   allow this for gencondmd.cc for all targets, so that we can treat\n",
                "   machine_modes as enums without causing build failures.  A\n",
                "   multi-target build uses the maximum coefficient count over the\n",
                "   enabled targets; the code of a target whose native count is 1\n",
                "   (MT_NATIVE_POLY_COEFFS, from its tm context) keeps the\n",
                "   conversion, with the is_constant assertion catching any value\n",
                "   that actually uses the higher coefficients.  */\n",
                "#if (defined (IN_TARGET_CODE) \\\n",
                "     && (defined (USE_ENUM_MODES) \\\n",
                "\t || NUM_POLY_INT_COEFFS == 1 \\\n",
                "\t || (defined (MT_NATIVE_POLY_COEFFS) \\\n",
                "\t     && MT_NATIVE_POLY_COEFFS == 1)))\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![widen_condition],
        log: vec![LogEntry::new(
            "gcc/coretypes.h",
            Some("POLY_INT_CONVERSION"),
            "Keep the conversion for target code whose native coefficient \
             count is 1 in multi-target builds.",
        )],
    };

    CommitPlan {
        slug: "p05-superset/08-poly-int-conversion".into(),
        title: "Keep poly_int conversions for single-coefficient target code"
            .into(),
        body: vec![
            "A multi-target build compiles everything with the maximum \
             NUM_POLY_INT_COEFFS over the enabled targets — 2 once \
             aarch64 is enabled — but the ports whose native count is 1 \
             are written with poly_int's implicit conversion to \
             constants. That conversion already has exactly the needed \
             semantics: POLY_INT_CONVERSION gates an operator C whose \
             gcc_checking_assert (is_constant ()) rejects any value that \
             uses the higher coefficients, and coretypes.h enables it \
             for target code only, so core never depends on it. Widen \
             the condition so target code of a port with \
             MT_NATIVE_POLY_COEFFS == 1 — defined by the multi-target \
             build in the port's tm context — keeps the conversion under \
             a wider build-wide count. On such a target every value is \
             degenerate (the higher coefficients are zero by \
             construction), so the assertion is a true invariant, not a \
             restriction. No current build defines the macro, and the \
             enabled arms of the condition are unchanged, so every \
             build today is preprocessor-identical."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 7: the per-target floating point format table, the seam the
/// commit-1 dumps demanded (m68k's SF and DF use the motorola formats
/// statically, so REAL_MODE_FORMAT is per-target data wholesale).
/// mode_tables gains real_format_for_mode, indexed exactly as real.h's
/// global — the union float modes, then the decimal float modes — and
/// genmodes-merge -d emits it from the dumped format names, which are
/// the real.cc format symbols. Runtime format adjustments (x86's XF and
/// BF) keep flowing through the target's init_adjust_machine_modes, as
/// with genmodes' own static table.
fn target_format_tables_commit() -> CommitPlan {
    let forward_declare = Edit::Anchored {
        file: "gcc/mode-tables.h".into(),
        anchor: Anchor::once("p05c7-forward", "#define GCC_MODE_TABLES_H\n"),
        operation: Operation::InsertAfter("\nstruct real_format;\n".to_string()),
    };
    let add_member = Edit::Anchored {
        file: "gcc/mode-tables.h".into(),
        anchor: Anchor::once(
            "p05c7-member",
            concat!(
                "  /* The target's narrowest mode of each class, not the union's: the\n",
                "     union MIN_MODE_* bounds may name modes this target lacks.  */\n",
                "  unsigned short class_narrowest_mode[MAX_MODE_CLASS];\n",
            ),
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n",
                "  /* Indexed as real.h's real_format_for_mode: the float modes,\n",
                "     then the decimal float modes; null for modes this target\n",
                "     lacks.  */\n",
                "  const struct real_format *real_format_for_mode[NUM_MODE_FLOAT\n",
                "\t\t\t\t\t\t + NUM_MODE_DECIMAL_FLOAT];\n",
            )
            .to_string(),
        ),
    };

    let include_real = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c7-include-real",
            concat!(
                "\t  \"#include \\\"coretypes.h\\\"\\n\"\n",
                "\t  \"#include \\\"mode-tables.h\\\"\\n\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t  \"#include \\\"coretypes.h\\\"\\n\"\n",
                "\t  \"#include \\\"real.h\\\"\\n\"\n",
                "\t  \"#include \\\"mode-tables.h\\\"\\n\\n\");\n",
            )
            .to_string(),
        ),
    };
    let emit_formats = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c7-emit-formats",
            concat!(
                "  printf (\"  }\\n};\\n\");\n",
                "  printf (\"\\n#undef MODE_MASK\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"  },\\n\");\n",
                "\n",
                "  printf (\"  /* real_format_for_mode */\\n  {\\n\");\n",
                "  for (int c = 0; c < MAX_MODE_CLASS; c++)\n",
                "    {\n",
                "      if (c != MODE_FLOAT && c != MODE_DECIMAL_FLOAT)\n",
                "\tcontinue;\n",
                "      for (size_t i = 0; i < union_modes.size (); i++)\n",
                "\t{\n",
                "\t  if (union_modes[i].cl != c)\n",
                "\t    continue;\n",
                "\t  const target_mode &record = union_modes[i].per_target[target];\n",
                "\t  if (record.present && record.format != \"-\"\n",
                "\t      && record.format != \"0\")\n",
                "\t    printf (\"    &%s,\\t\\t/* %s */\\n\", record.format.c_str (),\n",
                "\t\t    union_modes[i].name.c_str ());\n",
                "\t  else\n",
                "\t    printf (\"    0,\\t\\t/* %s */\\n\",\n",
                "\t\t    union_modes[i].name.c_str ());\n",
                "\t}\n",
                "    }\n",
                "  printf (\"  }\\n};\\n\");\n",
                "  printf (\"\\n#undef MODE_MASK\\n\");\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![forward_declare, add_member, include_real, emit_formats],
        log: vec![
            LogEntry::new("gcc/mode-tables.h", Some("real_format"), "Forward-declare."),
            LogEntry::new(
                "gcc/mode-tables.h",
                Some("mode_tables"),
                "Add real_format_for_mode.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_target_tables"),
                "Emit it, and include real.h in the data files.",
            ),
        ],
    };

    CommitPlan {
        slug: "p05-superset/07-target-format-tables".into(),
        title: "genmodes-merge: Emit the per-target floating point formats".into(),
        body: vec![
            "The prototype targets disagree on floating point formats \
             statically — m68k's SF and DF use the motorola formats — so \
             REAL_MODE_FORMAT is per-target data wholesale, not only for \
             the modes with runtime format adjustments. mode_tables \
             gains real_format_for_mode, indexed exactly as real.h's \
             global (the union's float modes, then its decimal float \
             modes; null for modes the target lacks), and the -d data \
             files initialize it from the dumped format names, which are \
             the format symbols of real.cc. Runtime format adjustments, \
             such as XFmode's on x86, keep flowing through the target's \
             init_adjust_machine_modes, exactly as they overwrite \
             genmodes' own static table today. Activation copies the \
             table like the rest; single-target builds are unchanged."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // The emitted row comments live inside string literals.
        style_allowances: vec!["dot, space, space, end of comment"],
    }
}

/// Commit 6: MAX_HARD_REGISTERS. HARD_REG_SET's representation and the
/// per-register arrays of target_hard_regs are layout shared between
/// core and every port linked into one binary, so a multi-target build
/// must size them for the largest enabled target. The new macro
/// defaults to FIRST_PSEUDO_REGISTER, making single-target builds
/// preprocessor-identical (validated by byte-identical cc1 binaries);
/// iteration bounds deliberately stay FIRST_PSEUDO_REGISTER, so the
/// bits and entries past the active target's registers stay zero and
/// loops do not slow down.
fn max_hard_registers_commit() -> CommitPlan {
    let add_default = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p05c6-defaults",
            concat!(
                "#ifndef DWARF_FRAME_REGISTERS\n",
                "#define DWARF_FRAME_REGISTERS FIRST_PSEUDO_REGISTER\n",
                "#endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p05-defaults-max-hard-registers.h"
            )
            .to_string(),
        ),
    };

    let mut edits = vec![add_default];
    let mut swap = |id: &'static str, needle: &'static str| {
        edits.push(Edit::Anchored {
            file: "gcc/hard-reg-set.h".into(),
            anchor: Anchor::once(id, needle),
            operation: Operation::Replace(
                needle.replace("FIRST_PSEUDO_REGISTER", "MAX_HARD_REGISTERS"),
            ),
        });
    };

    swap(
        "p05c6-representation",
        concat!(
            "#if FIRST_PSEUDO_REGISTER <= HOST_BITS_PER_WIDEST_FAST_INT\n",
            "\n",
            "typedef HARD_REG_ELT_TYPE HARD_REG_SET;\n",
        ),
    );
    swap(
        "p05c6-longs",
        " ((FIRST_PSEUDO_REGISTER + HOST_BITS_PER_WIDEST_FAST_INT - 1)\t\\\n",
    );
    swap(
        "p05c6-bit-macros",
        concat!(
            "#if FIRST_PSEUDO_REGISTER <= HOST_BITS_PER_WIDEST_FAST_INT\n",
            "\n",
            "#define SET_HARD_REG_BIT(SET, BIT)  \\\n",
        ),
    );
    swap(
        "p05c6-global-regs",
        "extern char global_regs[FIRST_PSEUDO_REGISTER];\n",
    );
    swap(
        "p05c6-fixed-regs",
        "  char x_fixed_regs[FIRST_PSEUDO_REGISTER];\n",
    );
    swap(
        "p05c6-call-used-regs",
        "  char x_call_used_regs[FIRST_PSEUDO_REGISTER];\n",
    );
    swap(
        "p05c6-alloc-order",
        "  int x_reg_alloc_order[FIRST_PSEUDO_REGISTER];\n",
    );
    swap(
        "p05c6-inv-alloc-order",
        "  int x_inv_reg_alloc_order[FIRST_PSEUDO_REGISTER];\n",
    );
    swap(
        "p05c6-reg-names",
        "  const char *x_reg_names[FIRST_PSEUDO_REGISTER];\n",
    );

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new("gcc/defaults.h", Some("MAX_HARD_REGISTERS"), "New."),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("HARD_REG_SET"),
                "Choose the representation by MAX_HARD_REGISTERS.",
            ),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("HARD_REG_SET_LONGS"),
                "Compute from it.",
            ),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("SET_HARD_REG_BIT"),
                "Select the single-word implementations by it.",
            ),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("global_regs"),
                "Size by MAX_HARD_REGISTERS.",
            ),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("target_hard_regs"),
                "Size the per-register arrays by MAX_HARD_REGISTERS.",
            ),
        ],
    };

    CommitPlan {
        slug: "p05-superset/06-max-hard-registers".into(),
        title: "Size HARD_REG_SET by the new MAX_HARD_REGISTERS".into(),
        body: vec![
            "HARD_REG_SET's representation and the per-register arrays of \
             target_hard_regs are layout shared between core and every \
             port linked into one binary, so a multi-target build must \
             size them for the largest enabled target: the configure \
             machinery will define MAX_HARD_REGISTERS as the maximum \
             FIRST_PSEUDO_REGISTER over the enabled targets. The default \
             is FIRST_PSEUDO_REGISTER itself, which makes single-target \
             builds preprocessor-identical to today. Iteration bounds \
             deliberately stay FIRST_PSEUDO_REGISTER: the bits and \
             entries past the active target's registers hold zero, and \
             register loops do not slow down for targets with few \
             registers."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 5: the per-target mode value tables. mode-tables.h defines
/// struct mode_tables — every machmode.h table with per-target values,
/// at the union numbering, absent modes zero — and the descriptor gains
/// a null-until-p07 pointer to it. genmodes-merge -d <target> emits one
/// target's instance as pure context-free data: the wider skip-chain
/// and double-size walks are replicated per target from the dumped
/// links, class_narrowest_mode holds the target's narrowest (the union
/// MIN_MODE_* bounds may name modes the target lacks), and the
/// per-target init_adjust_machine_modes deliberately stays OUT of the
/// data: it is name-keyed generated code that the multi-target build
/// compiles from the target's own genmodes output against the union
/// enum, in the target's tm context.
fn target_mode_tables_commit() -> CommitPlan {
    let new_header = Edit::NewFile {
        path: "gcc/mode-tables.h".into(),
        contents: include_str!("../../templates/gcc/mode-tables.h").to_string(),
    };

    let forward_declare = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once("p05c5-backend-h-forward", "class data_in;\n"),
        operation: Operation::InsertAfter("struct mode_tables;\n".to_string()),
    };
    let add_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p05c5-backend-h-field",
            "  struct cl_target_option_ops option_ops;\n",
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n",
                "  /* The target's machine mode value tables at the union\n",
                "     numbering (mode-tables.h); null outside multi-target\n",
                "     builds.  */\n",
                "  const struct mode_tables *mode_tables;\n",
            )
            .to_string(),
        ),
    };
    let initialize_field = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p05c5-registry-init",
            "    cl_target_option_stream_in\n  }\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "    cl_target_option_stream_in\n",
                "  },\n",
                "\n",
                "  /* Per-target mode tables exist only in multi-target builds;\n",
                "     the build glue fills this in.  */\n",
                "  NULL\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let add_tables_emission = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c5-tables-emission",
            concat!(
                "/* True if MODE is a boolean mode (for the first target that has\n",
                "   it; divergence shows up in the report as a non-uniform boolean\n",
                "   property).  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p05-merge-tables-emission.cc")
                .to_string(),
        ),
    };

    let update_usage = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c5-usage",
            concat!(
                "   With -h the tool emits the union insn-modes.h, with -i the\n",
                "   matching insn-modes-inline.h; without either, a report of the\n",
                "   union.  The emission of the per-target value tables comes with\n",
                "   the multi-target build integration.\n",
                "\n",
                "   Usage: genmodes-merge [-h|-i] <name>=<dump> <name>=<dump> ...  */\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "   With -h the tool emits the union insn-modes.h, with -i the\n",
                "   matching insn-modes-inline.h, and with -d <target> the value\n",
                "   tables of one target at the union numbering (mode-tables.h);\n",
                "   without a flag, a report of the union.\n",
                "\n",
                "   Usage: genmodes-merge [-h|-i|-d <target>] <name>=<dump> ...  */\n",
            )
            .to_string(),
        ),
    };
    let parse_flag = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c5-parse-flag",
            concat!(
                "  bool emit_header = false, emit_inline = false;\n",
                "  int first_argument = 1;\n",
                "  if (argc > 1 && !strcmp (argv[1], \"-h\"))\n",
                "    {\n",
                "      emit_header = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  else if (argc > 1 && !strcmp (argv[1], \"-i\"))\n",
                "    {\n",
                "      emit_inline = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  if (argc - first_argument < 2)\n",
                "    fatal (\"usage: %s [-h|-i] <name>=<dump> <name>=<dump> ...\",\n",
                "\t   progname);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  bool emit_header = false, emit_inline = false;\n",
                "  std::string tables_target;\n",
                "  int first_argument = 1;\n",
                "  if (argc > 1 && !strcmp (argv[1], \"-h\"))\n",
                "    {\n",
                "      emit_header = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  else if (argc > 1 && !strcmp (argv[1], \"-i\"))\n",
                "    {\n",
                "      emit_inline = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  else if (argc > 2 && !strcmp (argv[1], \"-d\"))\n",
                "    {\n",
                "      tables_target = argv[2];\n",
                "      first_argument = 3;\n",
                "    }\n",
                "  if (argc - first_argument < 2)\n",
                "    fatal (\"usage: %s [-h|-i|-d <target>] <name>=<dump> ...\",\n",
                "\t   progname);\n",
            )
            .to_string(),
        ),
    };
    let dispatch = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c5-dispatch",
            concat!(
                "  if (emit_header || emit_inline)\n",
                "    {\n",
                "      if (emit_header)\n",
                "\temit_union_header ();\n",
                "      else\n",
                "\temit_union_inline_header ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  if (emit_header || emit_inline || !tables_target.empty ())\n",
                "    {\n",
                "      if (emit_header)\n",
                "\temit_union_header ();\n",
                "      else if (emit_inline)\n",
                "\temit_union_inline_header ();\n",
                "      else\n",
                "\temit_target_tables (tables_target);\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            new_header,
            forward_declare,
            add_field,
            initialize_field,
            add_tables_emission,
            update_usage,
            parse_flag,
            dispatch,
        ],
        log: vec![
            LogEntry::new("gcc/mode-tables.h", None, "New file."),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("mode_tables"),
                "Forward-declare.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the mode_tables field.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize mode_tables to null.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_target_tables"),
                "New, with its row producers.",
            ),
            LogEntry::new("gcc/genmodes-merge.cc", Some("main"), "Handle -d."),
        ],
    };

    CommitPlan {
        slug: "p05-superset/05-target-mode-tables".into(),
        title: "genmodes-merge: Emit the per-target mode value tables".into(),
        body: vec![
            "mode-tables.h defines struct mode_tables — every mode value \
             table machmode.h declares, holding one target's values at \
             the union numbering, with absent modes zero — and the \
             backend descriptor gains a pointer to it, null until the \
             multi-target build glue fills it in. genmodes-merge -d \
             <target> emits one target's instance as pure context-free \
             data: the wider skip-chain and double-size walks are \
             replicated per target from the dumped links, and \
             class_narrowest_mode holds the target's own narrowest mode \
             of each class, since the union MIN_MODE_* bounds may name \
             modes the target lacks. The target's \
             init_adjust_machine_modes deliberately stays out of the \
             data file: it is name-keyed generated code, so the \
             multi-target build compiles it from the target's own \
             genmodes output against the union enum, inside the \
             target's tm context, and activation runs it after copying \
             the tables. Single-target builds are unchanged."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // The usage text and the emitted row comments, all inside
        // string literals.
        style_allowances: vec![
            "there should be no space before a left square bracket",
            "dot, space, space, end of comment",
        ],
    }
}

/// Commit 4: emit the union insn-modes-inline.h under -i, closing the
/// pairing contract commit 3's compile check exposed (the inline header
/// bakes the CONST_MODE_* constness into function-local externs). A
/// mode gets an inline fast path only when every contributing target
/// computes the same value and none adjusts it at run time; everything
/// else falls to the table. The bytesize-adjustment propagation to
/// containing modes (genmodes' emit_mode_size_inline) is replicated
/// from the component links. mode_inner and mode_unit_precision keep
/// their const externs exactly as genmodes emits them — per-target
/// link tables need machmode.h's declarations to learn the same
/// constness story, which belongs to the value-table commit.
fn union_inline_header_commit() -> CommitPlan {
    let extract_variance = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c4-variance-extract",
            concat!(
                "  /* A property is constant only if no target adjusts it at run time\n",
                "     and the targets agree on it, since activation installs the active\n",
                "     target's values.  */\n",
                "  bool nunits_variant = false, bytesize_variant = false;\n",
                "  bool alignment_variant = false, ibit_variant = false;\n",
                "  bool fbit_variant = false;\n",
                "  for (size_t i = 0; i < union_modes.size (); i++)\n",
                "    {\n",
                "      std::string variants = variant_properties (union_modes[i]);\n",
                "      if (variants.find (\"ncomponents\") != std::string::npos\n",
                "\t  || variants.find (\"precision\") != std::string::npos)\n",
                "\tnunits_variant = true;\n",
                "      if (variants.find (\"bytesize\") != std::string::npos)\n",
                "\tbytesize_variant = true;\n",
                "      if (variants.find (\"alignment\") != std::string::npos)\n",
                "\talignment_variant = true;\n",
                "      if (variants.find (\"ibit\") != std::string::npos)\n",
                "\tibit_variant = true;\n",
                "      if (variants.find (\"fbit\") != std::string::npos)\n",
                "\tfbit_variant = true;\n",
                "    }\n",
                "  printf (\"#define CONST_MODE_NUNITS%s\\n\", nunits_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_PRECISION%s\\n\", nunits_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_SIZE%s\\n\",\n",
                "\t  bytesize_variant || nunits_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_UNIT_SIZE%s\\n\", bytesize_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_BASE_ALIGN%s\\n\",\n",
                "\t  alignment_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_IBIT%s\\n\", ibit_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_FBIT%s\\n\", fbit_variant ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_MASK%s\\n\", nunits_variant ? \"\" : \" const\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* A property is constant only if no target adjusts it at run time\n",
                "     and the targets agree on it, since activation installs the active\n",
                "     target's values.  */\n",
                "  union_variance variance = compute_union_variance ();\n",
                "  printf (\"#define CONST_MODE_NUNITS%s\\n\", variance.nunits ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_PRECISION%s\\n\",\n",
                "\t  variance.nunits ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_SIZE%s\\n\",\n",
                "\t  variance.bytesize || variance.nunits ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_UNIT_SIZE%s\\n\",\n",
                "\t  variance.bytesize ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_BASE_ALIGN%s\\n\",\n",
                "\t  variance.alignment ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_IBIT%s\\n\", variance.ibit ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_FBIT%s\\n\", variance.fbit ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_MASK%s\\n\", variance.nunits ? \"\" : \" const\");\n",
            )
            .to_string(),
        ),
    };

    let add_inline_emission = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c4-inline-emission",
            concat!(
                "/* True if MODE is a boolean mode (for the first target that has\n",
                "   it; divergence shows up in the report as a non-uniform boolean\n",
                "   property).  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p05-merge-inline-emission.cc")
                .to_string(),
        ),
    };

    let update_usage = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c4-usage",
            concat!(
                "   With -h the tool emits the union insn-modes.h; without it, a\n",
                "   report of the union.  The emission of the per-target value\n",
                "   tables comes with the multi-target build integration.\n",
                "\n",
                "   Usage: genmodes-merge [-h] <name>=<dump> <name>=<dump> ...  */\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "   With -h the tool emits the union insn-modes.h, with -i the\n",
                "   matching insn-modes-inline.h; without either, a report of the\n",
                "   union.  The emission of the per-target value tables comes with\n",
                "   the multi-target build integration.\n",
                "\n",
                "   Usage: genmodes-merge [-h|-i] <name>=<dump> <name>=<dump> ...  */\n",
            )
            .to_string(),
        ),
    };
    let parse_flag = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c4-parse-flag",
            concat!(
                "  bool emit_header = false;\n",
                "  int first_argument = 1;\n",
                "  if (argc > 1 && !strcmp (argv[1], \"-h\"))\n",
                "    {\n",
                "      emit_header = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  if (argc - first_argument < 2)\n",
                "    fatal (\"usage: %s [-h] <name>=<dump> <name>=<dump> ...\", progname);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  bool emit_header = false, emit_inline = false;\n",
                "  int first_argument = 1;\n",
                "  if (argc > 1 && !strcmp (argv[1], \"-h\"))\n",
                "    {\n",
                "      emit_header = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  else if (argc > 1 && !strcmp (argv[1], \"-i\"))\n",
                "    {\n",
                "      emit_inline = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  if (argc - first_argument < 2)\n",
                "    fatal (\"usage: %s [-h|-i] <name>=<dump> <name>=<dump> ...\",\n",
                "\t   progname);\n",
            )
            .to_string(),
        ),
    };
    let rebuild_map_and_dispatch = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c4-dispatch",
            concat!(
                "  std::sort (union_modes.begin (), union_modes.end (), union_order);\n",
                "\n",
                "  if (emit_header)\n",
                "    {\n",
                "      emit_union_header ();\n",
                "      if (fflush (stdout) || fclose (stdout))\n",
                "\treturn FATAL_EXIT_CODE;\n",
                "      return SUCCESS_EXIT_CODE;\n",
                "    }\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  std::sort (union_modes.begin (), union_modes.end (), union_order);\n",
                "  /* The sort shuffled the indexes the name map holds.  */\n",
                "  for (size_t i = 0; i < union_modes.size (); i++)\n",
                "    union_index_by_name[union_modes[i].name] = i;\n",
                "\n",
                "  if (emit_header || emit_inline)\n",
                "    {\n",
                "      if (emit_header)\n",
                "\temit_union_header ();\n",
                "      else\n",
                "\temit_union_inline_header ();\n",
                "      if (fflush (stdout) || fclose (stdout))\n",
                "\treturn FATAL_EXIT_CODE;\n",
                "      return SUCCESS_EXIT_CODE;\n",
                "    }\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            extract_variance,
            add_inline_emission,
            update_usage,
            parse_flag,
            rebuild_map_and_dispatch,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("union_variance"),
                "New; extracted from emit_union_header.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_union_inline_header"),
                "New; likewise union_index_of, unit_index, \
                 bytesize_adjusted_p, emit_inline_head and emit_inline_tail.",
            ),
            LogEntry::new("gcc/genmodes-merge.cc", Some("main"), "Handle -i."),
        ],
    };

    CommitPlan {
        slug: "p05-superset/04-union-inline-header".into(),
        title: "genmodes-merge: Emit the union insn-modes-inline.h".into(),
        body: vec![
            "insn-modes-inline.h bakes the CONST_MODE_* constness into \
             function-local extern declarations, so the union insn-modes.h \
             must be paired with a matching inline header. Under -i the \
             tool emits it, mirroring genmodes' emit_insn_modes_inline_h: \
             a mode gets an inline fast path only when every contributing \
             target computes the same value and none adjusts it at run \
             time, and everything else falls back to the table, which \
             activation fills with the active target's values. The \
             bytesize-adjustment propagation to containing modes is \
             replicated from the component links. mode_inner and \
             mode_unit_precision keep their const externs exactly as \
             genmodes emits them: modes whose links or unit precision \
             differ between targets simply lose the fast path here, and \
             teaching machmode.h a constness macro for those tables \
             belongs to the per-target value-table work. Single-target \
             builds are unchanged."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // All inside string literals: the emitted footer and prologue
        // texts and the usage text.
        style_allowances: vec![
            "dot, space, space, end of comment",
            "there should be no space before a left square bracket",
            "there should be exactly one space between function name and \
             parenthesis",
        ],
    }
}

/// Commit 3: emit the union insn-modes.h. The dump gains param records
/// for the four global values the header needs that per-mode records
/// cannot supply (bits_per_unit, the two MAX_BITSIZE maxima, and
/// NUM_POLY_INT_COEFFS, which is a modes.def compile-time define);
/// genmodes-merge learns to read them and, under -h, to emit a union
/// insn-modes.h that mirrors genmodes' emit_insn_modes_h: class-major
/// enum in order of first appearance across the dumps (the primary
/// target's layout leads), the MODE_BOOL carve-out, per-class ranges
/// and NUM_* defines, CONST_MODE_* constness demoted when any target
/// adjusts a property or the targets disagree on it, and superset
/// maxima. The report ordering switches from name order to the same
/// first-appearance order so both outputs agree.
fn union_header_commit() -> CommitPlan {
    let dump_params = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p05c3-dump-params",
            "  printf (\"genmodes-dump 1\\n\");\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p05-genmodes-dump-params.cc")
                .to_string(),
        ),
    };

    let merge_usage = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-merge-usage",
            concat!(
                "   For now the tool reports the union; the emission of the union\n",
                "   headers and the per-target value tables comes with the multi-target\n",
                "   build integration.\n",
                "\n",
                "   Usage: genmodes-merge <name>=<dump> <name>=<dump> ... > report.  */\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "   With -h the tool emits the union insn-modes.h; without it, a\n",
                "   report of the union.  The emission of the per-target value\n",
                "   tables comes with the multi-target build integration.\n",
                "\n",
                "   Usage: genmodes-merge [-h] <name>=<dump> <name>=<dump> ...  */\n",
            )
            .to_string(),
        ),
    };
    let merge_param_globals = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-merge-globals",
            "static std::map<std::string, size_t> union_index_by_name;\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p05-merge-param-globals.cc")
                .to_string(),
        ),
    };
    let merge_first_seen_field = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-first-seen-field",
            concat!(
                "struct union_mode\n",
                "{\n",
                "  std::string name;\n",
                "  int cl;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "struct union_mode\n",
                "{\n",
                "  std::string name;\n",
                "  int cl;\n",
                "  size_t first_seen;\n",
            )
            .to_string(),
        ),
    };
    let merge_first_seen_set = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-first-seen-set",
            concat!(
                "      union_mode *mode = &union_modes.back ();\n",
                "      mode->name = name;\n",
                "      mode->cl = cl;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      union_mode *mode = &union_modes.back ();\n",
                "      mode->name = name;\n",
                "      mode->cl = cl;\n",
                "      mode->first_seen = union_modes.size () - 1;\n",
            )
            .to_string(),
        ),
    };
    let merge_param_parse = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-param-parse",
            concat!(
                "      else\n",
                "\tfatal (\"%s:%u: unrecognized record %s\", file, line_number,\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p05-merge-param-parse.cc")
                .to_string(),
        ),
    };
    let merge_order = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-order",
            concat!(
                "/* Order the union class-major, then by name.  The final enum layout is\n",
                "   decided by the emission step; this order only serves the report.  */\n",
                "\n",
                "static bool\n",
                "union_order (const union_mode &first, const union_mode &second)\n",
                "{\n",
                "  if (first.cl != second.cl)\n",
                "    return first.cl < second.cl;\n",
                "  return first.name < second.name;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Order the union class-major, then by first appearance across the\n",
                "   dumps, so the primary target's enum layout leads within every\n",
                "   class and later targets append.  */\n",
                "\n",
                "static bool\n",
                "union_order (const union_mode &first, const union_mode &second)\n",
                "{\n",
                "  if (first.cl != second.cl)\n",
                "    return first.cl < second.cl;\n",
                "  return first.first_seen < second.first_seen;\n",
                "}\n",
            )
            .to_string(),
        ),
    };
    let merge_emission = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-emission",
            "/* Order the union class-major, then by first appearance across the\n",
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p05-merge-header-emission.cc")
                .to_string(),
        ),
    };
    let merge_main_flag = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-main-flag",
            concat!(
                "  progname = argv[0];\n",
                "  if (argc < 3)\n",
                "    fatal (\"usage: %s <name>=<dump> <name>=<dump> ... > report\", progname);\n",
                "\n",
                "  std::vector<std::string> dump_files;\n",
                "  for (int i = 1; i < argc; i++)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  progname = argv[0];\n",
                "  bool emit_header = false;\n",
                "  int first_argument = 1;\n",
                "  if (argc > 1 && !strcmp (argv[1], \"-h\"))\n",
                "    {\n",
                "      emit_header = true;\n",
                "      first_argument = 2;\n",
                "    }\n",
                "  if (argc - first_argument < 2)\n",
                "    fatal (\"usage: %s [-h] <name>=<dump> <name>=<dump> ...\", progname);\n",
                "\n",
                "  std::vector<std::string> dump_files;\n",
                "  for (int i = first_argument; i < argc; i++)\n",
            )
            .to_string(),
        ),
    };
    let merge_main_dispatch = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p05c3-main-dispatch",
            concat!(
                "  std::sort (union_modes.begin (), union_modes.end (), union_order);\n",
                "\n",
                "  printf (\"%lu targets, %lu modes in the union\\n\",\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  std::sort (union_modes.begin (), union_modes.end (), union_order);\n",
                "\n",
                "  if (emit_header)\n",
                "    {\n",
                "      emit_union_header ();\n",
                "      if (fflush (stdout) || fclose (stdout))\n",
                "\treturn FATAL_EXIT_CODE;\n",
                "      return SUCCESS_EXIT_CODE;\n",
                "    }\n",
                "\n",
                "  printf (\"%lu targets, %lu modes in the union\\n\",\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            dump_params,
            merge_usage,
            merge_param_globals,
            merge_first_seen_field,
            merge_first_seen_set,
            merge_param_parse,
            merge_order,
            merge_emission,
            merge_main_flag,
            merge_main_dispatch,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("emit_mode_dump"),
                "Dump the global parameters.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("read_dump"),
                "Read param records.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("union_mode"),
                "Add the first_seen field; order the union by it.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_union_header"),
                "New; likewise boolean_mode_p and wrapper_class.",
            ),
            LogEntry::new("gcc/genmodes-merge.cc", Some("main"), "Handle -h."),
        ],
    };

    CommitPlan {
        slug: "p05-superset/03-union-header".into(),
        title: "genmodes-merge: Emit the union insn-modes.h".into(),
        body: vec![
            "The dump gains param records for the four global values the \
             header needs that per-mode records cannot supply — \
             bits_per_unit (which must agree between targets), the two \
             MAX_BITSIZE maxima and NUM_POLY_INT_COEFFS (a modes.def \
             compile-time define), the latter three merged as superset \
             maxima. Under -h, genmodes-merge emits a union insn-modes.h \
             mirroring genmodes' emit_insn_modes_h: a class-major enum \
             whose modes appear in order of first appearance across the \
             dumps, so the primary target's layout leads within every \
             class and later targets append; the MODE_BOOL carve-out; \
             per-class ranges and NUM_* defines; CONST_MODE_* constness \
             demoted when any target adjusts the property at run time or \
             the targets disagree on its value, since activation \
             installs the active target's values; and the superset \
             maxima. Within-class enum order is not globally size-sorted \
             once a later target appends — code that iterates a class in \
             enum order and assumes monotone sizes is per-target-table \
             territory, which the value-table emission addresses. \
             Single-target builds are unchanged: nothing runs either \
             tool."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // Both inside string literals: the emitted header tail and the
        // usage text.
        style_allowances: vec![
            "dot, space, space, end of comment",
            "there should be no space before a left square bracket",
        ],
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
