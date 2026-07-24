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
        Ok(vec![
            descriptor_surface_commit(),
            selection_commit(),
            option_tables_commit(),
            targetm_commit(),
            adjust_units_commit(),
        ])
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

/// Commit 3: the option machinery becomes installable. opts.h routes
/// the shared table names — cl_options, the enum tables, the
/// name-order permutation, global_options_init and the generated
/// handlers — through active-target pointers in multi-target builds;
/// the generated options.cc defines the pointers at its own tables,
/// so every program linking a table starts on the primary's with no
/// initialization-order concerns; activation repoints them all.
fn option_tables_commit() -> CommitPlan {
    let opts_header = Edit::Anchored {
        file: "gcc/opts.h".into(),
        anchor: Anchor::once(
            "p08c3-opts-header",
            concat!(
                "extern const char *\n",
                "maybe_prepend_dump_dir_name (const gcc_options \
                 &opts);\n",
                "\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "extern const char *\n",
                "maybe_prepend_dump_dir_name (const gcc_options \
                 &opts);\n",
            )
            .to_string()
                + include_str!(
                    "../../templates/gcc/snippets/\
                     p08-opts-active-tables.h"
                ),
        ),
    };

    let optc_owner_marker = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p08c3-optc-owner-marker",
            concat!(
                "print \"/* This file is auto-generated by \
                 optc-gen.awk.  */\"\n",
                "print \"\"\n",
                "mt_print_renames()\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "print \"/* This file is auto-generated by \
                 optc-gen.awk.  */\"\n",
                "print \"\"\n",
                "if (have_target_block) {\n",
                "\tprint \"/* This unit owns option tables; see \
                 opts.h.  */\"\n",
                "\tprint \"#define MT_OWN_OPTION_TABLES 1\"\n",
                "\tprint \"\"\n",
                "}\n",
                "mt_print_renames()\n",
            )
            .to_string(),
        ),
    };

    let optc_active_pointers = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p08c3-optc-active-pointers",
            concat!(
                "\tfor (i = 0; i < n_unique; i++)\n",
                "\t\tprint \"  \" name_order[i] \",\\t/* \" \
                 unique_opts[name_order[i]] \" */\"\n",
                "\tprint \"};\"\n",
                "\tprint \"#endif\"\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-optc-active-pointers.awk"
            )
            .to_string(),
        ),
    };

    let opts_call_site = Edit::Anchored {
        file: "gcc/opts.cc".into(),
        anchor: Anchor::once(
            "p08c3-opts-call-site",
            concat!(
                "  common_handle_option_auto (opts, opts_set, decoded, \
                 lang_mask, kind,\n",
                "                             loc, handlers, dc);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_common_handle_option_auto (opts, opts_set, \
                 decoded, lang_mask,\n",
                "\t\t\t\tkind, loc, handlers, dc);\n",
            )
            .to_string(),
        ),
    };

    let c_opts_call_site = Edit::Anchored {
        file: "gcc/c-family/c-opts.cc".into(),
        anchor: Anchor::once(
            "p08c3-c-opts-call-site",
            "  cpp_handle_option_auto (&global_options, scode, \
             cpp_opts);\n",
        ),
        operation: Operation::Replace(
            "  mt_cpp_handle_option_auto (&global_options, scode, \
             cpp_opts);\n"
                .to_string(),
        ),
    };

    let c_opts_init_call_site = Edit::Anchored {
        file: "gcc/c-family/c-opts.cc".into(),
        anchor: Anchor::once(
            "p08c3-c-opts-init-call-site",
            "  init_global_opts_from_cpp (&global_options, \
             cpp_get_options (parse_in));\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_init_global_opts_from_cpp (&global_options,\n",
                "\t\t\t\tcpp_get_options (parse_in));\n",
            )
            .to_string(),
        ),
    };

    let descriptor_own_tables = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c3-descriptor-own-tables",
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"opts.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target-backend.h\"\n",
                "/* The descriptor binds one target's own tables by \
                 their real\n",
                "   names; see opts.h.  */\n",
                "#define MT_OWN_OPTION_TABLES 1\n",
                "#include \"opts.h\"\n",
            )
            .to_string(),
        ),
    };

    let registry_own_tables = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c3-registry-own-tables",
            concat!(
                "#include \"config.h\"\n",
                "#include \"system.h\"\n",
                "#include \"coretypes.h\"\n",
                "#include \"diagnostic-core.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"config.h\"\n",
                "#include \"system.h\"\n",
                "#include \"coretypes.h\"\n",
                "#include \"diagnostic-core.h\"\n",
                "/* This unit repoints the active option tables; see \
                 opts.h.  */\n",
                "#define MT_OWN_OPTION_TABLES 1\n",
                "#include \"opts.h\"\n",
            )
            .to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c3-registry-install",
            concat!(
                "/* Make the backend built for BY_TRIPLE the one the \
                 compiler\n",
                "   addresses.  Runs before option decoding, so the \
                 diagnostics\n",
                "   machinery is up but nothing target-dependent has \
                 been read.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p08-registry-install.cc"
            )
            .to_string()
                + "\n",
        ),
    };

    let registry_use_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c3-registry-use-install",
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "      this_target_backend = backend;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "      install_target_backend (backend);\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            opts_header,
            optc_owner_marker,
            optc_active_pointers,
            opts_call_site,
            c_opts_call_site,
            c_opts_init_call_site,
            descriptor_own_tables,
            registry_own_tables,
            registry_install,
            registry_use_install,
        ],
        log: vec![
            LogEntry::new(
                "gcc/optc-gen.awk",
                None,
                "Mark the generated unit a table owner and define the \
                 active pointers at its tables.",
            ),
            LogEntry::new(
                "gcc/c-family/c-opts.cc",
                None,
                "Call the generated handlers through their \
                 active-target names.",
            ),
            LogEntry::new(
                "gcc/opts.cc",
                None,
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/opts.h",
                None,
                "Declare the active target's option machinery and \
                 route the shared names through it in multi-target \
                 builds.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "The descriptor is a table owner.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("install_target_backend"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("activate_target_backend"),
                "Use it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/3-option-tables".into(),
        title: "Make the option machinery installable".into(),
        body: vec![
            "Everything that reads an option table reads the shared \
             names — cl_options and its count, the enumeration \
             tables, the name-order permutation, the built-in \
             defaults image global_options_init, and the generated \
             handlers — and a multi-target compiler must hand every \
             one of them over when a backend is activated. opts.h now \
             routes those names through active-target pointers in \
             multi-target builds, the same macro pattern the \
             generated headers use for the backend entry points; the \
             owners of real tables — the generated options.cc units \
             and the registry that repoints — opt out with \
             MT_OWN_OPTION_TABLES. The generated handlers route \
             differently: their three callers name mt_-prefixed \
             call-throughs, since rewriting the shared names would \
             corrupt their declarations wherever opts.h precedes the \
             generated options.h."
                .to_string(),
            "The pointers are defined by the shared options.cc \
             itself, initialized at its own tables: every program \
             that links an option table, the driver included, \
             therefore starts on the primary's tables with no \
             initialization-order concerns, and programs that never \
             activate anything never notice. Activation installs the \
             selected backend's machinery through the descriptor \
             before anything reads a table; the shared, padded \
             gcc_options then receives the decoded state, common \
             members at the offsets every target shares and target \
             members at the active target's own. The degenerate \
             selection of the primary now exercises the full \
             installation path and reproduces the uninstalled \
             behavior exactly; secondary selection stays fenced until \
             the remaining vectors — targetm above all — can be \
             switched with the same motion."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "dot, space, space, end of comment".into(),
        ],
    }
}

/// Commit 4: the hook vectors become switchable. target.h routes host
/// code's targetm through an active-backend pointer in multi-target
/// builds; target-def.h names the primary's vector mt_targetm at its
/// defining unit; the common vector pair mirrors both moves; and the
/// descriptors bind the real vector objects on every path, never the
/// switchable pointer. Secondary contexts are marked by a new
/// MT_TARGETM_RENAMED define in their tm.h.
fn targetm_commit() -> CommitPlan {
    let target_header = Edit::Anchored {
        file: "gcc/target.h".into(),
        anchor: Anchor::once(
            "p08c4-target-header",
            "extern struct gcc_target targetm;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "extern struct gcc_target targetm;\n",
                "\n",
                "#if ENABLE_MULTI_TARGET && !defined (targetm)\n",
                "/* Host code addresses the active backend's hook \
                 vector; activation\n",
                "   repoints this.  Code compiled in a secondary \
                 target's context\n",
                "   carries its own rename of the token, and the \
                 primary port's\n",
                "   defining unit redirects it through \
                 target-def.h.  */\n",
                "extern struct gcc_target *mt_targetm_pnt;\n",
                "#define targetm (*mt_targetm_pnt)\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let target_def_redirect = Edit::Anchored {
        file: "gcc/target-def.h".into(),
        anchor: Anchor::once(
            "p08c4-target-def-redirect",
            "#include \"insn-target-def.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"insn-target-def.h\"\n",
                "\n",
                "#if ENABLE_MULTI_TARGET && !defined \
                 (MT_TARGETM_RENAMED)\n",
                "/* The port's unchanged definition below this header \
                 becomes the\n",
                "   primary vector's real name; host code reaches it \
                 through the\n",
                "   active-backend pointer.  A secondary target's \
                 context carries\n",
                "   its own rename instead.  */\n",
                "#undef targetm\n",
                "#define targetm mt_targetm\n",
                "extern struct gcc_target targetm;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let common_target_header = Edit::Anchored {
        file: "gcc/common/common-target.h".into(),
        anchor: Anchor::once(
            "p08c4-common-target-header",
            "extern struct gcc_targetm_common targetm_common;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "extern struct gcc_targetm_common targetm_common;\n",
                "\n",
                "#if ENABLE_MULTI_TARGET && !defined \
                 (targetm_common)\n",
                "/* As with targetm: host code addresses the active \
                 backend's\n",
                "   common vector through a pointer activation \
                 repoints.  */\n",
                "extern const struct gcc_targetm_common \
                 *mt_targetm_common_pnt;\n",
                "#define targetm_common (*mt_targetm_common_pnt)\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let common_target_def_redirect = Edit::Anchored {
        file: "gcc/common/common-target-def.h".into(),
        anchor: Anchor::once(
            "p08c4-common-target-def-redirect",
            "#include \"common/common-targhooks.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"common/common-targhooks.h\"\n",
                "\n",
                "#if ENABLE_MULTI_TARGET && !defined \
                 (MT_TARGETM_RENAMED)\n",
                "#undef targetm_common\n",
                "#define targetm_common mt_targetm_common\n",
                "extern struct gcc_targetm_common targetm_common;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let tm_renamed_marker = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c4-tm-renamed-marker",
            concat!(
                "\t    mt_rename_defines=\"$$mt_rename_defines \\\n",
                "\t      $$mt_name=mt_$*_$$mt_name\"; \\\n",
                "\t  done; \\\n",
                "\tfi; \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t    mt_rename_defines=\"$$mt_rename_defines \\\n",
                "\t      $$mt_name=mt_$*_$$mt_name\"; \\\n",
                "\t  done; \\\n",
                "\t  mt_rename_defines=\"$$mt_rename_defines \
                 MT_TARGETM_RENAMED=1\"; \\\n",
                "\tfi; \\\n",
            )
            .to_string(),
        ),
    };

    let tm_header_makefile_dep = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c4-tm-header-makefile-dep",
            concat!(
                "$(multi_target_tags:%=mt-%/cs-tm.h): mt-%/cs-tm.h: \
                 mt-config-%.sh \\\n",
                "  $(srcdir)/mkconfig.sh mt-%/stamp-directory\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "$(multi_target_tags:%=mt-%/cs-tm.h): mt-%/cs-tm.h: \
                 mt-config-%.sh \\\n",
                "  $(srcdir)/mkconfig.sh mt-%/stamp-directory \
                 Makefile\n",
            )
            .to_string(),
        ),
    };

    let target_code_shared_headers = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c4-target-code-shared-headers",
            concat!(
                "  mt-%/insn-modes.h mt-%/insn-modes-inline.h \
                 mt-maxima.h \\\n",
                "  $(TM_H)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  mt-%/insn-modes.h mt-%/insn-modes-inline.h \
                 mt-maxima.h \\\n",
                "  $(TM_H) $(TARGET_H) common/common-target.h opts.h\n",
            )
            .to_string(),
        ),
    };

    let registry_pointer = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c4-registry-pointer",
            concat!(
                "const struct target_backend *this_target_backend\n",
                "  = &default_target_backend;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "const struct target_backend *this_target_backend\n",
                "  = &default_target_backend;\n",
                "\n",
                "/* Host code reaches the active hook vector here; \
                 see target.h.\n",
                "   The primary's vector carries the name \
                 target-def.h gives it.  */\n",
                "extern struct gcc_target mt_targetm;\n",
                "struct gcc_target *mt_targetm_pnt = &mt_targetm;\n",
            )
            .to_string(),
        ),
    };

    let registry_install_vectors = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c4-registry-install-vectors",
            concat!(
                "  this_target_backend = backend;\n",
                "\n",
                "  mt_active_cl_options = backend->x_cl_options;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  this_target_backend = backend;\n",
                "\n",
                "  mt_targetm_pnt = backend->target_vector;\n",
                "  mt_targetm_common_pnt = backend->x_targetm_common;\n",
                "\n",
                "  mt_active_cl_options = backend->x_cl_options;\n",
            )
            .to_string(),
        ),
    };

    let registry_common_include = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c4-registry-common-include",
            concat!(
                "#define MT_OWN_OPTION_TABLES 1\n",
                "#include \"opts.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#define MT_OWN_OPTION_TABLES 1\n",
                "#include \"opts.h\"\n",
                "#include \"common/common-target.h\"\n",
            )
            .to_string(),
        ),
    };

    let optc_common_pointer = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p08c4-optc-common-pointer",
            concat!(
                "\tprint \"void (*mt_active_init_global_opts_from_cpp)\"\n",
                "\tprint \"  (struct gcc_options *, const struct \
                 cpp_options *)\"\n",
                "\tprint \"  = init_global_opts_from_cpp;\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tprint \"void (*mt_active_init_global_opts_from_cpp)\"\n",
                "\tprint \"  (struct gcc_options *, const struct \
                 cpp_options *)\"\n",
                "\tprint \"  = init_global_opts_from_cpp;\"\n",
                "\tprint \"extern struct gcc_targetm_common \
                 mt_targetm_common;\"\n",
                "\tprint \"const struct gcc_targetm_common \
                 *mt_targetm_common_pnt\"\n",
                "\tprint \"  = &mt_targetm_common;\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_vector_refs = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c4-descriptor-vector-refs",
            concat!(
                "/* The per-target mode tables of a multi-target \
                 build; a single-target\n",
                "   build has no use for them.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-descriptor-vector-refs.cc"
            )
            .to_string()
                + "\n",
        ),
    };

    let descriptor_bind_targetm = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c4-descriptor-bind-targetm",
            concat!(
                "  MT_BACKEND_TRIPLE,\n",
                "  &targetm,\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  MT_BACKEND_TRIPLE,\n",
                "  MT_TARGETM_REF,\n",
            )
            .to_string(),
        ),
    };

    let descriptor_bind_common = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c4-descriptor-bind-common",
            concat!(
                "  /* The tm.h renames route targetm_common to the \
                 target's own vector\n",
                "     in a multi-target build, exactly as they route \
                 targetm above.  */\n",
                "  &targetm_common,\n",
            ),
        ),
        operation: Operation::Replace(
            "  MT_TARGETM_COMMON_REF,\n".to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            target_header,
            target_def_redirect,
            common_target_header,
            common_target_def_redirect,
            tm_renamed_marker,
            tm_header_makefile_dep,
            target_code_shared_headers,
            registry_pointer,
            registry_install_vectors,
            registry_common_include,
            optc_common_pointer,
            descriptor_vector_refs,
            descriptor_bind_targetm,
            descriptor_bind_common,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/cs-tm.h"),
                "Mark a secondary target's context with \
                 MT_TARGETM_RENAMED.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_target_code_prerequisites"),
                "Add the routed shared headers.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/cs-tm.h"),
                "Depend on Makefile, exactly as the build's own \
                 cs-tm.h does; the recipe carries configuration.",
            ),
            LogEntry::new(
                "gcc/common/common-target-def.h",
                None,
                "Name the primary's common vector mt_targetm_common \
                 at its defining unit in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/common/common-target.h",
                None,
                "Route host references through the active backend's \
                 common vector pointer.",
            ),
            LogEntry::new(
                "gcc/optc-gen.awk",
                None,
                "Define the common vector pointer at the primary's, \
                 for every program that links the shared tables.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Bind the real vector objects on every path, never \
                 the switchable pointers.",
            ),
            LogEntry::new(
                "gcc/target-def.h",
                None,
                "Name the primary's vector mt_targetm at its defining \
                 unit in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_targetm_pnt"),
                "New pointer, at the primary's vector.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("install_target_backend"),
                "Install both vectors.",
            ),
            LogEntry::new(
                "gcc/target.h",
                None,
                "Route host references through the active backend's \
                 hook vector pointer.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/4-hook-vectors".into(),
        title: "Make the hook vectors switchable".into(),
        body: vec![
            "Host code names targetm everywhere, and a multi-target \
             compiler must hand every one of those references to the \
             active backend. In multi-target builds target.h now \
             routes the token through an active-backend pointer, with \
             two deliberate exceptions marked by their own defines: a \
             secondary target's translation units, whose tm.h renamed \
             the token to the target's own vector — their references \
             stay direct, port code always addresses its own backend \
             — and the primary port's defining unit, where \
             target-def.h renames the vector itself to mt_targetm, so \
             the port's unchanged definition becomes the object the \
             pointer starts at. Ports that mutate their vector at run \
             time keep working: every route ends at the same live \
             object. The common vector pair mirrors both moves, with \
             its starting pointer defined next to the option-table \
             pointers in the shared options.cc, since the driver \
             reads targetm_common but links no registry."
                .to_string(),
            "The descriptors bind the real vector objects on every \
             path — a secondary's through its own renames, the \
             primary's under its target-def.h names — never the \
             switchable pointers, whose static initialization order \
             a descriptor must not depend on. Activation now installs \
             both vectors alongside the option machinery; the \
             degenerate primary selection keeps reproducing the \
             uninstalled behavior exactly, and single-target builds \
             compile every one of these paths away."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 5: each backend carries its runtime mode adjustments.
/// genmodes -a emits only the adjustment functions — symbolic over
/// the mode names, so the output compiles at whatever numbering the
/// including context defines — and each blob compiles its own copy
/// under its own prefix; the descriptor binds it for activation to
/// run after installing the mode value tables.
fn adjust_units_commit() -> CommitPlan {
    let genmodes_flag_variable = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c5-genmodes-flag-variable",
            concat!(
                "  bool gen_header = false, gen_inlines = false, \
                 gen_min = false;\n",
                "  bool gen_dump = false;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  bool gen_header = false, gen_inlines = false, \
                 gen_min = false;\n",
                "  bool gen_dump = false, gen_adjust = false;\n",
            )
            .to_string(),
        ),
    };

    let genmodes_flag_parse = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c5-genmodes-flag-parse",
            concat!(
                "    else if (!strcmp (argv[i], \"-X\"))\n",
                "      gen_dump = true;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "    else if (!strcmp (argv[i], \"-X\"))\n",
                "      gen_dump = true;\n",
                "    else if (!strcmp (argv[i], \"-a\"))\n",
                "      gen_adjust = true;\n",
            )
            .to_string(),
        ),
    };

    let genmodes_usage = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c5-genmodes-usage",
            "\terror (\"usage: %s [-h|-i|-m|-X] \
             [--mt-poly-coeffs=<n>] > file\",\n",
        ),
        operation: Operation::Replace(
            "\terror (\"usage: %s [-h|-i|-m|-X|-a] \
             [--mt-poly-coeffs=<n>] > file\",\n"
                .to_string(),
        ),
    };

    let genmodes_emitter = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c5-genmodes-emitter",
            concat!(
                "  emit_mode_adjustments ();\n",
                "  emit_mode_ibit ();\n",
                "  emit_mode_fbit ();\n",
                "  emit_mode_int_n ();\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  emit_mode_adjustments ();\n",
                "  emit_mode_ibit ();\n",
                "  emit_mode_fbit ();\n",
                "  emit_mode_int_n ();\n",
                "}\n",
                "\n",
                "/* Emit only the runtime adjustments, for a \
                 multi-target build: each\n",
                "   backend compiles its own target's adjustments — \
                 symbolic over the\n",
                "   mode names, so any numbering that defines the \
                 names fits — into\n",
                "   its blob under its own prefix.  */\n",
                "\n",
                "static void\n",
                "emit_insn_modes_adjust_c (void)\n",
                "{\n",
                "  emit_insn_modes_c_header ();\n",
                "  emit_mode_adjustments ();\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let genmodes_dispatch = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c5-genmodes-dispatch",
            concat!(
                "  else if (gen_dump)\n",
                "    emit_mode_dump ();\n",
                "  else\n",
                "    emit_insn_modes_c ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  else if (gen_dump)\n",
                "    emit_mode_dump ();\n",
                "  else if (gen_adjust)\n",
                "    emit_insn_modes_adjust_c ();\n",
                "  else\n",
                "    emit_insn_modes_c ();\n",
            )
            .to_string(),
        ),
    };

    let add_adjust_rules = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c5-makefile-adjust-units",
            concat!(
                ".PHONY: mt-check-poly-coeffs\n",
                "mt-check-poly-coeffs:\n",
                "\t@echo \"mt-check-poly-coeffs: not a multi-target \
                 build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-makefile-adjust-units.txt"
            )
            .to_string(),
        ),
    };

    let backend_objects_adjust = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c5-backend-objects-adjust",
            "\tmt-$(mt_tag)/insn-modes-data.o \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\tmt-$(mt_tag)/insn-modes-data.o \\\n",
                "\tmt-$(mt_tag)/insn-modes-adjust.o \\\n",
            )
            .to_string(),
        ),
    };

    let backend_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c5-backend-field",
            concat!(
                "  /* The target's machine mode value tables at the \
                 union\n",
                "     numbering (mode-tables.h); null outside \
                 multi-target\n",
                "     builds.  */\n",
                "  const struct mode_tables *mode_tables;\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* The target's machine mode value tables at the \
                 union\n",
                "     numbering (mode-tables.h); null outside \
                 multi-target\n",
                "     builds.  */\n",
                "  const struct mode_tables *mode_tables;\n",
                "\n",
                "  /* The target's runtime mode adjustments \
                 (insn-modes.cc, or the\n",
                "     per-target adjust unit of a multi-target \
                 build); activation\n",
                "     runs it after installing the value tables.  */\n",
                "  void (*init_adjust_machine_modes) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_extern = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c5-descriptor-extern",
            concat!(
                "extern void MT_RENAMED (cl_target_option_stream_in)\n",
                "  (struct data_in *, struct bitpack_d *, struct \
                 cl_target_option *);\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "extern void MT_RENAMED (cl_target_option_stream_in)\n",
                "  (struct data_in *, struct bitpack_d *, struct \
                 cl_target_option *);\n",
                "extern void MT_RENAMED (init_adjust_machine_modes) \
                 (void);\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let descriptor_bind = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c5-descriptor-bind",
            concat!("  MT_BACKEND_MODE_TABLES_REF\n", "};\n"),
        ),
        operation: Operation::Replace(
            concat!(
                "  MT_BACKEND_MODE_TABLES_REF,\n",
                "  MT_RENAMED (init_adjust_machine_modes)\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            genmodes_flag_variable,
            genmodes_flag_parse,
            genmodes_usage,
            genmodes_emitter,
            genmodes_dispatch,
            add_adjust_rules,
            backend_objects_adjust,
            backend_field,
            descriptor_extern,
            descriptor_bind,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-check-adjust-units"),
                "New target; emit and compile each enabled target's \
                 adjustments into its blob under its prefix.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_backend_objects"),
                "Link them.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("emit_insn_modes_adjust_c"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("main"),
                "Handle -a.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the adjustments entry point.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Bind it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/5-adjust-units".into(),
        title: "Give each backend its runtime mode adjustments".into(),
        body: vec![
            "The mode value tables a backend descriptor carries are \
             snapshots; the runtime adjustments — x86's long double \
             narrowing under -m96bit-long-double, the float formats \
             several targets pick per option — are code, emitted by \
             genmodes into insn-modes.cc and today compiled for the \
             configured target alone. genmodes now emits them on \
             their own under -a, and each enabled target compiles \
             its own copy into its blob, renamed by its prefix, with \
             the descriptor binding the entry point; activation runs \
             it after installing the target's value tables, exactly \
             where the single-target build runs its own at \
             initialization."
                .to_string(),
            "The emission is deliberately symbolic — every table \
             reference spells the mode's name — so the same output \
             compiles today against the target's native numbering \
             and, when core compilation moves to the union \
             numbering, against that too, without regeneration. The \
             adjustments read the target's own option variables and \
             macros, so the unit compiles in the target's tm \
             context like the rest of the blob."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "there should be no space before a left square bracket"
                .into(),
        ],
    }
}
