// Phase p08: runtime activation. The descriptors bind their complete
// runtime surface, -fmulti-target= selects a backend before option
// decoding, and activate() installs it.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Activation;

impl Phase for Activation {
    fn id(&self) -> &'static str {
        "p08-activate"
    }

    fn title(&self) -> &'static str {
        "Runtime activation"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![descriptor_surface_commit(), selection_commit()])
    }
}

/// Commit 1: each descriptor binds its complete runtime surface — the
/// common vector, the option decode and enum tables with the
/// name-order permutation, the option-state images at the blob's
/// padded layout, the target-independent generated option handlers,
/// and the target's own cl_target_option entry points, which until
/// now bound the shared names and so reached the host's copies from
/// every tag.
fn descriptor_surface_commit() -> CommitPlan {
    let forward_declarations = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c1-forward-declarations",
            concat!(
                "struct output_block;\n",
                "struct bitpack_d;\n",
                "class data_in;\n",
                "struct mode_tables;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "struct output_block;\n",
                "struct bitpack_d;\n",
                "class data_in;\n",
                "struct mode_tables;\n",
                "struct gcc_targetm_common;\n",
                "struct cl_option;\n",
                "struct cl_enum;\n",
                "struct cl_decoded_option;\n",
                "struct cl_option_handlers;\n",
                "struct cpp_options;\n",
                "namespace diagnostics { class context; }\n",
            )
            .to_string(),
        ),
    };

    let runtime_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c1-runtime-fields",
            concat!(
                "  /* Generated cl_target_option entry points \
                 (options-save.cc).  */\n",
                "  struct cl_target_option_ops option_ops;\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p08-backend-runtime-fields.h"
            )
            .to_string(),
        ),
    };

    let descriptor_includes = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c1-descriptor-includes",
            "#include \"target-backend.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"opts.h\"\n",
                "#include \"common/common-target.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_externs = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c1-descriptor-externs",
            concat!(
                "#ifdef MT_BACKEND_PREFIX\n",
                "extern const struct insn_data_d MT_RENAMED \
                 (insn_data)[];\n",
                "extern int MT_RENAMED (recog) (rtx, rtx_insn *, \
                 int *);\n",
                "extern void MT_RENAMED (insn_extract) \
                 (rtx_insn *);\n",
                "extern rtx_insn *MT_RENAMED (split_insns) (rtx, \
                 rtx_insn *);\n",
                "extern rtx_insn *MT_RENAMED (peephole2_insns) (rtx, \
                 rtx_insn *, int *);\n",
                "#endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-descriptor-runtime-externs.cc"
            )
            .to_string(),
        ),
    };

    let descriptor_bindings = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c1-descriptor-bindings",
            concat!(
                "    cl_target_option_save,\n",
                "    cl_target_option_restore,\n",
                "    cl_target_option_print,\n",
                "    cl_target_option_print_diff,\n",
                "    cl_target_option_eq,\n",
                "    cl_target_option_hash,\n",
                "    cl_target_option_stream_out,\n",
                "    cl_target_option_stream_in\n",
                "  },\n",
                "\n",
                "  MT_BACKEND_MODE_TABLES_REF\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-descriptor-runtime-init.cc"
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            forward_declarations,
            runtime_fields,
            descriptor_includes,
            descriptor_externs,
            descriptor_bindings,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the common vector, the option tables and \
                 name-order permutation, the option-state images and \
                 the generated option handlers.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Bind them; bind the target's own renamed \
                 cl_target_option entry points instead of the shared \
                 names.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/1-descriptor-surface".into(),
        title: "Bind each backend descriptor's runtime surface".into(),
        body: vec![
            "Runtime activation installs a backend from its \
             descriptor alone, so the descriptor must carry \
             everything option decoding and option-state handling \
             reach: the common-target vector, the option decode and \
             enumeration tables with the multi-target name-order \
             permutation, the target's option-state images — its \
             built-in defaults above all — at the blob's padded \
             layout, the target-independent generated option \
             handlers, and the target's own cl_target_option entry \
             points. The last of these bound the shared declaration \
             names until now, which reach the host's copies from \
             every tag; the blob's renamed copies are the ones whose \
             layouts match the blob."
                .to_string(),
            "The bindings lean on the two rename layers deliberately: \
             targetm_common routes through the secondary tm.h renames \
             exactly as targetm always has — the descriptor writes \
             the plain name, and the target's context resolves it — \
             while the options.cc and options-save.cc symbols carry \
             the generated units' prologue renames, so the descriptor \
             names them through MT_BACKEND_PREFIX with explicit \
             declarations. Counts bound from another unit's constants \
             make the descriptor dynamically initialized, which is \
             harmless: nothing reads a descriptor before activation. \
             The GTY root tables stay out of the descriptor for now — \
             their per-target aggregation is the activation commit's \
             work, alongside the registration path itself. A \
             single-target descriptor is unchanged in content: every \
             rename collapses to the shared name, and the permutation \
             slot holds null because a single-target table is sorted \
             as a whole."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 2: -fmulti-target= and the pre-decode selection. The
/// option's own tables are per-target, so toplev::main scans argv for
/// the selection before anything reads a table and activates the
/// backend then; the registry's activation entry point validates the
/// triple against the built-in targets — the degenerate selection of
/// the primary completes, a secondary reports itself unimplemented
/// until the installation commit.
fn selection_commit() -> CommitPlan {
    let common_opt = Edit::Anchored {
        file: "gcc/common.opt".into(),
        anchor: Anchor::once(
            "p08c2-common-opt",
            concat!(
                "fmultiflags\n",
                "Common Driver RejectNegative\n",
                "Building block for specs-based multilib-aware \
                 TFLAGS.\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "fmultiflags\n",
                "Common Driver RejectNegative\n",
                "Building block for specs-based multilib-aware \
                 TFLAGS.\n",
                "\n",
                "fmulti-target=\n",
                "Common Joined RejectNegative \
                 Var(flag_multi_target_triple)\n",
                "-fmulti-target=<triple>\tSelect the target backend \
                 of a multi-target compiler.\n",
            )
            .to_string(),
        ),
    };

    let registry_declaration = Edit::Anchored {
        file: "gcc/target-registry.h".into(),
        anchor: Anchor::once(
            "p08c2-registry-declaration",
            concat!(
                "/* Look a backend up by its canonical target \
                 triplet; return null when\n",
                "   the triplet is not built into this compiler.  */\n",
                "extern const struct target_backend \
                 *find_target_backend (const char *);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Look a backend up by its canonical target \
                 triplet; return null when\n",
                "   the triplet is not built into this compiler.  */\n",
                "extern const struct target_backend \
                 *find_target_backend (const char *);\n",
                "\n",
                "/* Make the backend built for a triplet the one the \
                 compiler\n",
                "   addresses; an unknown triplet is a fatal \
                 error.  */\n",
                "extern void activate_target_backend (const char *);\n",
            )
            .to_string(),
        ),
    };

    let registry_definition = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c2-registry-definition",
            concat!(
                "const struct target_backend *\n",
                "find_target_backend (const char *by_triple)\n",
                "{\n",
                "  for (unsigned int index = 0; index < \
                 target_backend_count; index++)\n",
                "    if (strcmp (target_backend_registry[index]\
                 ->triple, by_triple) == 0)\n",
                "      return target_backend_registry[index];\n",
                "  return NULL;\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p08-registry-activate.cc"
            )
            .to_string(),
        ),
    };

    let registry_include = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c2-registry-include",
            concat!(
                "#include \"config.h\"\n",
                "#include \"system.h\"\n",
                "#include \"coretypes.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"config.h\"\n",
                "#include \"system.h\"\n",
                "#include \"coretypes.h\"\n",
                "#include \"diagnostic-core.h\"\n",
            )
            .to_string(),
        ),
    };

    let toplev_include = Edit::Anchored {
        file: "gcc/toplev.cc".into(),
        anchor: Anchor::once(
            "p08c2-toplev-include",
            "#include \"target.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target.h\"\n",
                "#include \"target-registry.h\"\n",
            )
            .to_string(),
        ),
    };

    let toplev_prescan = Edit::Anchored {
        file: "gcc/toplev.cc".into(),
        anchor: Anchor::once(
            "p08c2-toplev-prescan",
            concat!(
                "  /* Initialization of GCC's environment, and \
                 diagnostics.  */\n",
                "  general_init (argv[0], m_init_signals, std::move \
                 (original_argv));\n",
                "\n",
                "  /* One-off initialization of options that does not \
                 need to be\n",
                "     repeated when options are added for particular \
                 functions.  */\n",
                "  init_options_once ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* Initialization of GCC's environment, and \
                 diagnostics.  */\n",
                "  general_init (argv[0], m_init_signals, std::move \
                 (original_argv));\n",
                "\n",
                "#if ENABLE_MULTI_TARGET\n",
                "  /* Select the target backend before anything reads \
                 an option\n",
                "     table: the tables themselves are per-target.  \
                 The last\n",
                "     selection on the command line wins, as it would \
                 if the\n",
                "     decoded options carried the decision.  */\n",
                "  {\n",
                "    const char *mt_triple = NULL;\n",
                "    for (int i = 1; i < argc; i++)\n",
                "      if (startswith (argv[i], \"-fmulti-target=\"))\n",
                "\tmt_triple = argv[i] + strlen \
                 (\"-fmulti-target=\");\n",
                "    if (mt_triple != NULL)\n",
                "      activate_target_backend (mt_triple);\n",
                "  }\n",
                "#endif\n",
                "\n",
                "  /* One-off initialization of options that does not \
                 need to be\n",
                "     repeated when options are added for particular \
                 functions.  */\n",
                "  init_options_once ();\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            common_opt,
            registry_declaration,
            registry_definition,
            registry_include,
            toplev_include,
            toplev_prescan,
        ],
        log: vec![
            LogEntry::new(
                "gcc/common.opt",
                Some("fmulti-target="),
                "New option.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("activate_target_backend"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/target-registry.h",
                Some("activate_target_backend"),
                "Declare it.",
            ),
            LogEntry::new(
                "gcc/toplev.cc",
                Some("toplev::main"),
                "Scan for the selection ahead of option decoding and \
                 activate the backend.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/2-selection".into(),
        title: "Select the target backend before options decode"
            .into(),
        body: vec![
            "-fmulti-target=<triple> names the backend a multi-target \
             compiler addresses for this invocation. The option \
             cannot wait for option decoding, because the decode \
             tables are themselves part of what activation installs; \
             toplev::main therefore scans the expanded command line \
             for the selection right after diagnostics come up, and \
             activates the backend before anything reads an option \
             table. The last selection wins, exactly as it would if \
             the decoded options carried the decision, and the option \
             still decodes normally afterwards into its own variable. \
             Selecting a target that is not built in is a fatal error \
             that names the built-in targets."
                .to_string(),
            "Activation itself is staged: selecting the primary — the \
             degenerate self-mode case — completes, since the primary \
             is what the compiler already addresses before any \
             selection; selecting a secondary reports itself \
             unimplemented until the following commit installs the \
             descriptor's surface. invoke.texi documents the option \
             when the behavior is complete at the end of the phase."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![
            "optionlist",
            "options.h",
            "options.cc",
            "options-save.cc",
            "options-urls.cc",
        ],
        style_allowances: vec![],
    }
}
