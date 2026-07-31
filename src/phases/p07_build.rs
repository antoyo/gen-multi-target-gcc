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
            options_commit(),
            md_context_headers_commit(config),
            conditions_commit(),
            insn_headers_commit(),
            mt_prefix_commit(),
            emit_units_commit(),
            recog_units_commit(),
            insn_units_commit(),
            attr_units_commit(),
            preds_units_commit(),
            backend_descriptor_commit(),
            registry_table_commit(),
            maxima_commit(),
            options_pad_commit(),
            options_units_commit(),
            gt_headers_commit(),
            port_units_commit(config),
            poly_coeffs_commit(),
            common_units_commit(config),
            hard_registers_commit(),
            pass_by_reference_commit(),
            double_const_commit(),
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

/// Commit 4: per-target options.h. This must precede the md-context
/// commit: the rtl-reader objects compiled in a target's context
/// include tm.h unguarded even as generator files, and the target's
/// tm.h chain starts with options.h. The per-target optionlist reuses
/// the p06 two-block gather verbatim — the common and language block
/// is byte-identical for every target (same input files, same awk),
/// the target block gathers the captured mt_extra_options — so the
/// primary tag's options.h is byte-identical to the build's own.
fn options_commit() -> CommitPlan {
    let add_options_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c4-makefile-options",
            concat!(
                ".PHONY: mt-check-tm\n",
                "mt-check-tm:\n",
                "\t@echo \"mt-check-tm: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-options.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![add_options_rules],
        log: vec![LogEntry::new(
            "gcc/Makefile.in",
            Some("mt-check-options"),
            "New target, with each enabled target's optionlist and \
             options.h rules behind it.",
        )],
    };

    CommitPlan {
        slug: "p07-mt-build/04-options".into(),
        title: "Generate each enabled target's options.h in multi-target \
                builds"
            .into(),
        body: vec![
            "Everything compiled in a target's context includes the \
             target's options.h, through tm.h, so multi-target builds \
             now generate one per enabled target. The per-target \
             optionlist is built exactly like the main configuration's: \
             the common and language block first — the same input files \
             through the same opt-gather.awk run, so it is byte-identical \
             for every enabled target, which is what keeps the common \
             option enumerators build-wide constants — then the \
             BeginTargetOptions marker, then the target's own options \
             from the captured extra_options list. The same opth-gen.awk \
             turns it into mt-<tag>/options.h, and the primary target's \
             file comes out byte-identical to the build's own options.h. \
             The phony mt-check-options target generates every enabled \
             target's options.h and reports that there is nothing to \
             check in single-target builds."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 5: per-target md-context headers — everything a generator
/// program compiled in the target's context (gencondmd, next commit)
/// includes: the native insn-modes.h and insn-modes-inline.h (from
/// the per-target genmodes; distinct from the union headers, which
/// serve core compilation), insn-constants.h (genconstants over the
/// target's md), tm-preds.h and tm-constrs.h (genpreds -h / -c), and
/// tm_p.h (mkconfig.sh inside mt-<tag>/, like tm.h). An md file's
/// mode names resolve against the mode table linked into the reading
/// generator (the aarch64 md names CCFPE, unknown to a
/// primary-context genpreds) and reader behavior sized by
/// NUM_MACHINE_MODES is compiled in, so genpreds is built once per
/// target in the target's own context, exactly as its cross build
/// does: per-target compiles of the objects that include tm.h or the
/// mode tables (rtl, read-rtl, gensupport, print-rtl,
/// min-insn-modes, genpreds itself), the mode-free reader
/// infrastructure shared. genconstants reads only md constants, so
/// the shared binary serves every target. Every md run reads
/// common.md first, exactly like the configured target's $(md_file).
/// tm_p.h needs its include list
/// finished at the end of configure like tm.h's: tm-preds.h is
/// appended to tm_p_file after the capture (uniformly), so the
/// finish block grows mt_tm_p_include_list — the main configuration's
/// own for the primary, the same append-and-transform for
/// secondaries.
fn md_context_headers_commit(config: &Config) -> CommitPlan {
    let finish_primary_tm_p = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c5-finish-primary-tm-p",
            "\techo \"mt_tm_include_list='$tm_include_list'\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\techo \"mt_tm_include_list='$tm_include_list'\"\n",
                "\techo \"mt_tm_p_include_list='$tm_p_include_list'\"\n",
            )
            .to_string(),
        ),
    };

    let finish_secondary_tm_p = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c5-finish-secondary-tm-p",
            concat!(
                "\t{ echo \"# Finished at the end of configure.\"\n",
                "\t  echo \"mt_tm_include_list='$mt_include_list'\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tmt_p_include_list=\n",
                "\tfor f in $mt_tm_p_file tm-preds.h; do\n",
                "\t  case $f in\n",
                "\t    tm-preds.h )\n",
                "\t      mt_p_include_list=\"$mt_p_include_list $f\"\n",
                "\t      ;;\n",
                "\t    * )\n",
                "\t      mt_p_include_list=\"$mt_p_include_list config/$f\"\n",
                "\t      ;;\n",
                "\t  esac\n",
                "\tdone\n",
                "\t{ echo \"# Finished at the end of configure.\"\n",
                "\t  echo \"mt_tm_include_list='$mt_include_list'\"\n",
                "\t  echo \"mt_tm_p_include_list='$mt_p_include_list'\"\n",
            )
            .to_string(),
        ),
    };

    let add_header_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c5-makefile-md-headers",
            concat!(
                ".PHONY: mt-check-options\n",
                "mt-check-options:\n",
                "\t@echo \"mt-check-options: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-md-headers.txt"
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
        edits: vec![
            finish_primary_tm_p,
            finish_secondary_tm_p,
            add_header_rules,
            regenerate_configure,
        ],
        log: vec![
            LogEntry::new(
                "gcc/configure.ac",
                None,
                "Also append mt_tm_p_include_list to each mt-config file.",
            ),
            LogEntry::new("gcc/configure", None, "Regenerate."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-md-headers"),
                "New target, with each enabled target's insn-modes.h, \
                 insn-modes-inline.h, insn-constants.h, tm-preds.h, \
                 tm-constrs.h and tm_p.h rules behind it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/05-md-context-headers".into(),
        title: "Generate each target's md-context headers in multi-target \
                builds"
            .into(),
        body: vec![
            "The next step, a per-target gencondmd, is compiled in the \
             target's own context, and that compile includes a set of \
             generated headers beyond tm.h; multi-target builds now \
             generate them per enabled target. The native insn-modes.h \
             and insn-modes-inline.h come from the target's own \
             genmodes, exactly mirroring the target's cross build — \
             they are distinct from the union headers, which serve core \
             compilation. Every md run reads common.md plus the target's \
             md file, matching the configured target's md_file exactly. \
             An md file's mode names resolve against the mode table \
             linked into the reading generator, and rtl reader behavior \
             sized by NUM_MACHINE_MODES is compiled in, so tm-preds.h \
             and tm-constrs.h come from a per-target genpreds built in \
             the target's own context, exactly as the target's cross \
             build builds it: the objects compiled per target are those \
             that include tm.h or the mode tables, and the mode-free \
             reader infrastructure stays shared. insn-constants.h \
             comes from the shared genconstants, which reads only the \
             md constants and never a mode name. A tm_file entry with a \
             ./ prefix names a header the target's own makefile \
             fragments generate in the build directory, like m68k's \
             sysroot-suffix.h, so the captured tmake_file fragments run \
             as an isolated sub-make inside mt-<tag>/ to produce them; \
             targets without such entries skip the sub-make. tm_p.h is \
             generated like tm.h, by mkconfig.sh \
             running inside mt-<tag>/, and its include list is finished \
             at the end of configure the same way: tm-preds.h joins \
             tm_p_file only after the capture, uniformly for every \
             target, so the finish block appends mt_tm_p_include_list — \
             the main configuration's own value for the primary target, \
             the same append and transformation for secondaries. The \
             phony mt-check-md-headers target generates them all and \
             reports that there is nothing to check in single-target \
             builds."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 6: per-target gencondmd and insn-conditions.md — the
/// single-target build's chokepoint, reproduced per target.
/// genconditions is an rtl-reading generator that includes tm.h, so
/// it is built in the target's context like genpreds; the
/// gencondmd.cc it emits is genuine target code (it evaluates every
/// md condition against the target's headers), compiled with
/// -Imt-<tag> first and the same -fkeep-inline-functions filter-out
/// as the single-target rule, and linked like the single-target
/// gencondmd (errors + libiberty only). The run produces
/// mt-<tag>/insn-conditions.md with the target's own pattern
/// elision; insn-conditions.md carries no self-referential banner,
/// so byte-identity with the target's cross build is the gate. The
/// mt-check-conditions gate prints per-target elision counts, the
/// plan's first-line diagnostic for a wrong target context.
fn conditions_commit() -> CommitPlan {
    let add_conditions_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c6-makefile-conditions",
            concat!(
                ".PHONY: mt-check-md-headers\n",
                "mt-check-md-headers:\n",
                "\t@echo \"mt-check-md-headers: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-conditions.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![add_conditions_rules],
        log: vec![LogEntry::new(
            "gcc/Makefile.in",
            Some("mt-check-conditions"),
            "New target, with the per-target genconditions, gencondmd \
             and insn-conditions.md rules behind it.",
        )],
    };

    CommitPlan {
        slug: "p07-mt-build/06-insn-conditions".into(),
        title: "Build each enabled target's insn-conditions.md in \
                multi-target builds"
            .into(),
        body: vec![
            "Pattern elision — dropping md patterns whose conditions a \
             compiled gencondmd can prove never true — is per target, \
             so multi-target builds now reproduce the single-target \
             chokepoint once per enabled target. genconditions is an \
             rtl-reading generator and includes tm.h, so it is built in \
             the target's context like genpreds. The gencondmd.cc it \
             emits is genuine target code, evaluating every md \
             condition against the target's own headers; it is \
             compiled inside the target's header context, with the \
             same -fkeep-inline-functions filter-out as the \
             single-target rule, and linked exactly like the \
             single-target gencondmd. Running it produces \
             mt-<tag>/insn-conditions.md with the target's own pattern \
             elision, byte-identical to the file the target's cross \
             build produces. The phony mt-check-conditions target \
             builds every enabled target's file and reports how many \
             conditions each target decided at build time — a \
             surprising count is the first sign of a wrong target \
             context — and reports that there is nothing to check in \
             single-target builds. Nothing consumes these files yet; \
             the per-target generator runs that read them come next."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 7: the per-target simple insn header generators — genattr,
/// genattr-common, gencodes, genconfig, genflags and gentarget-def —
/// run over the target's md plus its insn-conditions.md, so each
/// header carries the target's own pattern elision. Every generator
/// is compiled and linked in the target's context like genpreds
/// (uniform, and their objects include tm.h), so the outputs are
/// byte-identical to the target's cross build; the banners carry
/// fixed program names, so the gate is full byte-identity. No symbol
/// renaming yet: headers declare, they do not define, so nothing
/// collides until the generated translation units land, and the
/// rename prologue arrives with them.
fn insn_headers_commit() -> CommitPlan {
    let add_insn_header_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c7-makefile-insn-headers",
            concat!(
                ".PHONY: mt-check-conditions\n",
                "mt-check-conditions:\n",
                "\t@echo \"mt-check-conditions: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-insn-headers.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![add_insn_header_rules],
        log: vec![LogEntry::new(
            "gcc/Makefile.in",
            Some("mt-check-insn-headers"),
            "New target, with each enabled target's insn-attr.h, \
             insn-attr-common.h, insn-codes.h, insn-config.h, \
             insn-flags.h and insn-target-def.h rules behind it.",
        )],
    };

    CommitPlan {
        slug: "p07-mt-build/07-insn-headers".into(),
        title: "Generate each target's insn headers in multi-target builds"
            .into(),
        body: vec![
            "The simple insn header generators — genattr, \
             genattr-common, gencodes, genconfig, genflags and \
             gentarget-def — now run once per enabled target, over the \
             target's md and the insn-conditions.md the previous patch \
             taught the build to produce, so every header carries the \
             target's own pattern elision. Each generator is compiled \
             and linked in the target's context, like genpreds, and \
             its output is byte-identical to what the target's cross \
             build generates. The headers only declare — CODE_FOR_ \
             enumerators, HAVE_ macros, gen_ prototypes, attribute \
             enumerations and the hook initializer glue — so nothing \
             collides at link yet; the symbol renaming that keeps \
             several targets' generated definitions apart arrives with \
             the generated translation units that need it. The phony \
             mt-check-insn-headers target generates them all and \
             reports that there is nothing to check in single-target \
             builds."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 8: the --mt-prefix rename machinery. read-md parses the
/// flag (every generator gets it uniformly), gensupport provides
/// mt_prefix_define, and genflags — whose insn-flags.h reaches both
/// the generated translation units and every port call site through
/// the tm.h chain — emits one object-like rename macro per external
/// generator function, before the prototypes so the macros rename
/// them too. Elided patterns become static inline dummies with no
/// external symbol and keep their names. The renames are emitted
/// from the same pattern walk that emits the prototypes: generated
/// by construction, not a curated list. Single-target runs pass no
/// flag and their output is byte-identical.
fn mt_prefix_commit() -> CommitPlan {
    let parse_option = Edit::Anchored {
        file: "gcc/read-md.cc".into(),
        anchor: Anchor::once(
            "p07c8-read-md-option",
            concat!(
                "\t    else\n",
                "\t      fatal (\"directory name missing after -I option\");\n",
                "\t    continue;\n",
                "\t  }\n",
                "\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-read-md-mt-prefix-option.cc"
            )
            .to_string(),
        ),
    };

    let define_variable = Edit::Anchored {
        file: "gcc/read-md.cc".into(),
        anchor: Anchor::once(
            "p07c8-read-md-variable",
            "void (*include_callback) (const char *);\n",
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n/* The multi-target symbol prefix from --mt-prefix, or ",
                "null.  */\nconst char *mt_prefix;\n",
            )
            .to_string(),
        ),
    };

    let declare_variable = Edit::Anchored {
        file: "gcc/read-md.h".into(),
        anchor: Anchor::once(
            "p07c8-read-md-h",
            "extern void (*include_callback) (const char *);\n",
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n/* The multi-target symbol prefix from --mt-prefix, or ",
                "null.  */\nextern const char *mt_prefix;\n",
            )
            .to_string(),
        ),
    };

    let add_helper = Edit::Anchored {
        file: "gcc/gensupport.cc".into(),
        anchor: Anchor::once(
            "p07c8-gensupport-helper",
            concat!(
                "  dummy.expr = expr;\n",
                "  test = (const struct c_test *)htab_find ",
                "(condition_table, &dummy);\n",
                "  if (!test)\n",
                "    return -1;\n",
                "  return test->value;\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-gensupport-mt-prefix-define.cc"
            )
            .to_string(),
        ),
    };

    let declare_helper = Edit::Anchored {
        file: "gcc/gensupport.h".into(),
        anchor: Anchor::once(
            "p07c8-gensupport-h",
            "extern int maybe_eval_c_test (const char *);\n",
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n/* Emit the multi-target rename macro for the symbol ",
                "STEM NAME when\n   --mt-prefix was given; do nothing ",
                "otherwise.  */\nextern void mt_prefix_define ",
                "(const char *, const char *);\n",
            )
            .to_string(),
        ),
    };

    let emit_renames = Edit::Anchored {
        file: "gcc/genflags.cc".into(),
        anchor: Anchor::once(
            "p07c8-genflags-renames",
            concat!(
                "  /* Print out the prototypes now.  */\n",
                "  dummy = (rtx) 0;\n",
                "  obstack_grow (&obstack, &dummy, sizeof (rtx));\n",
                "  insns = XOBFINISH (&obstack, rtx *);\n",
                "\n",
                "  for (insn_ptr = insns; *insn_ptr; insn_ptr++)\n",
                "    gen_proto (*insn_ptr);\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/p07-genflags-rename-loop.cc"
            )
            .to_string(),
        ),
    };

    let pass_flag = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c8-makefile-flags-run",
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genflags$(build_exeext) ",
                "$(srcdir)/common.md \\\n",
                "\t  $(srcdir)/config/$$mt_md_file mt-$*/insn-conditions.md ",
                "\\\n",
                "\t  > tmp-mt-$*-flags.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genflags$(build_exeext) ",
                "--mt-prefix=mt_$*_ \\\n",
                "\t  $(srcdir)/common.md $(srcdir)/config/$$mt_md_file \\\n",
                "\t  mt-$*/insn-conditions.md > tmp-mt-$*-flags.h\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            parse_option,
            define_variable,
            declare_variable,
            add_helper,
            declare_helper,
            emit_renames,
            pass_flag,
        ],
        log: vec![
            LogEntry::new("gcc/read-md.h", Some("mt_prefix"), "Declare."),
            LogEntry::new(
                "gcc/read-md.cc",
                Some("mt_prefix"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/read-md.cc",
                Some("md_reader::read_md_files"),
                "Handle --mt-prefix.",
            ),
            LogEntry::new(
                "gcc/gensupport.h",
                Some("mt_prefix_define"),
                "Declare.",
            ),
            LogEntry::new(
                "gcc/gensupport.cc",
                Some("mt_prefix_define"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/genflags.cc",
                Some("main"),
                "Emit the rename macros before the prototypes.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                None,
                "Pass --mt-prefix to the per-target genflags run.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/08-mt-prefix".into(),
        title: "Rename each target's generator functions with --mt-prefix"
            .into(),
        body: vec![
            "A multi-target build compiles one copy of the generated md \
             code per enabled target, so their external symbols must \
             land in per-target namespaces. The md readers now accept \
             --mt-prefix=mt_<tag>_, and genflags emits one object-like \
             rename macro per external generator function at the top of \
             insn-flags.h — before the prototypes, so the macros rename \
             them too. insn-flags.h reaches the generated definitions \
             in insn-emit.cc and every port call site through the tm.h \
             chain, so one macro renames the declaration, the \
             definition and all callers alike, address-takers included. \
             The macros are emitted from the same pattern walk that \
             emits the prototypes: the rename set is generated by \
             construction and cannot rot. Elided patterns become static \
             inline dummies with no external symbol and keep their \
             names. Patterns whose HAVE_ conditions differ only at run \
             time still produce externals, exactly as in the target's \
             cross build. Single-target runs pass no flag and generate \
             byte-identical output; the per-target insn-flags.h now \
             differs from the target's cross build exactly by the \
             rename block. The generators that emit the renamed \
             definitions arrive next and use the same helper for the \
             symbols only they know about."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 9: the first per-target generated translation units.
/// genemit runs per target with --mt-prefix (its gen_ definitions
/// rename through the target's insn-flags.h macros, reached via the
/// tm.h chain; the numbered gen_split_/gen_peephole2_ symbols only
/// genemit knows get their macros emitted inline, and insn-recog.cc
/// will emit the same ones before its calls). The insn-emit files
/// compile inside the target's header context with the host
/// compiler — genuine per-target target code, the real proof of the
/// whole context story. genopinit generation rides along because
/// optabs.h reaches insn-opinit.h from every target-code compile;
/// its renames arrive when its own unit is compiled. mt-check-symbols
/// is the plan's nm collision audit: the targets' generated objects
/// must export pairwise disjoint symbol sets.
fn emit_units_commit() -> CommitPlan {
    let rename_splits = Edit::Anchored {
        file: "gcc/genemit.cc".into(),
        anchor: Anchor::once(
            "p07c9-genemit-split-rename",
            concat!(
                "  /* Output the prototype, function name and argument ",
                "declarations.  */\n",
                "  if (GET_CODE (split) == DEFINE_PEEPHOLE2)\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  /* In a multi-target build, rename the function into ",
                "the target's\n",
                "     symbol namespace.  insn-recog.cc emits the same ",
                "macro before\n",
                "     its calls.  */\n",
                "  if (mt_prefix)\n",
                "    fprintf (file, \"#define gen_%s_%d %sgen_%s_%d\\n\",\n",
                "\t     name, info.index, mt_prefix, name, info.index);\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let rename_add_clobbers = Edit::Anchored {
        file: "gcc/genemit.cc".into(),
        anchor: Anchor::once(
            "p07c9-genemit-add-clobbers",
            concat!(
                "  fprintf (file, \"\\n\\nvoid\\nadd_clobbers ",
                "(rtx pattern ATTRIBUTE_UNUSED, int insn_code_number)",
                "\\n\");\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  if (mt_prefix)\n",
                "    fprintf (file, \"\\n#define add_clobbers ",
                "%sadd_clobbers\\n\", mt_prefix);\n",
            )
            .to_string(),
        ),
    };

    let rename_added_clobbers = Edit::Anchored {
        file: "gcc/genemit.cc".into(),
        anchor: Anchor::once(
            "p07c9-genemit-added-clobbers",
            concat!(
                "  fprintf (file, \"\\n\\nbool\\n",
                "added_clobbers_hard_reg_p (int insn_code_number)\\n\");\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  if (mt_prefix)\n",
                "    fprintf (file, \"\\n#define added_clobbers_hard_reg_p \"\n",
                "\t     \"%sadded_clobbers_hard_reg_p\\n\", mt_prefix);\n",
            )
            .to_string(),
        ),
    };

    let add_emit_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c9-makefile-emit",
            concat!(
                ".PHONY: mt-check-insn-headers\n",
                "mt-check-insn-headers:\n",
                "\t@echo \"mt-check-insn-headers: not a multi-target ",
                "build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p07-makefile-emit.txt")
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            rename_splits,
            rename_add_clobbers,
            rename_added_clobbers,
            add_emit_rules,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genemit.cc",
                Some("gen_split"),
                "Emit the rename macro when --mt-prefix is given.",
            ),
            LogEntry::new(
                "gcc/genemit.cc",
                Some("output_add_clobbers"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/genemit.cc",
                Some("output_added_clobbers_hard_reg_p"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "New target; run genopinit and genemit per enabled \
                 target, compile the per-target insn-emit files and \
                 audit the exported symbols for cross-target \
                 collisions.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/09-emit-units".into(),
        title: "Compile each target's insn-emit units in multi-target \
                builds"
            .into(),
        body: vec![
            "The first per-target generated translation units: genemit \
             runs once per enabled target, with --mt-prefix, and the \
             resulting insn-emit files compile inside the target's \
             header context with the host compiler, exactly as in the \
             target's cross build. The gen_ definitions rename through \
             the macros the target's insn-flags.h carries, reached \
             through the tm.h chain; the numbered gen_split_ and \
             gen_peephole2_ functions are known only to genemit, which \
             now emits their rename macros itself, and insn-recog.cc \
             emits the same macros before its calls when it arrives. \
             The fixed-name entry points insn-emit.cc defines — \
             add_clobbers and added_clobbers_hard_reg_p — get their \
             rename macros the same way; their core callers reach them \
             through the backend descriptor when the registry wiring \
             lands. genopinit also runs per target here, because \
             optabs.h reaches insn-opinit.h from every target-code \
             compile; its own translation unit, and the renames for \
             the symbols it emits, are wired up with the remaining \
             generated units. \
             The new mt-check-symbols gate is the collision audit: it \
             collects every target's exported symbols with nm and \
             fails on any symbol two targets both define. Nothing \
             links these objects yet; the registry wiring that puts \
             them into the compiler binaries comes once every \
             generated unit exists."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 10: per-target genrecog. The recognizer's symbol surface —
/// recog/split_insns/peephole2_insns roots, the numbered
/// subroutines, and the gen_split_/gen_peephole2_ externs whose
/// definitions insn-emit.cc carries — renames through macros
/// genrecog emits itself: subroutine and gen_ macros land in
/// insn-recog.h (included by every insn-recog file and nothing
/// else), root macros precede their definitions. The gen_ macros are
/// constructed identically to genemit's, so the two generators agree
/// by construction. The recog units join the same object-compile
/// pattern and the nm audit; its rules land inside the emit block so
/// the audit's prerequisite list sees the recog variables (make
/// expands prerequisites at read time).
fn recog_units_commit() -> CommitPlan {
    let rename_subroutines = Edit::Anchored {
        file: "gcc/genrecog.cc".into(),
        anchor: Anchor::once(
            "p07c10-genrecog-subroutines",
            concat!(
                "    end = end_header;\n",
                "\n",
                "  switch (os->type)\n",
            ),
        ),
        operation: Operation::Replace(
            format!(
                "    end = end_header;\n\n{}  switch (os->type)\n",
                include_str!(
                    "../../templates/gcc/snippets/p07-genrecog-rename.cc"
                )
            ),
        ),
    };

    let rename_patterns = Edit::Anchored {
        file: "gcc/genrecog.cc".into(),
        anchor: Anchor::once(
            "p07c10-genrecog-patterns",
            concat!(
                "  if (!in_header)\n",
                "    fprintf (f, \"\\nint\\npattern%d (\", ",
                "routine->pattern_id);\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  if (in_header && mt_prefix)\n",
                "    fprintf (f, \"\\n#define pattern%d %spattern%d\",\n",
                "\t     routine->pattern_id, mt_prefix, ",
                "routine->pattern_id);\n",
            )
            .to_string(),
        ),
    };

    let rename_gen_split = Edit::Anchored {
        file: "gcc/genrecog.cc".into(),
        anchor: Anchor::once(
            "p07c10-genrecog-gen-split",
            concat!(
                "\t  fprintf (header, \"extern rtx_insn *gen_split_%d \"\n",
                "\t\t   \"(rtx_insn *, rtx *);\\n\", info.index);\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "\t  if (mt_prefix)\n",
                "\t    fprintf (header, \"#define gen_split_%d ",
                "%sgen_split_%d\\n\",\n",
                "\t\t     info.index, mt_prefix, info.index);\n",
            )
            .to_string(),
        ),
    };

    let rename_gen_peephole2 = Edit::Anchored {
        file: "gcc/genrecog.cc".into(),
        anchor: Anchor::once(
            "p07c10-genrecog-gen-peephole2",
            concat!(
                "\t  fprintf (header, \"extern rtx_insn ",
                "*gen_peephole2_%d \"\n",
                "\t\t   \"(rtx_insn *, rtx *);\\n\", info.index);\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "\t  if (mt_prefix)\n",
                "\t    fprintf (header, \"#define gen_peephole2_%d ",
                "%sgen_peephole2_%d\\n\",\n",
                "\t\t     info.index, mt_prefix, info.index);\n",
            )
            .to_string(),
        ),
    };

    let add_recog_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c10-makefile-recog",
            concat!(
                "# The collision audit: with the rename macros in effect, ",
                "the targets'\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p07-makefile-recog.txt")
                .to_string(),
        ),
    };

    let extend_audit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c10-makefile-audit",
            "mt-check-symbols: $(mt_insn_emit_objects)\n",
        ),
        operation: Operation::Replace(
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            rename_subroutines,
            rename_patterns,
            rename_gen_split,
            rename_gen_peephole2,
            add_recog_rules,
            extend_audit,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genrecog.cc",
                Some("print_subroutine"),
                "Emit the rename macro when --mt-prefix is given.",
            ),
            LogEntry::new(
                "gcc/genrecog.cc",
                Some("print_pattern"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/genrecog.cc",
                Some("main"),
                "Likewise for the gen_split and gen_peephole2 \
                 declarations.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "Run genrecog per enabled target, compile the per-target \
                 insn-recog files and include them in the symbol audit.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/10-recog-units".into(),
        title: "Compile each target's insn-recog units in multi-target \
                builds"
            .into(),
        body: vec![
            "genrecog now runs once per enabled target with --mt-prefix, \
             and the per-target insn-recog files compile inside the \
             target's header context, joining insn-emit in the symbol \
             audit. The recognizer's whole symbol surface renames \
             through macros genrecog emits itself: the numbered \
             subroutines' and shared pattern routines' macros land in \
             insn-recog.h, which every \
             insn-recog file includes and nothing else does; the root \
             recog, split_insns and peephole2_insns macros precede \
             their definitions; and the gen_split_ and gen_peephole2_ \
             macros accompany the extern declarations of the routines \
             insn-emit.cc defines, constructed exactly as genemit \
             constructs them, so the defining and the calling \
             translation units agree by construction. Core callers \
             already reach the recognizer through the backend \
             descriptor's entry points. genrecog embeds its -H \
             argument as the include name in the files it emits, so \
             the per-target run executes inside mt-<tag>/ and writes \
             insn-recog.h in place, exactly as the single-target run \
             does in the build directory."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 11: the extract, output, peep and enums units per target.
/// Four more generated translation units, each defining a small fixed
/// symbol surface: insn_extract (genextract), insn_data (genoutput —
/// the descriptor's centerpiece table; recog.h's core routing macro
/// is IN_TARGET_CODE-excluded, so the rename and the routing never
/// meet), peephole and peep_operand (genpeep), and the md enum
/// string arrays (genenums, whose names only it knows). genenums is
/// mode-free like genconstants, so its shared binary serves every
/// target; the other three build per target. Single-file outputs, so
/// the reference gate is back to plain byte-identity modulo the
/// rename lines.
fn insn_units_commit() -> CommitPlan {
    let rename_extract = Edit::Anchored {
        file: "gcc/genextract.cc".into(),
        anchor: Anchor::once(
            "p07c11-genextract-rename",
            concat!(
                "  puts (\"\\\n",
                "void\\n\\\n",
                "insn_extract (rtx_insn *insn)\\n{\\n\\\n",
            ),
        ),
        operation: Operation::InsertBefore(
            "  mt_prefix_define (\"insn_extract\", \"\");\n\n".to_string(),
        ),
    };

    let rename_insn_data = Edit::Anchored {
        file: "gcc/genoutput.cc".into(),
        anchor: Anchor::once(
            "p07c11-genoutput-rename",
            concat!(
                "  printf (\"#if GCC_VERSION >= 2007\\n__extension__\\n",
                "#endif\\n\");\n",
                "  printf (\"\\nconst struct insn_data_d insn_data[] = ",
                "\\n{\\n\");\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  mt_prefix_define (\"insn_data\", \"\");\n",
                "  /* The declaration recog.h provides names the unrenamed ",
                "array; the\n",
                "     renamed const definition needs its own, or C++ gives ",
                "it internal\n",
                "     linkage.  */\n",
                "  if (mt_prefix)\n",
                "    printf (\"extern const struct insn_data_d ",
                "insn_data[];\\n\");\n",
            )
            .to_string(),
        ),
    };

    let rename_peephole = Edit::Anchored {
        file: "gcc/genpeep.cc".into(),
        anchor: Anchor::once(
            "p07c11-genpeep-rename",
            "  printf (\"extern rtx peep_operand[];\\n\\n\");\n",
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  mt_prefix_define (\"peephole\", \"\");\n",
                "  mt_prefix_define (\"peep_operand\", \"\");\n",
            )
            .to_string(),
        ),
    };

    let rename_enums = Edit::Anchored {
        file: "gcc/genenums.cc".into(),
        anchor: Anchor::once(
            "p07c11-genenums-rename",
            concat!(
                "  printf (\"\\nconst char *const %s_strings[] = {\", ",
                "def->name);\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  /* genenums links only the md reader, so it emits the\n",
                "     multi-target rename itself.  */\n",
                "  if (mt_prefix)\n",
                "    printf (\"\\n#define %s_strings %s%s_strings\",\n",
                "\t    def->name, mt_prefix, def->name);\n",
            )
            .to_string(),
        ),
    };

    let rename_get_insn_name = Edit::Anchored {
        file: "gcc/genoutput.cc".into(),
        anchor: Anchor::once(
            "p07c11-genoutput-insn-name",
            concat!(
                "  printf (\"const char *\\n\");\n",
                "  printf (\"get_insn_name (int code)\\n\");\n",
            ),
        ),
        operation: Operation::InsertBefore(
            "  mt_prefix_define (\"get_insn_name\", \"\");\n".to_string(),
        ),
    };

    let rename_verify_reg_names = Edit::Anchored {
        file: "gcc/genoutput.cc".into(),
        anchor: Anchor::once(
            "p07c11-genoutput-verify",
            "  printf (\"\\n\\n#if CHECKING_P\\n\");\n",
        ),
        operation: Operation::InsertAfter(
            "  mt_prefix_define (\"verify_reg_names_in_constraints\", \"\");\n"
                .to_string(),
        ),
    };

    let add_unit_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c11-makefile-units",
            concat!(
                "# The collision audit: with the rename macros in effect, ",
                "the targets'\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-insn-units.txt"
            )
            .to_string(),
        ),
    };

    let extend_audit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c11-makefile-audit",
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            rename_extract,
            rename_insn_data,
            rename_get_insn_name,
            rename_verify_reg_names,
            rename_peephole,
            rename_enums,
            add_unit_rules,
            extend_audit,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genextract.cc",
                Some("print_header"),
                "Emit the rename macro when --mt-prefix is given.",
            ),
            LogEntry::new(
                "gcc/genoutput.cc",
                Some("output_insn_data"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/genoutput.cc",
                Some("output_get_insn_name"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/genoutput.cc",
                Some("main"),
                "Likewise for verify_reg_names_in_constraints.",
            ),
            LogEntry::new("gcc/genpeep.cc", Some("main"), "Likewise."),
            LogEntry::new(
                "gcc/genenums.cc",
                Some("print_enum_type"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "Run genextract, genoutput, genpeep and genenums per \
                 enabled target, compile the units and include them in \
                 the symbol audit.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/11-insn-units".into(),
        title: "Compile each target's extract, output, peep and enums \
                units"
            .into(),
        body: vec![
            "Four more generated translation units join the per-target \
             build, each with a small fixed symbol surface renamed by \
             its own generator: insn_extract from genextract; insn_data, \
             get_insn_name and verify_reg_names_in_constraints from \
             genoutput — the insn_data table being the backend \
             descriptor's centerpiece, which core code already \
             addresses through the routing macro in recog.h, excluded \
             under IN_TARGET_CODE, so the rename and the routing never \
             meet in one translation unit — peephole and its peep_operand \
             array from genpeep, and the md enum string arrays from \
             genenums, whose names only that generator knows. genenums \
             reads just the md enum definitions and never a mode name, \
             so the shared binary serves every target, like \
             genconstants; the other three generators build in the \
             target's context. All four outputs are single files, so \
             the cross-build fidelity gate is plain byte-identity \
             modulo the rename lines, and the objects join the symbol \
             audit."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 12: the attribute and DFA units — the insn_attr_ops
/// surface. genattr gains --mt-prefix and emits the rename macros
/// into insn-attr.h next to the extern declarations: get_attr_ from
/// the same attribute walk that emits the prototypes, the four
/// length entry points, the delay-slot set, and the scheduler
/// surface in one block ahead of the DFA interface (init_sched_attrs
/// renames only in the tune-attribute branch; otherwise it is a
/// function-like stub macro, not a symbol). insn-attrtab.cc,
/// insn-dfatab.cc, insn-latencytab.cc and insn-automata.cc all
/// include insn-attr.h, so definitions, declarations and port call
/// sites rename together. genattrtab and genautomata build per
/// target; their runs take --mt-prefix so generator-side emissions
/// can join later without rule churn.
fn attr_units_commit() -> CommitPlan {
    let rename_get_attr = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattr-get-attr",
            "  printf (\"#define HAVE_ATTR_%s 1\\n\", XSTR (attr, 0));\n",
        ),
        operation: Operation::InsertAfter(
            "\n  mt_prefix_define (\"get_attr_\", XSTR (attr, 0));\n"
                .to_string(),
        ),
    };

    let rename_lengths = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattr-lengths",
            concat!(
                "      puts (\"\\\n",
                "extern void shorten_branches (rtx_insn *);\\n\\\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "      mt_prefix_define (\"insn_default_length\", \"\");\n",
                "      mt_prefix_define (\"insn_min_length\", \"\");\n",
                "      mt_prefix_define (\"insn_variable_length_p\", \"\");\n",
                "      mt_prefix_define (\"insn_current_length\", \"\");\n",
            )
            .to_string(),
        ),
    };

    let rename_delay_slots = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattr-delay",
            "  printf (\"extern int num_delay_slots (rtx_insn *);\\n\");\n",
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  mt_prefix_define (\"num_delay_slots\", \"\");\n",
                "  mt_prefix_define (\"eligible_for_delay\", \"\");\n",
                "  mt_prefix_define (\"const_num_delay_slots\", \"\");\n",
                "  mt_prefix_define (\"eligible_for_annul_true\", \"\");\n",
                "  mt_prefix_define (\"eligible_for_annul_false\", \"\");\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let rename_dfa = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattr-dfa",
            "      /* Interface itself: */\n",
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p07-genattr-dfa-renames.cc"
            )
            .to_string(),
        ),
    };

    let rename_sched_attrs = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattr-sched-attrs",
            concat!(
                "\t  printf (\"/* Initialize fn pointers for ",
                "internal_dfa_insn_code\\n\");\n",
            ),
        ),
        operation: Operation::InsertBefore(
            "\t  mt_prefix_define (\"init_sched_attrs\", \"\");\n"
                .to_string(),
        ),
    };

    let rename_dfa_tunes = Edit::Anchored {
        file: "gcc/genattrtab.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattrtab-dfa-tunes",
            concat!(
                "\t  fprintf (dfa_file,\n",
                "\t\t   \"extern int internal_dfa_insn_code_%s ",
                "(rtx_insn *);\\n\",\n",
                "\t\t   XSTR (val->value, 0));\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "\t  if (mt_prefix)\n",
                "\t    fprintf (dfa_file,\n",
                "\t\t     \"#define internal_dfa_insn_code_%s \"\n",
                "\t\t     \"%sinternal_dfa_insn_code_%s\\n\",\n",
                "\t\t     XSTR (val->value, 0), mt_prefix,\n",
                "\t\t     XSTR (val->value, 0));\n",
            )
            .to_string(),
        ),
    };

    let rename_latency_tunes = Edit::Anchored {
        file: "gcc/genattrtab.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattrtab-latency-tunes",
            concat!(
                "\t  fprintf (latency_file,\n",
                "\t\t   \"extern int insn_default_latency_%s ",
                "(rtx_insn *);\\n\",\n",
                "\t\t   XSTR (val->value, 0));\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "\t  if (mt_prefix)\n",
                "\t    fprintf (latency_file,\n",
                "\t\t     \"#define insn_default_latency_%s \"\n",
                "\t\t     \"%sinsn_default_latency_%s\\n\",\n",
                "\t\t     XSTR (val->value, 0), mt_prefix,\n",
                "\t\t     XSTR (val->value, 0));\n",
            )
            .to_string(),
        ),
    };

    let rename_attr_tunes = Edit::Anchored {
        file: "gcc/genattrtab.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattrtab-attr-tunes",
            concat!(
                "\t  fprintf (attr_file,\n",
                "\t\t   \"extern int internal_dfa_insn_code_%s ",
                "(rtx_insn *);\\n\"\n",
                "\t\t   \"extern int insn_default_latency_%s ",
                "(rtx_insn *);\\n\",\n",
                "\t\t   XSTR (val->value, 0), XSTR (val->value, 0));\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "\t  if (mt_prefix)\n",
                "\t    fprintf (attr_file,\n",
                "\t\t     \"#define internal_dfa_insn_code_%s \"\n",
                "\t\t     \"%sinternal_dfa_insn_code_%s\\n\"\n",
                "\t\t     \"#define insn_default_latency_%s \"\n",
                "\t\t     \"%sinsn_default_latency_%s\\n\",\n",
                "\t\t     XSTR (val->value, 0), mt_prefix,\n",
                "\t\t     XSTR (val->value, 0),\n",
                "\t\t     XSTR (val->value, 0), mt_prefix,\n",
                "\t\t     XSTR (val->value, 0));\n",
            )
            .to_string(),
        ),
    };

    let rename_length_unit_log = Edit::Anchored {
        file: "gcc/genattrtab.cc".into(),
        anchor: Anchor::once(
            "p07c12-genattrtab-length-unit-log",
            concat!(
                "  fprintf (outf, \"EXPORTED_CONST int length_unit_log ",
                "= %u;\\n\", length_unit_log);\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  if (mt_prefix)\n",
                "    fprintf (outf, \"#define length_unit_log ",
                "%slength_unit_log\\n\",\n",
                "\t     mt_prefix);\n",
            )
            .to_string(),
        ),
    };

    let pass_flag_to_genattr = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c12-makefile-genattr-run",
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genattr$(build_exeext) ",
                "$(srcdir)/common.md \\\n",
                "\t  $(srcdir)/config/$$mt_md_file ",
                "mt-$*/insn-conditions.md \\\n",
                "\t  > tmp-mt-$*-attr.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genattr$(build_exeext) ",
                "--mt-prefix=mt_$*_ \\\n",
                "\t  $(srcdir)/common.md $(srcdir)/config/$$mt_md_file \\\n",
                "\t  mt-$*/insn-conditions.md > tmp-mt-$*-attr.h\n",
            )
            .to_string(),
        ),
    };

    let add_attr_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c12-makefile-attr-units",
            concat!(
                "# The collision audit: with the rename macros in effect, ",
                "the targets'\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-attr-units.txt"
            )
            .to_string(),
        ),
    };

    let extend_audit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c12-makefile-audit",
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects) $(mt_attr_unit_objects)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            rename_get_attr,
            rename_lengths,
            rename_delay_slots,
            rename_dfa,
            rename_sched_attrs,
            rename_dfa_tunes,
            rename_latency_tunes,
            rename_attr_tunes,
            rename_length_unit_log,
            pass_flag_to_genattr,
            add_attr_rules,
            extend_audit,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genattr.cc",
                Some("gen_attr"),
                "Emit the rename macros when --mt-prefix is given.",
            ),
            LogEntry::new("gcc/genattr.cc", Some("main"), "Likewise."),
            LogEntry::new(
                "gcc/genattrtab.cc",
                Some("make_automaton_attrs"),
                "Likewise for the per-tune scheduler functions.",
            ),
            LogEntry::new(
                "gcc/genattrtab.cc",
                Some("write_length_unit_log"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "Pass --mt-prefix to the per-target genattr run; run \
                 genattrtab and genautomata per enabled target, compile \
                 the attribute and DFA units and include them in the \
                 symbol audit.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/12-attr-units".into(),
        title: "Compile each target's attribute and DFA units in \
                multi-target builds"
            .into(),
        body: vec![
            "The generated attribute and scheduler units — \
             insn-attrtab.cc, insn-dfatab.cc, insn-latencytab.cc and \
             insn-automata.cc — complete the per-target compilation of \
             the insn_attr_ops surface. genattr now emits the rename \
             macros into insn-attr.h, next to the extern declarations: \
             the get_attr_ functions from the same attribute walk that \
             emits their prototypes, the four length entry points, the \
             delay-slot set, and the scheduler surface in one block \
             ahead of the DFA interface. init_sched_attrs is renamed \
             only in the tune-attribute branch; without a tune \
             attribute it is a function-like stub macro, not a symbol. \
             All four generated units include insn-attr.h, so the \
             definitions, the declarations and every port call site \
             rename together, and targets whose insn-attr.h defines \
             the attribute stub macros emit no symbol and rename \
             nothing. genattrtab and genautomata are rtl-reading \
             generators and build in the target's context; their runs \
             already pass --mt-prefix, so any generator-side symbol \
             they emit later can join the scheme without rule churn; \
             genattrtab already uses it for the per-tune scheduler \
             functions, whose definitions and cross-references span its \
             three output files, and for length_unit_log, whose only \
             declaration lives in final.cc. \
             The objects join the symbol audit."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 13: the predicate, optab-init and mode-table units — the
/// last per-target generated compiles. genpreds emits the renames
/// into tm-preds.h: per-predicate ones only for md-defined
/// predicates (p->exp; the default predicates live in recog.cc and
/// keep their names), this_target_constraints inside the
/// SWITCHABLE_TARGET branch (the other branch makes it an
/// object-like macro), plus the fixed constraint machinery.
/// genopinit emits its fixed set into insn-opinit.h.
/// insn-modes-data.cc is already tag-namespaced by genmodes-merge
/// (mt_mode_tables_<tag>) and just compiles.
fn preds_units_commit() -> CommitPlan {
    let rename_predicates = Edit::Anchored {
        file: "gcc/genpreds.cc".into(),
        anchor: Anchor::once(
            "p07c13-genpreds-predicates",
            concat!(
                "  FOR_ALL_PREDICATES (p)\n",
                "    printf (\"extern bool %s (rtx, machine_mode);\\n\", ",
                "p->name);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  FOR_ALL_PREDICATES (p)\n",
                "    {\n",
                "      /* Only the md-defined predicates have a ",
                "definition in\n",
                "\t insn-preds.cc; the default ones live in recog.cc ",
                "and keep\n",
                "\t their names.  */\n",
                "      if (p->exp)\n",
                "\tmt_prefix_define (p->name, \"\");\n",
                "      printf (\"extern bool %s (rtx, machine_mode);\\n\", ",
                "p->name);\n",
                "    }\n",
            )
            .to_string(),
        ),
    };

    let rename_constraints = Edit::Anchored {
        file: "gcc/genpreds.cc".into(),
        anchor: Anchor::once(
            "p07c13-genpreds-constraints",
            concat!(
                "  printf (\"};\\n\"\n",
                "\t  \"\\n\"\n",
                "\t  \"extern struct target_constraints ",
                "default_target_constraints;\\n\"\n",
                "\t  \"#if SWITCHABLE_TARGET\\n\"\n",
                "\t  \"extern struct target_constraints ",
                "*this_target_constraints;\\n\"\n",
                "\t  \"#else\\n\"\n",
                "\t  \"#define this_target_constraints ",
                "(&default_target_constraints)\\n\"\n",
                "\t  \"#endif\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"};\\n\"\n",
                "\t  \"\\n\");\n",
                "  mt_prefix_define (\"default_target_constraints\", ",
                "\"\");\n",
                "  printf (\"extern struct target_constraints ",
                "default_target_constraints;\\n\"\n",
                "\t  \"#if SWITCHABLE_TARGET\\n\");\n",
                "  /* Under !SWITCHABLE_TARGET this name is an object-like ",
                "macro, so\n",
                "     the rename belongs inside the first branch.  */\n",
                "  mt_prefix_define (\"this_target_constraints\", \"\");\n",
                "  printf (\"extern struct target_constraints ",
                "*this_target_constraints;\\n\"\n",
                "\t  \"#else\\n\"\n",
                "\t  \"#define this_target_constraints ",
                "(&default_target_constraints)\\n\"\n",
                "\t  \"#endif\\n\");\n",
                "\n",
                "  /* The constraint machinery insn-preds.cc defines.  */\n",
                "  mt_prefix_define (\"lookup_constraint_1\", \"\");\n",
                "  mt_prefix_define (\"lookup_constraint_array\", \"\");\n",
                "  mt_prefix_define (\"reg_class_for_constraint_1\", ",
                "\"\");\n",
                "  mt_prefix_define (\"constraint_satisfied_p_array\", ",
                "\"\");\n",
                "  mt_prefix_define (\"insn_const_int_ok_for_constraint\", ",
                "\"\");\n",
                "  mt_prefix_define (\"init_reg_class_start_regs\", ",
                "\"\");\n",
            )
            .to_string(),
        ),
    };

    let rename_filter = Edit::Anchored {
        file: "gcc/genpreds.cc".into(),
        anchor: Anchor::once(
            "p07c13-genpreds-filter",
            concat!(
                "  printf (\"\\n\"\n",
                "\t  \"extern bool\\n\"\n",
                "\t  \"eval_dependent_filter (int id, unsigned int ",
                "regno,\\n\"\n",
            ),
        ),
        operation: Operation::InsertBefore(
            "  mt_prefix_define (\"eval_dependent_filter\", \"\");\n"
                .to_string(),
        ),
    };

    let rename_opinit = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p07c13-genopinit-renames",
            "  fprintf (h_file, \"#define GCC_INSN_OPINIT_H 1\\n\");\n",
        ),
        operation: Operation::InsertAfter(
            concat!(
                "  if (mt_prefix)\n",
                "    fprintf (h_file,\n",
                "\t     \"#define init_all_optabs %sinit_all_optabs\\n\"\n",
                "\t     \"#define raw_optab_handler ",
                "%sraw_optab_handler\\n\"\n",
                "\t     \"#define swap_optab_enable ",
                "%sswap_optab_enable\\n\"\n",
                "\t     \"#define partial_vectors_supported_p \"\n",
                "\t     \"%spartial_vectors_supported_p\\n\"\n",
                "\t     \"#define code_to_optab_ %scode_to_optab_\\n\"\n",
                "\t     \"#define optab_to_code_ %soptab_to_code_\\n\"\n",
                "\t     \"#define convlib_def %sconvlib_def\\n\"\n",
                "\t     \"#define normlib_def %snormlib_def\\n\",\n",
                "\t     mt_prefix, mt_prefix, mt_prefix, mt_prefix,\n",
                "\t     mt_prefix, mt_prefix, mt_prefix, mt_prefix);\n",
            )
            .to_string(),
        ),
    };

    let rename_overload_code_for = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p07c13-genopinit-overload-code",
            concat!(
                "  fprintf (file, \"\\nextern insn_code ",
                "maybe_code_for_%s (\", oname->name);\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  if (mt_prefix)\n",
                "    fprintf (file,\n",
                "\t     \"#define maybe_code_for_%s ",
                "%smaybe_code_for_%s\\n\"\n",
                "\t     \"#define code_for_%s %scode_for_%s\\n\",\n",
                "\t     oname->name, mt_prefix, oname->name,\n",
                "\t     oname->name, mt_prefix, oname->name);\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let rename_overload_gen = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p07c13-genopinit-overload-gen",
            concat!(
                "  unsigned HOST_WIDE_INT seen = 0;\n",
                "  for (overloaded_instance *instance = ",
                "oname->first_instance->next;\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "  if (mt_prefix)\n",
                "    fprintf (file,\n",
                "\t     \"#define maybe_gen_%s %smaybe_gen_%s\\n\"\n",
                "\t     \"#define gen_%s %sgen_%s\\n\",\n",
                "\t     oname->name, mt_prefix, oname->name,\n",
                "\t     oname->name, mt_prefix, oname->name);\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let pass_flag_to_genpreds = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c13-makefile-preds-h-run",
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genpreds$(build_exeext) -h \\\n",
                "\t  $(srcdir)/common.md $(srcdir)/config/$$mt_md_file \\\n",
                "\t  > tmp-mt-$*-preds.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genpreds$(build_exeext) -h \\\n",
                "\t  --mt-prefix=mt_$*_ $(srcdir)/common.md \\\n",
                "\t  $(srcdir)/config/$$mt_md_file > tmp-mt-$*-preds.h\n",
            )
            .to_string(),
        ),
    };

    let pass_flag_to_genopinit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c13-makefile-opinit-run",
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genopinit$(build_exeext) \\\n",
                "\t  $(srcdir)/common.md $(srcdir)/config/$$mt_md_file \\\n",
                "\t  mt-$*/insn-conditions.md -htmp-mt-$*-opinit.h \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genopinit$(build_exeext) \\\n",
                "\t  --mt-prefix=mt_$*_ $(srcdir)/common.md \\\n",
                "\t  $(srcdir)/config/$$mt_md_file \\\n",
                "\t  mt-$*/insn-conditions.md -htmp-mt-$*-opinit.h \\\n",
            )
            .to_string(),
        ),
    };

    let add_preds_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c13-makefile-preds-units",
            concat!(
                "# The collision audit: with the rename macros in effect, ",
                "the targets'\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-preds-units.txt"
            )
            .to_string(),
        ),
    };

    let extend_audit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c13-makefile-audit",
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects) $(mt_attr_unit_objects)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects) $(mt_attr_unit_objects) \\\n",
                "  $(mt_final_unit_objects)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            rename_predicates,
            rename_constraints,
            rename_filter,
            rename_opinit,
            rename_overload_code_for,
            rename_overload_gen,
            pass_flag_to_genpreds,
            pass_flag_to_genopinit,
            add_preds_rules,
            extend_audit,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genpreds.cc",
                Some("write_tm_preds_h"),
                "Emit the rename macros when --mt-prefix is given.",
            ),
            LogEntry::new(
                "gcc/genopinit.cc",
                Some("main"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/genopinit.cc",
                Some("handle_overloaded_code_for"),
                "Likewise for the parameterized-pattern helpers.",
            ),
            LogEntry::new(
                "gcc/genopinit.cc",
                Some("handle_overloaded_gen"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "Pass --mt-prefix to the per-target genpreds -h and \
                 genopinit runs; generate and compile the per-target \
                 insn-preds.cc and compile insn-opinit.cc and \
                 insn-modes-data.cc, all in the symbol audit.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/13-preds-units".into(),
        title: "Compile each target's predicate, optab and mode-table \
                units"
            .into(),
        body: vec![
            "The last generated translation units join the per-target \
             build. genpreds emits the renames into tm-preds.h, which \
             reaches the definitions in insn-preds.cc and every port \
             call site through tm_p.h: one macro per md-defined \
             predicate, from the same walk that emits the prototypes — \
             the default predicates live in recog.cc and keep their \
             names — and the fixed constraint machinery. The \
             this_target_constraints rename sits inside the \
             SWITCHABLE_TARGET branch, because the other branch makes \
             that name an object-like macro rather than a symbol. \
             genopinit emits its fixed set — init_all_optabs, \
             raw_optab_handler, swap_optab_enable and the optab \
             mapping tables — into insn-opinit.h, along with the \
             parameterized-pattern helpers it declares there: the \
             maybe_code_for_/maybe_gen_ dispatchers insn-emit.cc \
             defines, and their inline code_for_/gen_ wrappers, whose \
             vague-linkage instances would otherwise merge across \
             targets with target-specific bodies. So insn-opinit.cc \
             and the future per-target descriptor initialization \
             rename consistently. insn-modes-data.cc, whose \
             mt_mode_tables_<tag> symbol genmodes-merge already \
             namespaces by construction, is union-indexed core-side \
             data — its arrays are sized by the union's mode count — \
             so it becomes the union headers' first consumer, compiled \
             against them through the new mt-union/ staging directory, \
             the seed of the core header swap. With this, \
             every generated translation unit of every enabled target \
             compiles inside one build tree, and the symbol audit \
             covers the complete generated surface; the registry \
             wiring that links the blobs into the compiler binaries \
             comes next."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 14: the per-target backend descriptors. The descriptor
/// definition moves out of target-registry.cc into
/// target-backend-def.cc: fixed text of native entry-point names,
/// which a single-target build compiles once as
/// default_target_backend, and a multi-target build compiles once
/// per enabled target inside the target's header context — the
/// generated headers rename everything they declare, and
/// MT_BACKEND_PREFIX (the same string the generators were given)
/// renames the fixed surface whose macros are local to the generated
/// translation units (insn_data, recog, insn_extract, split_insns,
/// peephole2_insns). No generator program needed: the rename scheme
/// makes one source file serve every target. The mode_tables field
/// is wired per target here (mt_mode_tables_<tag>); targetm and the
/// cl_target_option entry points bind properly when the port and
/// options translation units land.
fn backend_descriptor_commit() -> CommitPlan {
    let new_descriptor_file = Edit::NewFile {
        path: "gcc/target-backend-def.cc".into(),
        contents: include_str!("../../templates/gcc/target-backend-def.cc")
            .to_string(),
    };

    let trim_includes = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p07c14-registry-includes",
            concat!(
                "#include \"backend.h\"\n",
                "#include \"rtl.h\"\n",
                "#include \"insn-config.h\"\n",
                "#include \"recog.h\"\n",
                "#include \"insn-attr.h\"\n",
                "#include \"memmodel.h\"\n",
                "#include \"optabs.h\"\n",
                "#include \"target.h\"\n",
                "#include \"target-registry.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            "#include \"target-registry.h\"\n".to_string(),
        ),
    };

    let move_descriptor = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p07c14-registry-descriptor",
            include_str!(
                "../../templates/gcc/snippets/p07-registry-descriptor-anchor.cc"
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* The descriptor of the configured target lives in\n",
                "   target-backend-def.cc; a multi-target build compiles ",
                "that file\n",
                "   once per enabled target.  */\n",
            )
            .to_string(),
        ),
    };

    let add_to_host_objects = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c14-makefile-host-objs",
            "  $(OBJS-libcommon-target) main.o target-registry.o \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  $(OBJS-libcommon-target) main.o target-registry.o \\\n",
                "  target-backend-def.o \\\n",
            )
            .to_string(),
        ),
    };

    let add_to_backend = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c14-makefile-backend",
            concat!(
                "BACKEND = $(EXTRA_BACKEND_OBJS) target-registry.o ",
                "libbackend.a main.o \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "BACKEND = $(EXTRA_BACKEND_OBJS) target-registry.o \\\n",
                "\ttarget-backend-def.o libbackend.a main.o \\\n",
            )
            .to_string(),
        ),
    };

    let move_triple_define = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c14-makefile-triple",
            concat!(
                "CFLAGS-target-registry.o += ",
                "-DTARGET_BACKEND_PRIMARY_TRIPLE=\"\\\"$(target)\\\"\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "CFLAGS-target-backend-def.o += ",
                "-DTARGET_BACKEND_PRIMARY_TRIPLE=\"\\\"$(target)\\\"\"\n",
            )
            .to_string(),
        ),
    };

    let add_descriptor_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c14-makefile-descriptors",
            concat!(
                "# The collision audit: with the rename macros in effect, ",
                "the targets'\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-backend-def.txt"
            )
            .to_string(),
        ),
    };

    let extend_audit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c14-makefile-audit",
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects) $(mt_attr_unit_objects) \\\n",
                "  $(mt_final_unit_objects)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "mt-check-symbols: $(mt_insn_emit_objects) ",
                "$(mt_insn_recog_objects) \\\n",
                "  $(mt_insn_unit_objects) $(mt_attr_unit_objects) \\\n",
                "  $(mt_final_unit_objects) $(mt_backend_descriptor_objects)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            new_descriptor_file,
            trim_includes,
            move_descriptor,
            add_to_host_objects,
            add_to_backend,
            move_triple_define,
            add_descriptor_rules,
            extend_audit,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "New file; the descriptor definition moves here from \
                 target-registry.cc.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Move to target-backend-def.cc.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("ALL_HOST_BACKEND_OBJS"),
                "Add target-backend-def.o.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("BACKEND"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("CFLAGS-target-backend-def.o"),
                "Move the primary triple define here from \
                 target-registry.o.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "Compile each enabled target's descriptor and include it \
                 in the audit.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/14-backend-descriptors".into(),
        title: "Compile one backend descriptor per target in multi-target \
                builds"
            .into(),
        body: vec![
            "The backend descriptor definition moves out of \
             target-registry.cc into its own translation unit, \
             target-backend-def.cc, because it is exactly the file a \
             multi-target build must compile once per enabled target: \
             fixed text naming the native entry points, compiled \
             inside the target's header context, where the generated \
             headers rename everything they declare into the target's \
             namespace. The fixed surface whose rename macros are \
             local to the generated translation units — insn_data, \
             recog, insn_extract, split_insns, peephole2_insns — \
             renames through MT_BACKEND_PREFIX, the same prefix string \
             the generators were given, so the descriptor and the \
             definitions agree by construction and the symbol audit \
             would catch any divergence. No generator program is \
             needed; the rename scheme makes one source file serve \
             every target, exporting exactly one symbol, \
             mt_backend_<tag>. The per-target mode tables land in the \
             descriptor here (mt_mode_tables_<tag>, from \
             insn-modes-data.cc); the target vector and the \
             cl_target_option entry points still name the primary's \
             symbols and bind properly when the port and options \
             translation units join the per-target build. \
             Single-target builds compile the file once, unchanged in \
             content, as default_target_backend."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // Function-like macro definitions cannot have a space before
        // the parameter list; the checker flags them anyway.
        style_allowances: vec![
            "there should be exactly one space between function name and \
             parenthesis",
        ],
    }
}

/// Commit 15: the registry table and the first multi-target link.
/// The Makefile generates mt-backend-list.h from the enabled tags;
/// target-registry.cc enumerates the mt_backend_<tag> descriptors
/// through it; and every enabled target's blob joins BACKEND, so the
/// compiler binaries link all of them. The blob list is spelled out
/// ahead of the language make fragments, whose link rules expand
/// BACKEND at read time. Nothing activates yet: this_target_backend
/// still points at the primary's default descriptor, and behavior is
/// byte-identical. Only configurations whose enabled targets all
/// have their port objects can link — self-mode today; full
/// multi-target links arrive with the per-target port units.
fn registry_table_commit() -> CommitPlan {
    let extend_registry = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p07c15-registry-table",
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "/* The backend the compiler is currently addressing.  */\n",
                "const struct target_backend *this_target_backend\n",
                "  = &default_target_backend;\n",
                "#endif\n",
                "\n",
                "const struct target_backend *const ",
                "target_backend_registry[] =\n",
                "{\n",
                "  &default_target_backend\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/p07-registry-mt-table.cc"
            )
            .to_string(),
        ),
    };

    let link_blobs = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c15-makefile-link",
            concat!(
                "BACKEND = $(EXTRA_BACKEND_OBJS) target-registry.o \\\n",
                "\ttarget-backend-def.o libbackend.a main.o \\\n",
                "\tlibcommon-target.a \\\n",
                "\tlibcommon.a $(CPPLIB) $(LIBDECNUMBER)\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-backend-link.txt"
            )
            .to_string(),
        ),
    };

    let add_list_rule = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c15-makefile-list",
            concat!(
                "# The collision audit: with the rename macros in effect, ",
                "the targets'\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-backend-list.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![extend_registry, link_blobs, add_list_rule],
        log: vec![
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("target_backend_registry"),
                "Enumerate the enabled targets' descriptors through \
                 mt-backend-list.h.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_backend_objects"),
                "New; link every enabled target's blob into BACKEND and \
                 generate mt-backend-list.h.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/15-registry-table".into(),
        title: "Register and link each enabled target's backend".into(),
        body: vec![
            "The registry table now enumerates the enabled targets' \
             descriptors: the build writes mt-backend-list.h from the \
             configured tags, and target-registry.cc expands it twice, \
             for the extern declarations and for the table entries. \
             Every enabled target's generated blob and descriptor join \
             BACKEND, so the compiler binaries link all of them; the \
             object list is spelled out ahead of the language make \
             fragments, whose link rules expand BACKEND as they are \
             read. Nothing activates yet: this_target_backend still \
             points at the primary's default descriptor, a lookup by \
             triple finds the primary's default entry first, and \
             compiler behavior is byte-identical to a single-target \
             build. A configuration can link only when every enabled \
             target's port objects are present, which today means the \
             degenerate self-mode configuration — the multi-target \
             machinery exercised end to end with the primary target \
             alone — while full multi-target links arrive with the \
             per-target port units."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // Function-like macro definitions cannot have a space before
        // the parameter list; the checker flags them anyway.
        style_allowances: vec![
            "there should be exactly one space between function name and \
             parenthesis",
        ],
    }
}

/// Commit 16: mt-maxima.h — the superset maxima that will size the
/// structures every backend shares (recog_data, target_recog,
/// HARD_REG_SET) once the core header swap consumes them. Several of
/// the source macros are expressions over target enumerations
/// (x86's FIRST_PSEUDO_REGISTER is an enumerator, aarch64's an
/// arithmetic expression), so a textual scrape cannot read them; the
/// new genmt-maxima program compiles once per enabled target inside
/// the target's header context and prints the values, and an awk
/// merge takes the maxima. Generation-only: nothing consumes
/// mt-maxima.h yet.
fn maxima_commit() -> CommitPlan {
    let new_probe = Edit::NewFile {
        path: "gcc/genmt-maxima.cc".into(),
        contents: include_str!("../../templates/gcc/genmt-maxima.cc")
            .to_string(),
    };

    let add_maxima_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c16-makefile-maxima",
            concat!(
                ".PHONY: mt-check-symbols\n",
                "mt-check-symbols:\n",
                "\t@echo \"mt-check-symbols: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-maxima.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![new_probe, add_maxima_rules],
        log: vec![
            LogEntry::new("gcc/genmt-maxima.cc", None, "New file."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-maxima"),
                "New target; compile genmt-maxima per enabled target and \
                 merge the outputs into mt-maxima.h.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/16-maxima".into(),
        title: "Compute the multi-target superset maxima".into(),
        body: vec![
            "mt-maxima.h carries the maxima of the compile-time values \
             that size structures shared by every backend: \
             NUM_INSN_CODES and the insn-config bounds for recog_data \
             and target_recog, and FIRST_PSEUDO_REGISTER for \
             MAX_HARD_REGISTERS. Several of the source macros are \
             expressions over target enumerations — x86's \
             FIRST_PSEUDO_REGISTER is an enumerator, aarch64's an \
             arithmetic expression — so no textual scrape can read \
             them; the new genmt-maxima program compiles once per \
             enabled target inside the target's header context, \
             exactly as the target's own code reads them, and prints \
             the values. The merge takes the maximum of each and \
             writes mt-maxima.h, with each target's own values \
             recorded in comments for the reader. Targets without \
             peephole2 patterns or duplicate operands report the \
             neutral values genconfig would otherwise leave undefined. \
             Nothing consumes the header yet: the core header swap \
             that sizes recog_data and HARD_REG_SET from it is a \
             separate step, and in the degenerate self-mode \
             configuration every maximum equals the primary target's \
             own value by construction."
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

/// Commit 17: the option-state padding. Common code allocates the
/// gcc_options, cl_optimization and cl_target_option objects that each
/// target's units read through their own options.h layout, so every
/// enabled target pads the three structures out to the largest layout.
/// The genmt-optsize probe measures the unpadded structures per target
/// (MT_OPT_SIZE_PROBE keeps the pads out of the measurement, making
/// the values a fixed point); opth-gen.awk emits the pad members and
/// size asserts only when the option list carries the target block
/// marker, keeping single-target output byte-identical.
fn options_pad_commit() -> CommitPlan {
    let new_probe = Edit::NewFile {
        path: "gcc/genmt-optsize.cc".into(),
        contents: include_str!("../../templates/gcc/genmt-optsize.cc")
            .to_string(),
    };

    let opth_include = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p07c17-opth-header-includes",
            concat!(
                "if (n_extra_h_includes > 0) {\n",
                "\tfor (i = 0; i < n_extra_h_includes; i++) {\n",
                "\t\tprint \"#include \" quote extra_h_includes[i] \
                 quote\n",
                "\t}\n",
                "\tprint \"\"\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-opth-pad-include.awk"
            )
            .to_string(),
        ),
    };

    let opth_gcc_options = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p07c17-opth-gcc-options-close",
            concat!(
                "print \"#ifndef GENERATOR_FILE\"\n",
                "print \"};\"\n",
                "print \"extern struct gcc_options global_options;\"\n",
                "print \"extern const struct gcc_options \
                 global_options_init;\"\n",
                "print \"extern struct gcc_options \
                 global_options_set;\"\n",
                "print \"#define target_flags_explicit \
                 global_options_set.x_target_flags\"\n",
                "print \"#endif\"\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/p07-opth-gcc-options-pad.awk"
            )
            .to_string(),
        ),
    };

    let opth_cl_optimization = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p07c17-opth-cl-optimization-close",
            concat!(
                "print \"  /* \" n_opt_explicit \" members */\";\n",
                "print \"  unsigned HOST_WIDE_INT explicit_mask[\" \
                 int ((n_opt_explicit + 63) / 64) \"];\";\n",
                "\n",
                "print \"};\";\n",
                "print \"\";\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/\
                 p07-opth-cl-optimization-pad.awk"
            )
            .to_string(),
        ),
    };

    let opth_cl_target_option = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p07c17-opth-cl-target-option-close",
            concat!(
                "for (i = 0; i < n_target_explicit_mask; i++) {\n",
                "\tprint \"  \" var_target_explicit_mask[i] \";\";\n",
                "}\n",
                "\n",
                "print \"};\";\n",
                "print \"\";\n",
                "print \"\";\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/\
                 p07-opth-cl-target-option-pad.awk"
            )
            .to_string(),
        ),
    };

    let optc_pad_init = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p07c17-optc-init-close",
            concat!(
                "\tfor (i = opt_low; i < opt_high; i++) {\n",
                "\t\tif (flag_set_p(\"SetByCombined\", flags[i]))\n",
                "\t\t\tprint \"  false, /* frontend_set_\" \
                 var_name(flags[i]) \" */\"\n",
                "\t}\n",
                "}\n",
                "print \"};\"\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/p07-optc-pad-init.awk"
            )
            .to_string(),
        ),
    };

    let context_prerequisites = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c17-context-prerequisites",
            concat!(
                "mt_context_prerequisites = mt-%/tm.h mt-%/options.h \\\n",
                "  mt-%/insn-constants.h mt-%/insn-modes.h \
                 mt-%/insn-modes-inline.h \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "mt_context_prerequisites = mt-%/tm.h mt-%/options.h \\\n",
                "  mt-%/mt-options-pad.h \\\n",
                "  mt-%/insn-constants.h mt-%/insn-modes.h \
                 mt-%/insn-modes-inline.h \\\n",
            )
            .to_string(),
        ),
    };

    let target_code_prerequisites = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c17-target-code-prerequisites",
            "  mt-%/tm-constrs.h\n",
        ),
        operation: Operation::Replace(
            "  mt-%/tm-constrs.h mt-%/mt-options-pad.h\n".to_string(),
        ),
    };

    let add_optsize_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c17-makefile-optsize",
            concat!(
                ".PHONY: mt-check-maxima\n",
                "mt-check-maxima:\n",
                "\t@echo \"mt-check-maxima: not a multi-target build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-optsize.txt"
            )
            .to_string(),
        ),
    };

    let add_options_h_extra = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c17-options-h-extra",
            concat!(
                "# Extra include files that are defined by \
                 HeaderInclude directives in\n",
                "# the .opt files\n",
                "OPTIONS_H_EXTRA =\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# Extra include files that are defined by \
                 HeaderInclude directives in\n",
                "# the .opt files\n",
                "OPTIONS_H_EXTRA =\n",
                "ifneq ($(multi_target_tags),)\n",
                "# A multi-target options.h reads the option-state \
                 padding header;\n",
                "# every options.h consumer must wait for it.\n",
                "OPTIONS_H_EXTRA += mt-options-pad.h\n",
                "endif\n",
            )
            .to_string(),
        ),
    };

    let add_generated_files = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c17-generated-files",
            concat!(
                "       jit/jit-target-hooks-def.h case-cfn-macros.h \\\n",
                "       cfn-operators.pd omp-device-properties.h\n",
            ),
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n",
                "ifneq ($(multi_target_tags),)\n",
                "# Host code includes the primary target's options.h, \
                 which in a\n",
                "# multi-target build reads the option-state padding \
                 header.\n",
                "generated_files += mt-options-pad.h\n",
                "endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            new_probe,
            opth_include,
            opth_gcc_options,
            opth_cl_optimization,
            opth_cl_target_option,
            optc_pad_init,
            context_prerequisites,
            target_code_prerequisites,
            add_optsize_rules,
            add_options_h_extra,
            add_generated_files,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_context_prerequisites"),
                "Add the per-target option-state padding header.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_target_code_prerequisites"),
                "Add mt-maxima.h and the host tm.h closure, whose \
                 shared source headers the target units also read.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-optsize"),
                "New target; compile genmt-optsize once per enabled \
                 target and generate the per-target mt-options-pad.h \
                 headers.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("generated_files"),
                "Add mt-options-pad.h in multi-target builds.",
            ),
            LogEntry::new("gcc/genmt-optsize.cc", None, "New file."),
            LogEntry::new(
                "gcc/optc-gen.awk",
                None,
                "Initialize the gcc_options pad member in \
                 global_options_init.",
            ),
            LogEntry::new(
                "gcc/opth-gen.awk",
                None,
                "When the option list carries a target block, include \
                 mt-options-pad.h, pad gcc_options, cl_optimization and \
                 cl_target_option out to the build-wide sizes and \
                 assert the padded sizes.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/17-options-pad".into(),
        title: "Pad the option structures to one multi-target layout \
                size"
            .into(),
        body: vec![
            "Common code allocates the objects that carry option state \
             — global_options and its siblings, and the cl_optimization \
             and cl_target_option blocks behind optimization and \
             target_option tree nodes — while each target's own units \
             read and write them through their own options.h layout. \
             One binary with several backends therefore needs every \
             target's gcc_options, cl_optimization and cl_target_option \
             to occupy the same number of bytes. The new genmt-optsize \
             probe compiles once per enabled target against the \
             target's own options.h and prints the sizes and alignments \
             of the three structures; each target's mt-options-pad.h \
             then records the build-wide maximum of each and the pad, \
             if any, that the target adds to reach it."
                .to_string(),
            "opth-gen.awk emits the padding header include, the pad \
             members and the size asserts only when the option list \
             carries a target block, so single-target output stays \
             byte-identical. The probe compiles with MT_OPT_SIZE_PROBE \
             defined, which keeps the padding header and the pad \
             members out of its own measurement and makes the recorded \
             sizes a fixed point; it undefines GENERATOR_FILE around \
             options.h because generator programs otherwise see extern \
             declarations in place of the gcc_options structure. The \
             pad is a plain char array, so a target whose structure \
             alignment is smaller than the largest target's — m68k's \
             cl_target_option aligns to int — lands on the shared size \
             exactly only when that size is a multiple of its own \
             alignment; the merge refuses values that break this, and \
             the emitted STATIC_ASSERTs verify the padded sizes in \
             every inclusion context. optc-gen.awk closes \
             global_options_init with an explicit initializer for the \
             pad member, keeping the aggregate initializer complete \
             under -Wmissing-field-initializers. The probe runs on the build \
             machine, so the values assume the usual build-equals-host \
             configuration, like the other generator programs compiled \
             against target headers."
                .to_string(),
            "The padding equalizes only the sizes: the members of a \
             saved optimization or target block keep their per-target \
             offsets, which stays correct because every access to those \
             blocks goes through the per-target save, restore, print, \
             hash and compare routines that a later commit compiles per \
             target."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 18: each enabled target's options.cc and options-save.cc,
/// generated from the target's own optionlist and compiled into the
/// blob. The rename prologue comes from a shared opt-functions.awk
/// helper called by both generating scripts under -v mt_prefix, so
/// each target's option tables, save machinery and option-state
/// globals export disjoint names; single-target output has no
/// prologue and stays byte-identical. options-save.cc instantiates
/// tree_code_type (a C++17 inline variable, a GNU unique symbol), so
/// the collision audit learns to ignore unique symbols like the other
/// vague-linkage classes.
fn options_units_commit() -> CommitPlan {
    let renames_helper = Edit::Anchored {
        file: "gcc/opt-functions.awk".into(),
        anchor: Anchor::once(
            "p07c18-opt-functions-tail",
            concat!(
                "function find_index(var, var_arry, n_var_arry)\n",
                "{\n",
                "    for (var_index = 0; var_index < n_var_arry; \
                 var_index++)\n",
                "    {\n",
                "        if (var_arry[var_index] == var)\n",
                "            break\n",
                "    }\n",
                "    return var_index\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p07-optfunctions-mt-renames.awk"
            )
            .to_string(),
        ),
    };

    let optc_gen_call = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p07c18-optc-gen-head",
            concat!(
                "print \"/* This file is auto-generated by \
                 optc-gen.awk.  */\"\n",
                "print \"\"\n",
                "print \"#define INCLUDE_MEMORY\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "print \"/* This file is auto-generated by \
                 optc-gen.awk.  */\"\n",
                "print \"\"\n",
                "mt_print_renames()\n",
                "print \"#define INCLUDE_MEMORY\"\n",
            )
            .to_string(),
        ),
    };

    let optc_save_gen_call = Edit::Anchored {
        file: "gcc/optc-save-gen.awk".into(),
        anchor: Anchor::once(
            "p07c18-optc-save-gen-head",
            concat!(
                "print \"/* This file is auto-generated by \
                 optc-save-gen.awk.  */\"\n",
                "print \"\"\n",
                "print \"#define INCLUDE_MEMORY\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "print \"/* This file is auto-generated by \
                 optc-save-gen.awk.  */\"\n",
                "print \"\"\n",
                "mt_print_renames()\n",
                "print \"#define INCLUDE_MEMORY\"\n",
            )
            .to_string(),
        ),
    };

    let add_options_units_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c18-makefile-options-units",
            concat!(
                ".PHONY: mt-check-optsize\n",
                "mt-check-optsize:\n",
                "\t@echo \"mt-check-optsize: not a multi-target \
                 build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p07-makefile-options-units.txt"
            )
            .to_string(),
        ),
    };

    let extend_backend_objects = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c18-backend-objects",
            concat!(
                "\tmt-$(mt_tag)/insn-modes-data.o \\\n",
                "\tmt-$(mt_tag)/target-backend-def.o)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tmt-$(mt_tag)/insn-modes-data.o \\\n",
                "\tmt-$(mt_tag)/options.o mt-$(mt_tag)/options-save.o \
                 \\\n",
                "\tmt-$(mt_tag)/target-backend-def.o)\n",
            )
            .to_string(),
        ),
    };

    let extend_audit_filter = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c18-audit-filter",
            "\t    | awk 'NF >= 3 && $$2 != \"U\" && $$2 !~ \
             /^[WwVv]$$/ \\\n",
        ),
        operation: Operation::Replace(
            "\t    | awk 'NF >= 3 && $$2 != \"U\" && $$2 !~ \
             /^[WwVvu]$$/ \\\n"
                .to_string(),
        ),
    };

    let extend_audit_comment = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c18-audit-comment",
            concat!(
                "# Weak and vague-linkage definitions — inline and \
                 template\n",
                "# instantiations from shared headers — merge in the \
                 linker and are\n",
                "# not collisions.\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# Weak, unique and other vague-linkage definitions — \
                 inline and\n",
                "# template instantiations from shared headers — merge \
                 in the linker\n",
                "# and are not collisions.\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            renames_helper,
            optc_gen_call,
            optc_save_gen_call,
            add_options_units_rules,
            extend_backend_objects,
            extend_audit_filter,
            extend_audit_comment,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_backend_objects"),
                "Add each target's options.o and options-save.o.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-symbols"),
                "Also ignore GNU unique symbols.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-options-units"),
                "New target; generate and compile each enabled \
                 target's options.cc and options-save.cc.",
            ),
            LogEntry::new(
                "gcc/opt-functions.awk",
                Some("mt_print_renames"),
                "New function.",
            ),
            LogEntry::new("gcc/optc-gen.awk", None, "Call it."),
            LogEntry::new("gcc/optc-save-gen.awk", None, "Likewise."),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/18-options-units".into(),
        title: "Compile each multi-target backend's option tables"
            .into(),
        body: vec![
            "Each enabled target's options.cc and options-save.cc now \
             generate from the target's own two-block optionlist and \
             compile into the target's blob: the option table and enum \
             value tables that runtime activation will install for \
             option decoding, the per-target global_options_init image \
             that carries the target's default values, the name-order \
             permutation for find_opt's binary search, and the save, \
             restore, print, hash, compare and stream routines for the \
             target's optimization and target-option blocks. Both \
             files compile against the target's own padded options.h, \
             so their structure layouts agree with the build-wide \
             sizes established by the padding commit."
                .to_string(),
            "The renames come from one shared opt-functions.awk \
             helper, called by both generating scripts, that prints a \
             prologue of defines covering every external name the two \
             files define — the same source-level scheme as the \
             generator programs' --mt-prefix machinery, driven by a \
             new mt_prefix awk variable that only the mt- rules set; \
             single-target output gains no prologue and stays \
             byte-identical. The renamed global_options triple is \
             deliberate: options-save.cc refers to the option-state \
             globals, and within a target's blob those references must \
             bind to the target's own images, whose layout matches the \
             blob's; nothing writes to them until runtime activation \
             installs a target, so they stay unregistered with the \
             garbage collector until the activation commit takes care \
             of the roots."
                .to_string(),
            "options-save.cc instantiates tree_code_type, a C++17 \
             inline variable that the compiler emits as a GNU unique \
             symbol; unique symbols merge in the linker exactly like \
             the other vague-linkage classes, so the collision audit \
             now ignores them too. The options-urls table and the \
             descriptor's binding of the per-target cl_ entry points \
             stay separate steps: the former is diagnostics routing \
             the driver commit revisits, the latter lands with runtime \
             activation."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 19: per-target GTY machinery. gengtype gains --mt-prefix
/// for plugin mode, renaming every marker procedure the plugin output
/// defines; the Makefile runs it once per enabled target's
/// GTY-carrying source against the primary's completed gtype.state,
/// writing mt-<tag>/gt-*.h under exactly the names the port sources
/// include. Root tables embed the output path, so they are per-target
/// without renames; nothing registers them until runtime activation.
fn gt_headers_commit() -> CommitPlan {
    let gengtype_variable = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-plugin-vars",
            concat!(
                "/* The generated plugin output file and name.  */\n",
                "static outf_p plugin_output;\n",
                "static char *plugin_output_filename;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* The generated plugin output file and name.  */\n",
                "static outf_p plugin_output;\n",
                "static char *plugin_output_filename;\n",
                "\n",
                "/* The multi-target prefix renaming the marker \
                 procedures the plugin\n",
                "   output defines; see --mt-prefix.  */\n",
                "static const char *mt_prefix_string;\n",
            )
            .to_string(),
        ),
    };

    let gengtype_function = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-pch-wtd",
            concat!(
                "static const struct write_types_data pch_wtd = {\n",
                "  \"pch_n\", \"pch_p\", \"gt_pch_note_object\", \
                 \"gt_pch_note_object\",\n",
                "  \"gt_pch_note_reorder\",\n",
                "  \"PCH type-walking procedures.  \",\n",
                "  WTK_PCH\n",
                "};\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-gengtype-mt-prefix.cc"
            )
            .to_string(),
        ),
    };

    let gengtype_synthesized = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-synthesized",
            concat!(
                "static outf_p\n",
                "get_output_file_for_structure (const_type_p s)\n",
                "{\n",
                "  const input_file *fn;\n",
                "\n",
                "  gcc_assert (union_or_struct_p (s));\n",
                "  fn = s->u.s.line.file;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static outf_p\n",
                "get_output_file_for_structure (const_type_p s)\n",
                "{\n",
                "  const input_file *fn;\n",
                "\n",
                "  gcc_assert (union_or_struct_p (s));\n",
                "  fn = s->u.s.line.file;\n",
                "\n",
                "  /* In plugin mode, a type synthesized while parsing the\n",
                "     plugin files — say a template instantiation a\n",
                "     redefined type uses — belongs to the plugin output;\n",
                "     the state's own nameless types keep their usual\n",
                "     home.  */\n",
                "  if (plugin_output && fn == NULL && s->state_number < 0)\n",
                "    return plugin_output;\n",
            )
            .to_string(),
        ),
    };

    let gengtype_marking = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-marking",
            "  set_gc_used (variables);\n",
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-gengtype-mt-marking.cc"
            )
            .to_string(),
        ),
    };

    let gengtype_long_option = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-long-options",
            "  {\"plugin\", required_argument, NULL, 'P'},\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  {\"plugin\", required_argument, NULL, 'P'},\n",
                "  {\"mt-prefix\", required_argument, NULL, 'm'},\n",
            )
            .to_string(),
        ),
    };

    let gengtype_getopt = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-getopt",
            "  while ((opt = getopt_long (argc, argv, \
             \"hVvdP:S:B:I:w:r:D\",\n",
        ),
        operation: Operation::Replace(
            "  while ((opt = getopt_long (argc, argv, \
             \"hVvdP:S:B:I:w:r:Dm:\",\n"
                .to_string(),
        ),
    };

    let gengtype_case = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-case",
            concat!(
                "\tcase 'P':\t\t/* --plugin */\n",
                "\t  if (optarg)\n",
                "\t    plugin_output_filename = optarg;\n",
                "\t  else\n",
                "\t    fatal (\"missing plugin output file name\");\n",
                "\t  break;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tcase 'P':\t\t/* --plugin */\n",
                "\t  if (optarg)\n",
                "\t    plugin_output_filename = optarg;\n",
                "\t  else\n",
                "\t    fatal (\"missing plugin output file name\");\n",
                "\t  break;\n",
                "\tcase 'm':\t\t/* --mt-prefix */\n",
                "\t  if (optarg)\n",
                "\t    mt_prefix_string = optarg;\n",
                "\t  else\n",
                "\t    fatal (\"missing multi-target prefix\");\n",
                "\t  break;\n",
            )
            .to_string(),
        ),
    };

    let gengtype_usage = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-usage",
            concat!(
                "  printf (\"\\t -P | --plugin <output-file> \
                 <plugin-src> ... \"\n",
                "\t  \" \\t# Generate for plugin.\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"\\t -P | --plugin <output-file> \
                 <plugin-src> ... \"\n",
                "\t  \" \\t# Generate for plugin.\\n\");\n",
                "  printf (\"\\t -m | --mt-prefix <prefix> \"\n",
                "\t  \" \\t# Rename the plugin output's markers for \
                 one target.\\n\");\n",
            )
            .to_string(),
        ),
    };

    let gengtype_validate = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-validate",
            concat!(
                "  if (plugin_output_filename)\n",
                "    {\n",
                "      /* In plugin mode we require some input \
                 files.  */\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  if (mt_prefix_string && !plugin_output_filename)\n",
                "    fatal (\"--mt-prefix only applies to plugin \
                 mode\");\n",
                "  if (plugin_output_filename)\n",
                "    {\n",
                "      /* In plugin mode we require some input \
                 files.  */\n",
            )
            .to_string(),
        ),
    };

    let gengtype_call = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p07c19-gengtype-call",
            concat!(
                "  write_types (output_header, structures, \
                 &ggc_wtd);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  if (plugin_output && mt_prefix_string)\n",
                "    write_mt_prefix_defines (plugin_output, \
                 structures);\n",
                "  write_types (output_header, structures, \
                 &ggc_wtd);\n",
            )
            .to_string(),
        ),
    };

    let add_gt_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c19-makefile-gt-headers",
            concat!(
                ".PHONY: mt-check-options-units\n",
                "mt-check-options-units:\n",
                "\t@echo \"mt-check-options-units: not a multi-target \
                 build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-gt-headers.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            gengtype_variable,
            gengtype_function,
            gengtype_synthesized,
            gengtype_marking,
            gengtype_long_option,
            gengtype_getopt,
            gengtype_case,
            gengtype_usage,
            gengtype_validate,
            gengtype_call,
            add_gt_rules,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-gt-headers"),
                "New target; run gengtype in plugin mode once per \
                 enabled target's GTY-carrying source.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("mt_prefix_string"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("write_mt_prefix_defines"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("get_output_file_for_structure"),
                "In plugin mode, give the plugin output the types \
                 synthesized while parsing the plugin files.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("gengtype_long_options"),
                "Add --mt-prefix.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("print_usage"),
                "Document it.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("parse_program_options"),
                "Accept it in plugin mode only.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("main"),
                "Re-walk the marked types the plugin output owns; \
                 emit the renames ahead of the type walkers.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/19-gt-headers".into(),
        title: "Generate each multi-target backend's GTY machinery"
            .into(),
        body: vec![
            "Every port's main translation unit ends by including its \
             gt- header, so compiling the ports' code per enabled \
             target needs per-target GTY machinery first. gengtype \
             already has the right producer: plugin mode, run against \
             the primary's completed gtype.state, parses the given \
             sources in the full knowledge of the core types and emits \
             marker procedures and root tables for exactly what they \
             declare — and a type the sources define afresh overrides \
             the state's, so a secondary target's machine_function \
             walker walks the secondary's own layout even though the \
             primary's is on record. Each enabled target runs it once \
             for the port's main unit, which owns the types the \
             port's headers define, and once per further GTY-carrying \
             source, which owns its own file-static roots; every run \
             also reads the port's GTY-carrying headers, since the \
             sources use types those declare."
                .to_string(),
            "Two targets routinely define markers under one name — \
             every port calls its per-function state \
             machine_function — and one port's headers can hand the \
             same marker to two of its runs. The new --mt-prefix \
             option renames every marker procedure a plugin output \
             defines, by construction of the same define-prologue \
             shape as the generator programs' --mt-prefix machinery; \
             markers the read-in state owns keep their names, so the \
             outputs still reach the shared marking routines. The \
             root tables already embed the output path in their \
             names, so writing mt-<tag>/gt-<stem>.h — in place, \
             exactly as the primary gengtype run writes its own gt- \
             headers, under the names the port sources include — \
             keeps them per-target without renames."
                .to_string(),
            "Two plugin-mode gaps surface once a plugin file \
             redefines a state-held type, which never happens for the \
             mode's original audience. The state records every type's \
             mark, and the marking walk stops at an already-marked \
             type, so the field types only the redefinition uses — \
             aarch64's machine_function holds vectors no x86_64 type \
             touches — were never marked; gengtype now re-walks the \
             marked types the plugin output owns. And a type \
             synthesized during the plugin parse, such as a vector \
             instantiation, carries no source location, which routed \
             its marker to the never-written base files; those types \
             now belong to the plugin output, recognizable by their \
             creation this run against the state's nameless types."
                .to_string(),
            "Plugin mode emits no PCH walkers, which fits: \
             precompiled headers remain a primary-target facility, \
             and the activation commit fences them for secondary \
             targets. Nothing consumes the outputs or registers the \
             root tables yet; the port translation units compile \
             against them next, and runtime activation registers each \
             target's roots through the existing plugin root path."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec!["dot, space, space, end of comment".into()],
    }
}

/// Commit 20: the secondary targets' port code. Each secondary
/// target's out_file and extra_objs compile into mt-<tag>/ against
/// the target's own headers, with targetm renamed through a tm.h
/// define (mkconfig.sh's native mechanism), and link into BACKEND.
/// The primary's port stays the host's objects — its blob shares
/// them — so self-mode is unchanged and core code keeps reaching the
/// primary's targetm directly until runtime activation. configure
/// substitutes the secondary port object list; config.gcc grows a
/// multi_target_port_products knob for fragment header products
/// (i386-builtin-types.inc, aarch64-builtin-iterators.h).
fn port_units_commit(config: &Config) -> CommitPlan {
    let configure_port_objects = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c20-configure-port-objects",
            concat!(
                "  multi_target_tags=`echo $multi_target_tags`\n",
                "fi\n",
                "AC_SUBST(multi_target_tags)\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/\
                 p07-configure-port-objects.ac"
            )
            .to_string(),
        ),
    };

    let configure_capture_variable = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c20-configure-capture-list",
            concat!(
                "  extra_gcc_objs c_target_objs cxx_target_objs \
                 d_target_objs \\\n",
                "  target_gtfiles target_cpu_default tmake_file\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  extra_gcc_objs c_target_objs cxx_target_objs \
                 d_target_objs \\\n",
                "  target_gtfiles target_cpu_default tmake_file \\\n",
                "  multi_target_port_products\"\n",
            )
            .to_string(),
        ),
    };

    let config_gcc_doc = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once(
            "p07c20-config-gcc-doc",
            concat!(
                "#  multi_target_ready\tSet to yes if the port can be \
                 included as a\n",
                "#\t\t\tsecondary target of a multi-target compiler.\n",
                "#\t\t\tDefaults to no.\n",
                "#\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#  multi_target_ready\tSet to yes if the port can be \
                 included as a\n",
                "#\t\t\tsecondary target of a multi-target compiler.\n",
                "#\t\t\tDefaults to no.\n",
                "#\n",
                "#  multi_target_port_products\n",
                "#\t\t\tHeader-like files the port's makefile \
                 fragments\n",
                "#\t\t\tgenerate and its own sources include; a\n",
                "#\t\t\tmulti-target build makes them per target \
                 before\n",
                "#\t\t\tcompiling the port.\n",
                "#\n",
            )
            .to_string(),
        ),
    };

    let config_gcc_default = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once(
            "p07c20-config-gcc-default",
            concat!("target_gtfiles=\n", "multi_target_ready=no\n"),
        ),
        operation: Operation::Replace(
            concat!(
                "target_gtfiles=\n",
                "multi_target_ready=no\n",
                "multi_target_port_products=\n",
            )
            .to_string(),
        ),
    };

    let config_gcc_aarch64 = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once(
            "p07c20-config-gcc-aarch64",
            concat!(
                "aarch64*-*-*)\n",
                "\tcpu_type=aarch64\n",
                "\tmulti_target_ready=yes\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "aarch64*-*-*)\n",
                "\tcpu_type=aarch64\n",
                "\tmulti_target_ready=yes\n",
                "\tmulti_target_port_products=aarch64-builtin-\
                 iterators.h\n",
            )
            .to_string(),
        ),
    };

    let config_gcc_i386 = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once(
            "p07c20-config-gcc-i386",
            concat!(
                "i[34567]86-*-* | x86_64-*-*)\n",
                "\tcpu_type=i386\n",
                "\tmulti_target_ready=yes\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "i[34567]86-*-* | x86_64-*-*)\n",
                "\tcpu_type=i386\n",
                "\tmulti_target_ready=yes\n",
                "\tmulti_target_port_products=i386-builtin-types.inc\n",
            )
            .to_string(),
        ),
    };

    let genattr_length_getter = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p07c20-genattr-length-getter",
            concat!(
                "  printf (\"#define HAVE_ATTR_%s 1\\n\", ",
                "XSTR (attr, 0));\n",
                "\n",
                "  mt_prefix_define (\"get_attr_\", XSTR (attr, 0));\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"#define HAVE_ATTR_%s 1\\n\", ",
                "XSTR (attr, 0));\n",
                "\n",
                "  /* The length attribute's getter is final.cc's, not\n",
                "     generated code: it reads the lengths\n",
                "     shorten_branches stored, and stays shared.  */\n",
                "  if (strcmp (XSTR (attr, 0), \"length\") != 0)\n",
                "    mt_prefix_define (\"get_attr_\", ",
                "XSTR (attr, 0));\n",
            )
            .to_string(),
        ),
    };

    let backend_definition = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c20-backend-definition",
            concat!(
                "BACKEND = $(EXTRA_BACKEND_OBJS) target-registry.o \\\n",
                "\ttarget-backend-def.o libbackend.a main.o \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "BACKEND = $(EXTRA_BACKEND_OBJS) target-registry.o \\\n",
                "\ttarget-backend-def.o $(mt_backend_objects) \\\n",
                "\tlibbackend.a main.o \\\n",
            )
            .to_string(),
        ),
    };

    let tm_header_rename = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c20-tm-header-rename",
            concat!(
                "\t. ./mt-config-$*.sh; \\\n",
                "\tmt_mkconfig=`cd $(srcdir); ",
                "${PWD_COMMAND}`/mkconfig.sh; \\\n",
                "\tcd mt-$* && \\\n",
                "\tTARGET_CPU_DEFAULT=\"$$mt_target_cpu_default_final\"",
                " \\\n",
                "\tHEADERS=\"$$mt_tm_include_list\" \\\n",
                "\tDEFINES=\"$$mt_tm_defines_final ",
                "$(mt_tm_extra_defines)\" \\\n",
                "\t$(SHELL) $$mt_mkconfig tm.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t. ./mt-config-$*.sh; \\\n",
                "\tmt_mkconfig=`cd $(srcdir); ",
                "${PWD_COMMAND}`/mkconfig.sh; \\\n",
                "\tmt_rename_defines=; \\\n",
                "\tif test \"$*\" != \"$(firstword ",
                "$(multi_target_tags))\"; then \\\n",
                "\t  for mt_name in targetm ms_va_list_type_node \\\n",
                "\t    linux_libc_has_function \\\n",
                "\t    linux_libm_function_max_error \\\n",
                "\t    linux_fortify_source_default_level; do \\\n",
                "\t    mt_rename_defines=\"$$mt_rename_defines \\\n",
                "\t      $$mt_name=mt_$*_$$mt_name\"; \\\n",
                "\t  done; \\\n",
                "\tfi; \\\n",
                "\tcd mt-$* && \\\n",
                "\tTARGET_CPU_DEFAULT=\"$$mt_target_cpu_default_final\"",
                " \\\n",
                "\tHEADERS=\"$$mt_tm_include_list\" \\\n",
                "\tDEFINES=\"$$mt_tm_defines_final ",
                "$(mt_tm_extra_defines) \\\n",
                "\t  $$mt_rename_defines\" \\\n",
                "\t$(SHELL) $$mt_mkconfig tm.h\n",
            )
            .to_string(),
        ),
    };

    let tm_header_comment = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c20-tm-header-comment",
            concat!(
                "# as in the build's own tm.h.  The primary target's \
                 tm.h is\n",
                "# byte-identical to the build's tm.h by \
                 construction.\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# as in the build's own tm.h.  The primary target's \
                 tm.h is\n",
                "# byte-identical to the build's tm.h by construction; \
                 a secondary\n",
                "# target's tm.h also renames targetm — and the \
                 exports of the\n",
                "# shared gnu-user/linux code several ports compile — \
                 to the\n",
                "# target's own, because the secondary's port compiles \
                 once into\n",
                "# its blob while the primary's port remains the \
                 host's own\n",
                "# objects.\n",
            )
            .to_string(),
        ),
    };

    let fragments_stamp = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c20-fragments-stamp",
            "\t  echo \"AWK = $(AWK)\"; \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t  echo \"AWK = $(AWK)\"; \\\n",
                "\t  echo \"STAMP = $(STAMP)\"; \\\n",
            )
            .to_string(),
        ),
    };

    let extend_backend_objects = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c20-backend-objects",
            concat!(
                "\tmt-$(mt_tag)/target-backend-def.o)\n",
                "BACKEND += $(mt_backend_objects)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tmt-$(mt_tag)/target-backend-def.o) \\\n",
                "\t$(mt_port_objects)\n",
                "mt_port_objects = @multi_target_port_objects@\n",
            )
            .to_string(),
        ),
    };

    let add_port_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c20-makefile-port-units",
            concat!(
                ".PHONY: mt-check-gt-headers\n",
                "mt-check-gt-headers:\n",
                "\t@echo \"mt-check-gt-headers: not a multi-target \
                 build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-port-units.txt"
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
        edits: vec![
            configure_port_objects,
            configure_capture_variable,
            config_gcc_doc,
            config_gcc_default,
            config_gcc_aarch64,
            config_gcc_i386,
            genattr_length_getter,
            backend_definition,
            tm_header_rename,
            tm_header_comment,
            fragments_stamp,
            extend_backend_objects,
            add_port_rules,
            regenerate_configure,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-port-units"),
                "New target; compile each secondary target's out_file \
                 and extra_objs into the target's blob.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_backend_objects"),
                "Link them.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("BACKEND"),
                "Place the targets' objects ahead of libbackend.a, so \
                 that references only they make still pull the \
                 archive's members.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/cs-tm.h"),
                "Rename targetm, ms_va_list_type_node and the \
                 shared gnu-user exports in a secondary target's \
                 tm.h.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/fragments.mk"),
                "Provide STAMP to the fragment sub-make.",
            ),
            LogEntry::new(
                "gcc/config.gcc",
                Some("multi_target_port_products"),
                "New variable; document it and set it for the aarch64 \
                 and i386 ports.",
            ),
            LogEntry::new(
                "gcc/configure.ac",
                Some("multi_target_port_objects"),
                "Substitute the secondary targets' port objects; \
                 capture multi_target_port_products.",
            ),
            LogEntry::new("gcc/configure", None, "Regenerate."),
            LogEntry::new(
                "gcc/genattr.cc",
                None,
                "Do not rename the length attribute's getter; \
                 final.cc owns it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/20-port-units".into(),
        title: "Compile the secondary targets' ports into their blobs"
            .into(),
        body: vec![
            "Each secondary target's port code — the out_file and the \
             extra_objs config.gcc names — now compiles into the \
             target's blob against the target's own headers and links \
             into the compiler. The primary target's port stays the \
             host's own objects, exactly as today: its blob shares \
             them, core code keeps reaching its targetm directly, and \
             the degenerate self-mode configuration therefore builds \
             no per-target port copies at all. A secondary target's \
             tm.h renames targetm to the target's own through a \
             mkconfig.sh define, so the port's unchanged definition, \
             every reference from the target's generated units and \
             the dummies gencondmd fabricates all follow the rename \
             by construction. The exports of config/linux.cc rename \
             the same way: several ports compile the shared gnu-user \
             code, each copy reads option variables at the target's \
             own offsets, and the audit showed the copies colliding \
             across blobs. ms_va_list_type_node renames too: more \
             than one port implements the MS ABI variable-argument \
             list, and nothing outside the ports' own code names it. \
             The ports' other exports carry their port \
             prefixes, and the extended collision audit now covers \
             them all. Two consequences of ports entering the link \
             surface here: the targets' objects move ahead of \
             libbackend.a, because a reference only a blob makes — \
             aarch64's load-pair pass deriving from core's \
             pair-fusion — must still pull the archive's member; and \
             genattr stops renaming the length attribute's getter, \
             which is final.cc's shared reader of shorten_branches \
             results, not generated code."
                .to_string(),
            "A port source resolves by its object's name under \
             config/, where ports keep every such source — the \
             resolver insists on exactly one match — and compiles \
             with the same flags the port's makefile fragments use, \
             which for every multi-target-ready port are the stock \
             COMPILE flags. The header-like files those fragments \
             generate for the port's own sources, i386's \
             builtin-types table and aarch64's builtin iterators, \
             cannot be derived from the captured configuration, so \
             multi-target-ready ports declare them in a new \
             config.gcc variable, multi_target_port_products, and \
             each target builds its own copies through the isolated \
             fragment sub-make that already produces the build \
             headers. The per-target GTY headers from the previous \
             commit complete the ports' includes."
                .to_string(),
            "The secondary targets' language-specific objects \
             (c_target_objs and friends) and their common/config \
             vectors stay host-side for now: nothing reaches a \
             secondary target's language hooks until activation \
             installs vectors, and the driver keeps the primary's \
             common vector. With the ports linked, the three-target \
             compiler binaries can resolve the port references from \
             every blob; binding each descriptor's targetm and \
             cl_ entry points to these objects lands with runtime \
             activation."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 21: the poly_int coefficient superset. genmodes gains
/// --mt-poly-coeffs=<n>; a multi-target build computes the superset
/// of the enabled targets' counts from their mode dumps and stamps
/// every insn-modes.h with it, plus MT_NATIVE_POLY_COEFFS for the
/// target's own count — the macro coretypes.h already gates the
/// checked scalar conversion on (p05's landed surface). This makes
/// every translation unit of a multi-target build agree on the
/// poly_int template parameter, resolving the cross-blob link.
fn poly_coeffs_commit() -> CommitPlan {
    let genmodes_variables = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-zero-coeffs",
            concat!(
                "/* Text to add to the constant part of a poly_int \
                 initializer in\n",
                "   order to fill out te whole structure.  */\n",
                "#if NUM_POLY_INT_COEFFS == 1\n",
                "#define ZERO_COEFFS \"\"\n",
                "#elif NUM_POLY_INT_COEFFS == 2\n",
                "#define ZERO_COEFFS \", 0\"\n",
                "#else\n",
                "#error \"Unknown value of NUM_POLY_INT_COEFFS\"\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* The number of coefficients the emitted poly_int \
                 initializers\n",
                "   carry: the native NUM_POLY_INT_COEFFS, or the \
                 superset of every\n",
                "   enabled target's count that a multi-target build \
                 passes through\n",
                "   --mt-poly-coeffs.  */\n",
                "static unsigned int poly_coeffs = \
                 NUM_POLY_INT_COEFFS;\n",
                "static bool mt_poly_override = false;\n",
            )
            .to_string(),
        ),
    };

    let genmodes_helper = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-tagged-printf",
            concat!(
                "#define tagged_printf(FMT, ARG, TAG) do {\t\t\\\n",
                "  int count_ = printf (\"  \" FMT \",\", ARG);\t\t\\\n",
                "  printf (\"%*s/* %s */\\n\", 27 - count_, \"\", \
                 TAG);\t\\\n",
                "} while (0)\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-genmodes-poly-emit.cc"
            )
            .to_string(),
        ),
    };

    let genmodes_precision = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-precision",
            concat!(
                "    if (m->precision != (unsigned int)-1)\n",
                "      tagged_printf (\"{ %u\" ZERO_COEFFS \" }\", \
                 m->precision, m->name);\n",
                "    else\n",
                "      tagged_printf (\"{ %u * BITS_PER_UNIT\" \
                 ZERO_COEFFS \" }\",\n",
                "\t\t     m->bytesize, m->name);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "    if (m->precision != (unsigned int)-1)\n",
                "      tagged_poly_printf (\"%u\", m->precision, \
                 m->name);\n",
                "    else\n",
                "      tagged_poly_printf (\"%u * BITS_PER_UNIT\", \
                 m->bytesize, m->name);\n",
            )
            .to_string(),
        ),
    };

    let genmodes_size = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-size",
            "    tagged_printf (\"{ %u\" ZERO_COEFFS \" }\", \
             m->bytesize, m->name);\n",
        ),
        operation: Operation::Replace(
            "    tagged_poly_printf (\"%u\", m->bytesize, m->name);\n"
                .to_string(),
        ),
    };

    let genmodes_nunits = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-nunits",
            "    tagged_printf (\"{ %u\" ZERO_COEFFS \" }\", \
             m->ncomponents, m->name);\n",
        ),
        operation: Operation::Replace(
            "    tagged_poly_printf (\"%u\", m->ncomponents, \
             m->name);\n"
                .to_string(),
        ),
    };

    let genmodes_header_define = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-header-define",
            "  printf (\"#define NUM_POLY_INT_COEFFS %d\\n\", \
             NUM_POLY_INT_COEFFS);\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"#define NUM_POLY_INT_COEFFS %u\\n\", \
                 poly_coeffs);\n",
                "  if (mt_poly_override)\n",
                "    printf (\"#define MT_NATIVE_POLY_COEFFS %d\\n\",\n",
                "\t    NUM_POLY_INT_COEFFS);\n",
            )
            .to_string(),
        ),
    };

    let genmodes_arguments = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p07c21-genmodes-arguments",
            concat!(
                "  if (argc == 1)\n",
                "    ;\n",
                "  else if (argc == 2 && !strcmp (argv[1], \"-h\"))\n",
                "    gen_header = true;\n",
                "  else if (argc == 2 && !strcmp (argv[1], \"-i\"))\n",
                "    gen_inlines = true;\n",
                "  else if (argc == 2 && !strcmp (argv[1], \"-m\"))\n",
                "    gen_min = true;\n",
                "  else if (argc == 2 && !strcmp (argv[1], \"-X\"))\n",
                "    gen_dump = true;\n",
                "  else\n",
                "    {\n",
                "      error (\"usage: %s [-h|-i|-m|-X] > file\", \
                 progname);\n",
                "      return FATAL_EXIT_CODE;\n",
                "    }\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/p07-genmodes-poly-args.cc"
            )
            .to_string(),
        ),
    };

    let machmode_fixed_size = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p07c21-machmode-fixed-size",
            concat!(
                "/* Always treat machine modes as fixed-size while ",
                "compiling code specific\n",
                "   to targets that have no variable-size modes.  */\n",
                "#if defined (IN_TARGET_CODE) && ",
                "NUM_POLY_INT_COEFFS == 1\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Always treat machine modes as fixed-size while ",
                "compiling code specific\n",
                "   to targets that have no variable-size modes.  In a ",
                "multi-target\n",
                "   build every unit compiles at the coefficient ",
                "superset, and the\n",
                "   code of a target with no variable-size modes of ",
                "its own keeps the\n",
                "   fixed-size view of them.  */\n",
                "#if defined (IN_TARGET_CODE) \\\n",
                "    && (NUM_POLY_INT_COEFFS == 1 \\\n",
                "\t|| (defined (MT_NATIVE_POLY_COEFFS) \\\n",
                "\t    && MT_NATIVE_POLY_COEFFS == 1))\n",
            )
            .to_string(),
        ),
    };

    let primary_modes_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c21-primary-modes-rules",
            concat!(
                "s-modes: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) > \
                 tmp-modes.cc\n",
                "\t$(SHELL) $(srcdir)/../move-if-change tmp-modes.cc \
                 insn-modes.cc\n",
                "\t$(STAMP) s-modes\n",
                "\n",
                "s-modes-h: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) -h > \
                 tmp-modes.h\n",
                "\t$(SHELL) $(srcdir)/../move-if-change tmp-modes.h \
                 insn-modes.h\n",
                "\t$(STAMP) s-modes-h\n",
                "\n",
                "s-modes-inline-h: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) -i > \
                 tmp-modes-inline.h\n",
                "\t$(SHELL) $(srcdir)/../move-if-change \
                 tmp-modes-inline.h \\\n",
                "\t  insn-modes-inline.h\n",
                "\t$(STAMP) s-modes-inline-h\n",
                "\n",
                "s-modes-m: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) -m > \
                 tmp-min-modes.cc\n",
                "\t$(SHELL) $(srcdir)/../move-if-change \
                 tmp-min-modes.cc min-insn-modes.cc\n",
                "\t$(STAMP) s-modes-m\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "s-modes: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) \
                 $(mt_poly_flag) \\\n",
                "\t  > tmp-modes.cc\n",
                "\t$(SHELL) $(srcdir)/../move-if-change tmp-modes.cc \
                 insn-modes.cc\n",
                "\t$(STAMP) s-modes\n",
                "\n",
                "s-modes-h: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) -h \
                 $(mt_poly_flag) \\\n",
                "\t  > tmp-modes.h\n",
                "\t$(SHELL) $(srcdir)/../move-if-change tmp-modes.h \
                 insn-modes.h\n",
                "\t$(STAMP) s-modes-h\n",
                "\n",
                "s-modes-inline-h: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) -i \
                 $(mt_poly_flag) \\\n",
                "\t  > tmp-modes-inline.h\n",
                "\t$(SHELL) $(srcdir)/../move-if-change \
                 tmp-modes-inline.h \\\n",
                "\t  insn-modes-inline.h\n",
                "\t$(STAMP) s-modes-inline-h\n",
                "\n",
                "s-modes-m: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) -m \
                 $(mt_poly_flag) \\\n",
                "\t  > tmp-min-modes.cc\n",
                "\t$(SHELL) $(srcdir)/../move-if-change \
                 tmp-min-modes.cc min-insn-modes.cc\n",
                "\t$(STAMP) s-modes-m\n",
            )
            .to_string(),
        ),
    };

    let per_tag_modes_h = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c21-per-tag-modes-h",
            concat!(
                "$(multi_target_tags:%=mt-%/insn-modes.h): \
                 mt-%/insn-modes.h: \\\n",
                "  build/mt-%/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -h \
                 \\\n",
                "\t  > tmp-mt-$*-modes.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "$(multi_target_tags:%=mt-%/insn-modes.h): \
                 mt-%/insn-modes.h: \\\n",
                "  build/mt-%/genmodes$(build_exeext) mt-poly-coeffs\n",
                "\t$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -h \
                 \\\n",
                "\t  $(mt_poly_flag) > tmp-mt-$*-modes.h\n",
            )
            .to_string(),
        ),
    };

    let per_tag_modes_inline = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c21-per-tag-modes-inline",
            concat!(
                "$(multi_target_tags:%=mt-%/insn-modes-inline.h): \\\n",
                "  mt-%/insn-modes-inline.h: \
                 build/mt-%/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -i \
                 \\\n",
                "\t  > tmp-mt-$*-modes-inline.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "$(multi_target_tags:%=mt-%/insn-modes-inline.h): \\\n",
                "  mt-%/insn-modes-inline.h: \
                 build/mt-%/genmodes$(build_exeext) \\\n",
                "  mt-poly-coeffs\n",
                "\t$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -i \
                 \\\n",
                "\t  $(mt_poly_flag) > tmp-mt-$*-modes-inline.h\n",
            )
            .to_string(),
        ),
    };

    let per_tag_min_modes = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c21-per-tag-min-modes",
            concat!(
                "$(multi_target_tags:%=mt-%/min-insn-modes.cc): \
                 mt-%/min-insn-modes.cc: \\\n",
                "  build/mt-%/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -m \
                 \\\n",
                "\t  > tmp-mt-$*-min-modes.cc\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "$(multi_target_tags:%=mt-%/min-insn-modes.cc): \
                 mt-%/min-insn-modes.cc: \\\n",
                "  build/mt-%/genmodes$(build_exeext) mt-poly-coeffs\n",
                "\t$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -m \
                 \\\n",
                "\t  $(mt_poly_flag) > tmp-mt-$*-min-modes.cc\n",
            )
            .to_string(),
        ),
    };

    let target_code_mode_headers = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c21-target-code-mode-headers",
            "  mt-%/tm-constrs.h mt-%/mt-options-pad.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt-%/tm-constrs.h mt-%/mt-options-pad.h \\\n",
                "  mt-%/insn-modes.h mt-%/insn-modes-inline.h\n",
            )
            .to_string(),
        ),
    };

    let add_poly_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c21-makefile-poly-coeffs",
            concat!(
                ".PHONY: mt-check-port-units\n",
                "mt-check-port-units:\n",
                "\t@echo \"mt-check-port-units: not a multi-target \
                 build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p07-makefile-poly-coeffs.txt"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            genmodes_variables,
            genmodes_helper,
            genmodes_precision,
            genmodes_size,
            genmodes_nunits,
            genmodes_header_define,
            genmodes_arguments,
            machmode_fixed_size,
            target_code_mode_headers,
            primary_modes_rules,
            per_tag_modes_h,
            per_tag_modes_inline,
            per_tag_min_modes,
            add_poly_rules,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-poly-coeffs"),
                "New target; compute the superset of the enabled \
                 targets' poly_int coefficient counts.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-modes, s-modes-h, s-modes-inline-h, s-modes-m"),
                "Pass it to genmodes in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some(
                    "mt-%/insn-modes.h, mt-%/insn-modes-inline.h, \
                     mt-%/min-insn-modes.cc",
                ),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_target_code_prerequisites"),
                "Add the per-target mode headers; the superset makes \
                 them an input that changes.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("poly_coeffs, mt_poly_override"),
                "New variables.",
            ),
            LogEntry::new("gcc/genmodes.cc", Some("ZERO_COEFFS"), "Delete."),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("tagged_poly_printf"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some(
                    "emit_mode_precision, emit_mode_size, \
                     emit_mode_nunits",
                ),
                "Use it.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("emit_insn_modes_h"),
                "Emit the requested coefficient count and \
                 MT_NATIVE_POLY_COEFFS.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("main"),
                "Parse --mt-poly-coeffs.",
            ),
            LogEntry::new(
                "gcc/machmode.h",
                Some("ONLY_FIXED_SIZE_MODES"),
                "Keep the fixed-size view in the code of a target \
                 whose native coefficient count is 1.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/21-poly-coeffs".into(),
        title: "Compile multi-target builds at one poly_int width"
            .into(),
        body: vec![
            "A multi-target compiler links one set of poly_int entry \
             points, so every translation unit must agree on the \
             template's coefficient count: the aarch64 blob calls \
             core routines at two coefficients, and a coefficient-1 \
             core cannot provide them. Every insn-modes.h of a \
             multi-target build — the build's own and each target's — \
             now carries the superset of the enabled targets' counts, \
             computed from the targets' mode dumps, which depend only \
             on the mode definitions. Core code is \
             coefficient-generic by policy, native two-coefficient \
             builds prove it daily, and the checked scalar conversion \
             that coretypes.h enables from MT_NATIVE_POLY_COEFFS — \
             only under IN_TARGET_CODE, and only for a target whose \
             native count is lower than the build's — keeps a \
             coefficient-1 port's scalar idioms compiling, with the \
             is_constant assertion catching any value that actually \
             uses the higher coefficients. The same target code also \
             keeps ONLY_FIXED_SIZE_MODES, since none of its own modes \
             are variable-sized: the mode accessors keep returning \
             scalars there, exactly as in the target's native build."
                .to_string(),
            "genmodes therefore gains --mt-poly-coeffs=<n>: the \
             emitted initializers pad their poly_int constants to the \
             requested count through the new tagged_poly_printf, \
             which reproduces the native output byte for byte when no \
             override is given, and insn-modes.h states the override \
             next to the target's own count. The option refuses a \
             count that does not cover the native one. Single-target \
             builds never pass the option and are unchanged; the \
             degenerate self-mode configuration passes its own count, \
             so its conversion gate stays exactly the native one."
                .to_string(),
            "The superset changes only the unused upper coefficients \
             of a coefficient-1 target's values, and every structure \
             they size grows identically in every translation unit of \
             the build. The remaining gap to a complete three-target \
             link is the secondary targets' common/config objects, \
             which their renamed option tables reference; those land \
             with the driver and activation work."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "dot, space, space, end of comment".into(),
            "there should be no space before a left square bracket"
                .into(),
        ],
    }
}

/// Commit 22: the secondary targets' common/config objects. Each
/// secondary target's <cpu>-common.o joins the port object list —
/// aarch64's port calls its option-parsing helpers, so the blob must
/// carry them — compiled by the same rule with the source resolver
/// extended to common/config/. Every port's common file defines
/// targetm_common, so it joins the tm.h rename list next to targetm.
fn common_units_commit(config: &Config) -> CommitPlan {
    let configure_common_object = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p07c22-configure-common-object",
            concat!(
                "  mt_objects=`(. ./mt-config-$mt_tag.sh; \\\n",
                "\t       echo \\`basename $mt_out_file .cc\\`.o \
                 $mt_extra_objs)`\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_objects=`(. ./mt-config-$mt_tag.sh; \\\n",
                "\t       echo \\`basename $mt_out_file .cc\\`.o \
                 $mt_extra_objs; \\\n",
                "\t       mt_common=$mt_cpu_type-common.cc; \\\n",
                "\t       test -f \
                 \"$srcdir/common/config/$mt_cpu_type/$mt_common\" \
                 \\\n",
                "\t\t && echo $mt_cpu_type-common.o)`\n",
            )
            .to_string(),
        ),
    };

    let resolver_common_config = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c22-resolver-common-config",
            "\tmt_source=`find $(srcdir)/config -name $(notdir $*).cc \
             -type f`; \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\tmt_source=`find $(srcdir)/config \
                 $(srcdir)/common/config \\\n",
                "\t  -name $(notdir $*).cc -type f`; \\\n",
            )
            .to_string(),
        ),
    };

    let tm_header_common_rename = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c22-tm-header-common-rename",
            concat!(
                "\t  for mt_name in targetm ms_va_list_type_node \\\n",
                "\t    linux_libc_has_function \\\n",
                "\t    linux_libm_function_max_error \\\n",
                "\t    linux_fortify_source_default_level; do \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t  for mt_name in targetm targetm_common \\\n",
                "\t    ms_va_list_type_node linux_libc_has_function \\\n",
                "\t    linux_libm_function_max_error \\\n",
                "\t    linux_fortify_source_default_level; do \\\n",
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
        edits: vec![
            configure_common_object,
            resolver_common_config,
            tm_header_common_rename,
            regenerate_configure,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_port_objects"),
                "Also resolve port sources under common/config.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/cs-tm.h"),
                "Also rename targetm_common.",
            ),
            LogEntry::new(
                "gcc/configure.ac",
                Some("multi_target_port_objects"),
                "Add the port's common object.",
            ),
            LogEntry::new("gcc/configure", None, "Regenerate."),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/22-common-units".into(),
        title: "Compile the secondary targets' common objects".into(),
        body: vec![
            "A port's code leans on its common/config sibling: \
             aarch64's backend calls the option-parsing and \
             feature-string helpers that live in aarch64-common.cc, \
             so the blob must carry the file. Each secondary target's \
             <cpu>-common.o now joins the configure-substituted port \
             object list whenever the source exists, and compiles \
             through the same rule as the other port objects, with \
             the source resolver taught to look under common/config \
             as well. Every port's common file defines the \
             targetm_common vector under one name, so it renames \
             through the secondary tm.h exactly like targetm; the \
             files' other exports already carry their port prefixes. \
             The primary's common object stays in libcommon-target.a \
             as today, and the driver keeps using it; binding each \
             descriptor's common vector lands with runtime \
             activation."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 23: MAX_HARD_REGISTERS takes its multi-target value. p05
/// prepared hard-reg-set.h to size HARD_REG_SET and target_hard_regs
/// from MAX_HARD_REGISTERS with a FIRST_PSEUDO_REGISTER default;
/// defaults.h now sources it from mt-maxima.h in multi-target host
/// code, so every unit of the build shares one HARD_REG_SET layout.
/// Generator programs keep the native value: they are self-contained
/// and the maxima probe itself compiles in their context.
fn hard_registers_commit() -> CommitPlan {
    let defaults_definition = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p07c23-defaults-max-hard-registers",
            concat!(
                "#ifndef MAX_HARD_REGISTERS\n",
                "#define MAX_HARD_REGISTERS FIRST_PSEUDO_REGISTER\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifndef MAX_HARD_REGISTERS\n",
                "#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE)\n",
                "#include \"mt-maxima.h\"\n",
                "#define MAX_HARD_REGISTERS MT_MAX_HARD_REGISTERS\n",
                "#else\n",
                "#define MAX_HARD_REGISTERS FIRST_PSEUDO_REGISTER\n",
                "#endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let reginfo_global_regs = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p07c23-reginfo-global-regs",
            "char global_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "char global_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    };

    let reginfo_global_regs_decl = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p07c23-reginfo-global-regs-decl",
            "tree global_regs_decl[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "tree global_regs_decl[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    };

    let rtl_global_regs_decl = Edit::Anchored {
        file: "gcc/rtl.h".into(),
        anchor: Anchor::once(
            "p07c23-rtl-global-regs-decl",
            "extern tree GTY(()) global_regs_decl[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "extern tree GTY(()) global_regs_decl[MAX_HARD_REGISTERS];\n"
                .to_string(),
        ),
    };

    let reginfo_init_copy = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p07c23-reginfo-init-copy",
            concat!(
                "  /* Sanity check: make sure the target macros \
                 FIXED_REGISTERS and\n",
                "     CALL_USED_REGISTERS had the right number of \
                 initializers.  */\n",
                "  gcc_assert (sizeof fixed_regs == sizeof \
                 initial_fixed_regs);\n",
                "  gcc_assert (sizeof call_used_regs == sizeof \
                 initial_call_used_regs);\n",
                "#ifdef REG_ALLOC_ORDER\n",
                "  gcc_assert (sizeof reg_alloc_order == sizeof \
                 initial_reg_alloc_order);\n",
                "#endif\n",
                "  gcc_assert (sizeof reg_names == sizeof \
                 initial_reg_names);\n",
                "\n",
                "  memcpy (fixed_regs, initial_fixed_regs, sizeof \
                 fixed_regs);\n",
                "  memcpy (call_used_regs, initial_call_used_regs, \
                 sizeof call_used_regs);\n",
                "#ifdef REG_ALLOC_ORDER\n",
                "  memcpy (reg_alloc_order, initial_reg_alloc_order, \
                 sizeof reg_alloc_order);\n",
                "#endif\n",
                "  memcpy (reg_names, initial_reg_names, sizeof \
                 reg_names);\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/p07-reginfo-init-copy.cc"
            )
            .to_string(),
        ),
    };

    let reginfo_saved_arrays = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p07c23-reginfo-saved-arrays",
            concat!(
                "static char saved_fixed_regs\
                 [FIRST_PSEUDO_REGISTER];\n",
                "static char saved_call_used_regs\
                 [FIRST_PSEUDO_REGISTER];\n",
                "static const char *saved_reg_names\
                 [FIRST_PSEUDO_REGISTER];\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static char saved_fixed_regs[MAX_HARD_REGISTERS];\n",
                "static char saved_call_used_regs\
                 [MAX_HARD_REGISTERS];\n",
                "static const char *saved_reg_names\
                 [MAX_HARD_REGISTERS];\n",
            )
            .to_string(),
        ),
    };

    let generated_files_maxima = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c23-generated-files-maxima",
            "generated_files += mt-options-pad.h\n",
        ),
        operation: Operation::Replace(
            "generated_files += mt-options-pad.h mt-maxima.h\n"
                .to_string(),
        ),
    };

    let target_code_maxima = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c23-target-code-maxima",
            "  mt-%/insn-modes.h mt-%/insn-modes-inline.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt-%/insn-modes.h mt-%/insn-modes-inline.h \
                 mt-maxima.h \\\n",
                "  $(TM_H)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            defaults_definition,
            reginfo_global_regs,
            reginfo_global_regs_decl,
            reginfo_init_copy,
            reginfo_saved_arrays,
            rtl_global_regs_decl,
            generated_files_maxima,
            target_code_maxima,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("generated_files"),
                "Add mt-maxima.h in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_target_code_prerequisites"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                Some("MAX_HARD_REGISTERS"),
                "Take the multi-target superset from mt-maxima.h in \
                 host code.",
            ),
            LogEntry::new(
                "gcc/reginfo.cc",
                Some("global_regs, global_regs_decl"),
                "Size the definitions like their declarations.",
            ),
            LogEntry::new(
                "gcc/reginfo.cc",
                Some("init_reg_sets"),
                "Check the initializers against \
                 FIRST_PSEUDO_REGISTER and copy their own entries.",
            ),
            LogEntry::new(
                "gcc/reginfo.cc",
                Some(
                    "saved_fixed_regs, saved_call_used_regs, \
                     saved_reg_names",
                ),
                "Size like the arrays they shadow.",
            ),
            LogEntry::new(
                "gcc/rtl.h",
                Some("global_regs_decl"),
                "Size the declaration from MAX_HARD_REGISTERS.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/23-hard-registers".into(),
        title: "Size the hard register sets for every enabled target"
            .into(),
        body: vec![
            "HARD_REG_SET's very type follows the register count: a \
             target with few registers stores the set in one scalar, \
             and the sets thread through shared entry points — the \
             m68k blob calls peephole and cost routines whose \
             signatures carry the primary's set type. \
             MAX_HARD_REGISTERS, which already sizes HARD_REG_SET and \
             target_hard_regs with a FIRST_PSEUDO_REGISTER default, \
             now takes the superset the maxima header records \
             whenever multi-target host code compiles, so every unit \
             of the build shares one layout; the entries past the \
             active target's own count stay zero, and iteration \
             bounds remain FIRST_PSEUDO_REGISTER. The primary's \
             layout is unchanged by construction whenever it is the \
             largest target, and single-target builds never read the \
             maxima header. The two per-register globals whose \
             definitions spelled FIRST_PSEUDO_REGISTER now size \
             themselves like their declarations, which expands to the \
             same array in a single-target build; and init_reg_sets \
             checks the FIXED_REGISTERS-family initializers against \
             FIRST_PSEUDO_REGISTER — the check they always made — and \
             copies exactly the initializers' entries."
                .to_string(),
            "Generator programs keep the native value: each is \
             self-contained — gencondmd links its own stubs — and the \
             maxima probe itself compiles in the generator context, \
             which is what lets it measure the native values the \
             superset is made of."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "there should be exactly one space between function \
             name and parenthesis"
                .into(),
        ],
    }
}

/// Commit 24: apply_pass_by_reference_rules takes the opaque
/// cumulative_args_t. Core never reads through the CUMULATIVE_ARGS
/// pointer — it repacks it for the hook — but the raw type in the
/// signature mangles per port, so a secondary blob's calls could not
/// reach the shared definition. A standalone cleanup on its own
/// merits; the four callers adjust, and rs6000's simplifies.
fn pass_by_reference_commit() -> CommitPlan {
    let new_header = Edit::NewFile {
        path: "gcc/cumulative-args.h".into(),
        contents: include_str!("../../templates/gcc/cumulative-args.h")
            .to_string(),
    };

    let target_header_split = Edit::Anchored {
        file: "gcc/target.h".into(),
        anchor: Anchor::once(
            "p07c24-target-h-split",
            concat!(
                "#if CHECKING_P\n",
                "\n",
                "struct cumulative_args_t { void *magic; void *p; };\n",
                "\n",
                "#else /* !CHECKING_P */\n",
                "\n",
                "/* When using a GCC build compiler, we could use\n",
                "   __attribute__((transparent_union)) to get \
                 cumulative_args_t function\n",
                "   arguments passed like scalars where the ABI would \
                 mandate a less\n",
                "   efficient way of argument passing otherwise.  \
                 However, that would come\n",
                "   at the cost of less type-safe !CHECKING_P \
                 compilation.  */\n",
                "\n",
                "union cumulative_args_t { void *p; };\n",
                "\n",
                "#endif /* !CHECKING_P */\n",
            ),
        ),
        operation: Operation::Replace(
            "#include \"cumulative-args.h\"\n".to_string(),
        ),
    };

    let calls_header_include = Edit::Anchored {
        file: "gcc/calls.h".into(),
        anchor: Anchor::once(
            "p07c24-calls-h-include",
            concat!("#ifndef GCC_CALLS_H\n", "#define GCC_CALLS_H\n"),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifndef GCC_CALLS_H\n",
                "#define GCC_CALLS_H\n",
                "\n",
                "#include \"cumulative-args.h\"\n",
            )
            .to_string(),
        ),
    };

    let makefile_target_h = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p07c24-makefile-target-h",
            "TARGET_H = $(TM_H) target.h $(TARGET_DEF) insn-modes.h \
             insn-codes.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "TARGET_H = $(TM_H) target.h cumulative-args.h \
                 $(TARGET_DEF) \\\n",
                "\tinsn-modes.h insn-codes.h\n",
            )
            .to_string(),
        ),
    };

    let calls_header = Edit::Anchored {
        file: "gcc/calls.h".into(),
        anchor: Anchor::once(
            "p07c24-calls-h",
            concat!(
                "extern bool apply_pass_by_reference_rules \
                 (CUMULATIVE_ARGS *,\n",
                "\t\t\t\t\t   function_arg_info &);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "extern bool apply_pass_by_reference_rules \
                 (cumulative_args_t,\n",
                "\t\t\t\t\t   function_arg_info &);\n",
            )
            .to_string(),
        ),
    };

    let calls_definition = Edit::Anchored {
        file: "gcc/calls.cc".into(),
        anchor: Anchor::once(
            "p07c24-calls-cc",
            concat!(
                "bool\n",
                "apply_pass_by_reference_rules (CUMULATIVE_ARGS *ca, \
                 function_arg_info &arg)\n",
                "{\n",
                "  if (pass_by_reference (ca, arg))\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "bool\n",
                "apply_pass_by_reference_rules (cumulative_args_t ca,\n",
                "\t\t\t       function_arg_info &arg)\n",
                "{\n",
                "  if (pass_by_reference (get_cumulative_args (ca), \
                 arg))\n",
            )
            .to_string(),
        ),
    };

    let caller_function = Edit::Anchored {
        file: "gcc/function.cc".into(),
        anchor: Anchor::once(
            "p07c24-caller-function",
            "  if (apply_pass_by_reference_rules \
             (&all->args_so_far_v, data->arg))\n",
        ),
        operation: Operation::Replace(
            "  if (apply_pass_by_reference_rules (all->args_so_far, \
             data->arg))\n"
                .to_string(),
        ),
    };

    let caller_var_tracking = Edit::Anchored {
        file: "gcc/var-tracking.cc".into(),
        anchor: Anchor::once(
            "p07c24-caller-var-tracking",
            "\t    apply_pass_by_reference_rules (&args_so_far_v, \
             arg);\n",
        ),
        operation: Operation::Replace(
            "\t    apply_pass_by_reference_rules (args_so_far, arg);\n"
                .to_string(),
        ),
    };

    let caller_aarch64 = Edit::Anchored {
        file: "gcc/config/aarch64/aarch64.cc".into(),
        anchor: Anchor::once(
            "p07c24-caller-aarch64",
            "      apply_pass_by_reference_rules (&args_so_far_v, \
             arg);\n",
        ),
        operation: Operation::Replace(
            concat!(
                "      apply_pass_by_reference_rules\n",
                "\t(pack_cumulative_args (&args_so_far_v), arg);\n",
            )
            .to_string(),
        ),
    };

    let caller_c6x = Edit::Anchored {
        file: "gcc/config/c6x/c6x.cc".into(),
        anchor: Anchor::once(
            "p07c24-caller-c6x",
            "      apply_pass_by_reference_rules (&cum_v, arg);\n\n",
        ),
        operation: Operation::Replace(
            concat!(
                "      apply_pass_by_reference_rules\n",
                "\t(pack_cumulative_args (&cum_v), arg);\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let caller_s390 = Edit::Anchored {
        file: "gcc/config/s390/s390.cc".into(),
        anchor: Anchor::once(
            "p07c24-caller-s390",
            concat!(
                "      apply_pass_by_reference_rules (&cum_v, arg);\n",
                "\n",
                "      parm_rtx = s390_function_arg (cum, arg);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      apply_pass_by_reference_rules\n",
                "\t(pack_cumulative_args (&cum_v), arg);\n",
                "\n",
                "      parm_rtx = s390_function_arg (cum, arg);\n",
            )
            .to_string(),
        ),
    };

    let caller_rs6000 = Edit::Anchored {
        file: "gcc/config/rs6000/rs6000-call.cc".into(),
        anchor: Anchor::once(
            "p07c24-caller-rs6000",
            "  apply_pass_by_reference_rules (get_cumulative_args \
             (args_so_far), arg);\n",
        ),
        operation: Operation::Replace(
            "  apply_pass_by_reference_rules (args_so_far, arg);\n"
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            new_header,
            target_header_split,
            calls_header_include,
            makefile_target_h,
            calls_header,
            calls_definition,
            caller_function,
            caller_var_tracking,
            caller_aarch64,
            caller_c6x,
            caller_s390,
            caller_rs6000,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("TARGET_H"),
                "Add cumulative-args.h.",
            ),
            LogEntry::new(
                "gcc/calls.cc",
                Some("apply_pass_by_reference_rules"),
                "Take the opaque cumulative_args_t.",
            ),
            LogEntry::new(
                "gcc/calls.h",
                Some("apply_pass_by_reference_rules"),
                "Likewise; include the new header.",
            ),
            LogEntry::new(
                "gcc/config/aarch64/aarch64.cc",
                None,
                "Adjust the caller.",
            ),
            LogEntry::new("gcc/config/c6x/c6x.cc", None, "Likewise."),
            LogEntry::new(
                "gcc/config/rs6000/rs6000-call.cc",
                None,
                "Likewise; drop the now-redundant unwrapping.",
            ),
            LogEntry::new("gcc/config/s390/s390.cc", None, "Likewise."),
            LogEntry::new(
                "gcc/function.cc",
                None,
                "Adjust the caller; the packed cursor is at hand.",
            ),
            LogEntry::new("gcc/var-tracking.cc", None, "Likewise."),
            LogEntry::new(
                "gcc/cumulative-args.h",
                None,
                "New file; cumulative_args_t moves here from \
                 target.h.",
            ),
            LogEntry::new(
                "gcc/target.h",
                Some("cumulative_args_t"),
                "Move to cumulative-args.h and include it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/24-pass-by-reference".into(),
        title: "Pass cumulative_args_t to apply_pass_by_reference_rules"
            .into(),
        body: vec![
            "apply_pass_by_reference_rules never reads through the \
             CUMULATIVE_ARGS pointer: it hands it back to the \
             pass_by_reference hook, which takes the opaque \
             cumulative_args_t precisely so that one core signature \
             serves every port's argument-cursor type. Taking the \
             opaque type in this entry point too removes the one raw \
             CUMULATIVE_ARGS left in a shared signature its callers \
             link against — in a multi-target compiler the raw type \
             names the primary's structure, and a secondary backend's \
             calls could not reach the shared definition. The four \
             port callers wrap their cursors with \
             pack_cumulative_args; the core callers and rs6000's \
             already held the opaque value at hand and simply pass \
             it. cumulative_args_t itself moves into a \
             small header of its own, since calls.h now needs it and \
             several of its includers see calls.h before target.h."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "dot, space, space, end of comment".into(),
            "there should be exactly one space between function \
             name and parenthesis"
                .into(),
        ],
    }
}

/// Commit 25: immed_double_const compiles into multi-target builds.
/// The entry point exists only when the configured target lacks wide
/// integer support; in a multi-target build the primary has it while
/// a secondary may not, so the secondary's blob referenced a function
/// the build never compiled.
fn double_const_commit() -> CommitPlan {
    let emit_rtl_guard = Edit::Anchored {
        file: "gcc/emit-rtl.cc".into(),
        anchor: Anchor::once(
            "p07c25-emit-rtl-guard",
            concat!(
                "#if TARGET_SUPPORTS_WIDE_INT == 0\n",
                "/* Return a CONST_DOUBLE or CONST_INT for a value \
                 specified as a pair\n",
                "   of ints: I0 is the low-order word and I1 is the \
                 high-order word.\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if TARGET_SUPPORTS_WIDE_INT == 0 || \
                 ENABLE_MULTI_TARGET\n",
                "/* Return a CONST_DOUBLE or CONST_INT for a value \
                 specified as a pair\n",
                "   of ints: I0 is the low-order word and I1 is the \
                 high-order word.\n",
            )
            .to_string(),
        ),
    };

    let rtl_header_guard = Edit::Anchored {
        file: "gcc/rtl.h".into(),
        anchor: Anchor::once(
            "p07c25-rtl-h-guard",
            concat!(
                "#if TARGET_SUPPORTS_WIDE_INT == 0\n",
                "extern rtx immed_double_const (HOST_WIDE_INT, \
                 HOST_WIDE_INT,\n",
                "\t\t\t       machine_mode);\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if TARGET_SUPPORTS_WIDE_INT == 0 || \
                 ENABLE_MULTI_TARGET\n",
                "extern rtx immed_double_const (HOST_WIDE_INT, \
                 HOST_WIDE_INT,\n",
                "\t\t\t       machine_mode);\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![emit_rtl_guard, rtl_header_guard],
        log: vec![
            LogEntry::new(
                "gcc/emit-rtl.cc",
                Some("immed_double_const"),
                "Also compile it into multi-target builds.",
            ),
            LogEntry::new(
                "gcc/rtl.h",
                Some("immed_double_const"),
                "Likewise declare it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p07-mt-build/25-double-const".into(),
        title: "Compile immed_double_const into multi-target builds"
            .into(),
        body: vec![
            "immed_double_const exists only when the configured \
             target lacks wide integer support, but in a multi-target \
             build one target's generated code can call it while the \
             primary supports wide integers and the build never \
             compiles it. Compile and declare it in multi-target \
             builds regardless; a single-target build is unchanged. \
             The runtime side of the divergence — core paths that \
             test TARGET_SUPPORTS_WIDE_INT compile against the \
             primary's value — is recorded for the activation phase, \
             which converts the test into a per-target predicate \
             before a no-wide-int secondary can run."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
