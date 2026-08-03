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

    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            descriptor_surface_commit(),
            selection_commit(),
            option_tables_commit(),
            targetm_commit(),
            adjust_units_commit(),
            mode_const_commit(),
            union_swap_commit(),
            install_surface_commit(),
            register_constants_commit(),
            register_tables_commit(),
            machine_thunk_commit(),
            fence_lift_commit(),
            option_sentinel_commit(),
            absent_mode_guards_commit(),
            insn_data_rename_commit(),
            target_scalars_commit(),
            word_size_flip_commit(),
            c_family_backend_commit(config),
            override_abi_format_commit(),
            init_expanders_commit(),
            option_entry_points_rename_commit(),
            adjust_reg_alloc_order_commit(),
            init_sched_attrs_null_commit(),
            stack_boundary_flip_commit(),
            max_stack_alignment_flip_commit(),
            pointer_regnum_flip_commit(),
            bool_attr_getters_null_commit(),
            eliminable_regs_commit(),
            cumulative_args_pad_commit(),
            initial_elimination_offset_commit(),
            constraint_ops_commit(),
            pmode_flip_commit(),
            addressing_classes_commit(),
            cumulative_args_init_commit(),
            generator_union_modes_commit(),
            move_cost_flip_commit(),
            asm_directive_scalars_commit(),
            class_enumerator_scalars_commit(),
            dwarf_regmap_scalars_commit(),
            function_value_macros_commit(),
            frame_offset_ops_commit(),
            mode_switching_capture_commit(),
            reload_eliminations_commit(),
            epilogue_uses_capture_commit(),
            stack_regs_gate_commit(),
            function_label_capture_commit(),
            print_operand_macros_commit(),
            asm_prefix_scalars_commit(),
            endianness_scalars_commit(),
            reload_class_macros_commit(),
            add_clobbers_routing_commit(),
            target_pass_gating_commit(),
            latency_pointer_shape_commit(),
            max_supported_alignment_commit(),
            constant_address_capture_commit(),
            function_cse_scalar_commit(),
            sign_compare_masks_commit(),
            sign_compare_masks_two_commit(),
            sign_compare_sites_commit(),
            ctor_section_defaults_commit(),
            iterator_comdat_commit(),
            cumulative_magic_commit(),
            register_filter_layout_commit(),
            target_library_guard_commit(),
            pic_offset_table_capture_commit(),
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

    let opth_init_declaration = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p08-opth-init-declaration",
            concat!(
                "print \"extern struct gcc_options \
                 global_options;\"\n",
                "print \"extern const struct gcc_options \
                 global_options_init;\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "print \"extern struct gcc_options \
                 global_options;\"\n",
                "# opts.h routes global_options_init through the \
                 active target's\n",
                "# pointer in a multi-target build; a declaration \
                 must not expand\n",
                "# the routing macro.  A table owner's rename macro \
                 must expand:\n",
                "# the declaration gives the owner's const \
                 definition external\n",
                "# linkage.\n",
                "if (have_target_block)\n",
                "\tprint \"#if !defined (global_options_init) || \
                 defined (MT_OWN_OPTION_TABLES)\"\n",
                "print \"extern const struct gcc_options \
                 global_options_init;\"\n",
                "if (have_target_block)\n",
                "\tprint \"#endif\"\n",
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
            opth_init_declaration,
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
                "gcc/opth-gen.awk",
                None,
                "Guard the global_options_init declaration against \
                 the multi-target routing macro.",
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

/// Commit 6: every mode table becomes installable. Seven tables were
/// unconditionally const — genmodes and machmode.h grow const
/// qualifier macros for them, spelled const in single-target builds
/// so nothing changes, and the union header of a multi-target build
/// now spells every qualifier empty, since activation installs the
/// active target's values into all of them.
fn mode_const_commit() -> CommitPlan {
    let genmodes_new_macros = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-genmodes-new-macros",
            concat!(
                "  printf (\"#define CONST_MODE_IBIT%s\\n\", adj_ibit \
                 ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_FBIT%s\\n\", adj_fbit \
                 ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_MASK%s\\n\", \
                 adj_nunits ? \"\" : \" const\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"#define CONST_MODE_IBIT%s\\n\", adj_ibit \
                 ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_FBIT%s\\n\", adj_fbit \
                 ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_MASK%s\\n\", \
                 adj_nunits ? \"\" : \" const\");\n",
                "  /* No target adjusts these at run time; a \
                 multi-target build's\n",
                "     union header spells them empty, because \
                 activation installs\n",
                "     the active target's values.  */\n",
                "  printf (\"#define CONST_MODE_WIDER const\\n\");\n",
                "  printf (\"#define CONST_MODE_INNER const\\n\");\n",
                "  printf (\"#define CONST_MODE_UNIT_PRECISION \
                 const\\n\");\n",
                "  printf (\"#define CONST_MODE_COMPLEX const\\n\");\n",
                "  printf (\"#define CONST_MODE_NARROWEST const\\n\");\n",
            )
            .to_string(),
        ),
    };

    let genmodes_qual_decl = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-genmodes-qual-decl",
            concat!(
                "#define print_decl(TYPE, NAME, ASIZE) \\\n",
                "  puts (\"\\nconst \" TYPE \" \" NAME \"[\" ASIZE \"] \
                 =\\n{\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#define print_decl(TYPE, NAME, ASIZE) \\\n",
                "  puts (\"\\nconst \" TYPE \" \" NAME \"[\" ASIZE \"] \
                 =\\n{\");\n",
                "\n",
                "/* The same, under a named const qualifier macro; \
                 see the\n",
                "   CONST_MODE_* block above.  */\n",
                "#define print_qual_decl(QUAL, TYPE, NAME, ASIZE) \\\n",
                "  puts (\"\\n\" QUAL \" \" TYPE \" \" NAME \"[\" \
                 ASIZE \"] =\\n{\");\n",
            )
            .to_string(),
        ),
    };

    let convert_next = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-next",
            "  print_decl (\"unsigned short\", \"mode_next\", \
             \"NUM_MACHINE_MODES\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_WIDER\", \"unsigned \
             short\", \"mode_next\",\n\t\t   \"NUM_MACHINE_MODES\");\n"
                .to_string(),
        ),
    };

    let convert_wider = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-wider",
            "  print_decl (\"unsigned short\", \"mode_wider\", \
             \"NUM_MACHINE_MODES\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_WIDER\", \"unsigned \
             short\", \"mode_wider\",\n\t\t   \
             \"NUM_MACHINE_MODES\");\n"
                .to_string(),
        ),
    };

    let convert_2xwider = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-2xwider",
            "  print_decl (\"unsigned short\", \"mode_2xwider\", \
             \"NUM_MACHINE_MODES\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_WIDER\", \"unsigned \
             short\", \"mode_2xwider\",\n\t\t   \
             \"NUM_MACHINE_MODES\");\n"
                .to_string(),
        ),
    };

    let convert_complex = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-complex",
            "  print_decl (\"unsigned short\", \"mode_complex\", \
             \"NUM_MACHINE_MODES\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_COMPLEX\", \"unsigned \
             short\", \"mode_complex\",\n\t\t   \
             \"NUM_MACHINE_MODES\");\n"
                .to_string(),
        ),
    };

    let convert_inner = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-inner",
            "  print_decl (\"unsigned short\", \"mode_inner\", \
             \"NUM_MACHINE_MODES\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_INNER\", \"unsigned \
             short\", \"mode_inner\",\n\t\t   \
             \"NUM_MACHINE_MODES\");\n"
                .to_string(),
        ),
    };

    let convert_unit_precision = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-unit-precision",
            "  print_decl (\"unsigned short\", \
             \"mode_unit_precision\", \"NUM_MACHINE_MODES\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_UNIT_PRECISION\", \
             \"unsigned short\",\n\t\t   \"mode_unit_precision\", \
             \"NUM_MACHINE_MODES\");\n"
                .to_string(),
        ),
    };

    let convert_narrowest = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-convert-narrowest",
            "  print_decl (\"unsigned short\", \
             \"class_narrowest_mode\", \"MAX_MODE_CLASS\");\n",
        ),
        operation: Operation::Replace(
            "  print_qual_decl (\"CONST_MODE_NARROWEST\", \"unsigned \
             short\",\n\t\t   \"class_narrowest_mode\", \
             \"MAX_MODE_CLASS\");\n"
                .to_string(),
        ),
    };

    let min_defines = Edit::Anchored {
        file: "gcc/genmodes.cc".into(),
        anchor: Anchor::once(
            "p08c6-min-defines",
            concat!(
                "  emit_min_insn_modes_c_header ();\n",
                "  emit_mode_name ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  emit_min_insn_modes_c_header ();\n",
                "  puts (\"#define CONST_MODE_WIDER const\\n\"\n",
                "\t\"#define CONST_MODE_INNER const\\n\"\n",
                "\t\"#define CONST_MODE_NARROWEST const\");\n",
                "  emit_mode_name ();\n",
            )
            .to_string(),
        ),
    };

    let machmode_inner = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p08c6-machmode-inner",
            "extern const unsigned short \
             mode_inner[NUM_MACHINE_MODES];\n",
        ),
        operation: Operation::Replace(
            "extern CONST_MODE_INNER unsigned short \
             mode_inner[NUM_MACHINE_MODES];\n"
                .to_string(),
        ),
    };

    let machmode_unit_precision = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p08c6-machmode-unit-precision",
            "extern const unsigned short \
             mode_unit_precision[NUM_MACHINE_MODES];\n",
        ),
        operation: Operation::Replace(
            "extern CONST_MODE_UNIT_PRECISION unsigned short\n  \
             mode_unit_precision[NUM_MACHINE_MODES];\n"
                .to_string(),
        ),
    };

    let machmode_wider_family = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p08c6-machmode-wider-family",
            concat!(
                "extern const unsigned short \
                 mode_next[NUM_MACHINE_MODES];\n",
                "extern const unsigned short \
                 mode_wider[NUM_MACHINE_MODES];\n",
                "extern const unsigned short \
                 mode_2xwider[NUM_MACHINE_MODES];\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "extern CONST_MODE_WIDER unsigned short \
                 mode_next[NUM_MACHINE_MODES];\n",
                "extern CONST_MODE_WIDER unsigned short \
                 mode_wider[NUM_MACHINE_MODES];\n",
                "extern CONST_MODE_WIDER unsigned short \
                 mode_2xwider[NUM_MACHINE_MODES];\n",
            )
            .to_string(),
        ),
    };

    let machmode_complex = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p08c6-machmode-complex",
            "extern const unsigned short \
             mode_complex[NUM_MACHINE_MODES];\n",
        ),
        operation: Operation::Replace(
            "extern CONST_MODE_COMPLEX unsigned short \
             mode_complex[NUM_MACHINE_MODES];\n"
                .to_string(),
        ),
    };

    let machmode_narrowest = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p08c6-machmode-narrowest",
            "extern const unsigned short \
             class_narrowest_mode[MAX_MODE_CLASS];\n",
        ),
        operation: Operation::Replace(
            "extern CONST_MODE_NARROWEST unsigned short\n  \
             class_narrowest_mode[MAX_MODE_CLASS];\n"
                .to_string(),
        ),
    };

    let merge_flatten = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-flatten",
            concat!(
                "  /* A property is constant only if no target \
                 adjusts it at run time\n",
                "     and the targets agree on it, since activation \
                 installs the active\n",
                "     target's values.  */\n",
                "  union_variance variance = compute_union_variance \
                 ();\n",
                "  printf (\"#define CONST_MODE_NUNITS%s\\n\", \
                 variance.nunits ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_PRECISION%s\\n\",\n",
                "\t  variance.nunits ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_SIZE%s\\n\",\n",
                "\t  variance.bytesize || variance.nunits ? \"\" : \" \
                 const\");\n",
                "  printf (\"#define CONST_MODE_UNIT_SIZE%s\\n\",\n",
                "\t  variance.bytesize ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_BASE_ALIGN%s\\n\",\n",
                "\t  variance.alignment ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_IBIT%s\\n\", \
                 variance.ibit ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_FBIT%s\\n\", \
                 variance.fbit ? \"\" : \" const\");\n",
                "  printf (\"#define CONST_MODE_MASK%s\\n\", \
                 variance.nunits ? \"\" : \" const\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* Activation installs the active target's values \
                 into every\n",
                "     table, so none of them is const in a \
                 multi-target build.  */\n",
                "  printf (\"#define CONST_MODE_NUNITS\\n\");\n",
                "  printf (\"#define CONST_MODE_PRECISION\\n\");\n",
                "  printf (\"#define CONST_MODE_SIZE\\n\");\n",
                "  printf (\"#define CONST_MODE_UNIT_SIZE\\n\");\n",
                "  printf (\"#define CONST_MODE_BASE_ALIGN\\n\");\n",
                "  printf (\"#define CONST_MODE_IBIT\\n\");\n",
                "  printf (\"#define CONST_MODE_FBIT\\n\");\n",
                "  printf (\"#define CONST_MODE_MASK\\n\");\n",
                "  printf (\"#define CONST_MODE_WIDER\\n\");\n",
                "  printf (\"#define CONST_MODE_INNER\\n\");\n",
                "  printf (\"#define CONST_MODE_UNIT_PRECISION\\n\");\n",
                "  printf (\"#define CONST_MODE_COMPLEX\\n\");\n",
                "  printf (\"#define CONST_MODE_NARROWEST\\n\");\n",
            )
            .to_string(),
        ),
    };

    let merge_variance_helpers = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-variance-helpers",
            r##"/* Union-wide property variance, for the CONST_MODE_* defines and the
   inline fast paths.  */

struct union_variance
{
  bool nunits;
  bool bytesize;
  bool alignment;
  bool ibit;
  bool fbit;
};

static union_variance
compute_union_variance (void)
{
  union_variance variance = union_variance ();
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      std::string variants = variant_properties (union_modes[i]);
      if (variants.find ("ncomponents") != std::string::npos
	  || variants.find ("precision") != std::string::npos)
	variance.nunits = true;
      if (variants.find ("bytesize") != std::string::npos)
	variance.bytesize = true;
      if (variants.find ("alignment") != std::string::npos)
	variance.alignment = true;
      if (variants.find ("ibit") != std::string::npos)
	variance.ibit = true;
      if (variants.find ("fbit") != std::string::npos)
	variance.fbit = true;
    }
  return variance;
}

/* The union index of NAME, which must exist.  */
"##,
        ),
        operation: Operation::Replace(
            r##"/* The union index of NAME, which must exist.  */
"##
            .to_string(),
        ),
    };

    let merge_inline_variance = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-inline-variance",
            concat!(
                "emit_union_inline_header (void)\n",
                "{\n",
                "  union_variance variance = \
                 compute_union_variance ();\n",
                "\n",
                "  printf (\"/* Generated automatically by \
                 genmodes-merge from the mode\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "emit_union_inline_header (void)\n",
                "{\n",
                "  printf (\"/* Generated automatically by \
                 genmodes-merge from the mode\"\n",
            )
            .to_string(),
        ),
    };

    let merge_inline_externs = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-inline-externs",
            concat!(
                "  std::string table_extern\n",
                "    (variance.bytesize || variance.nunits ? \"\" : \
                 \"const \");\n",
                "  table_extern += \"poly_uint16 mode_size\";\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* Nothing here is const; see the union header's \
                 qualifiers.  */\n",
                "  std::string table_extern (\"poly_uint16 \
                 mode_size\");\n",
            )
            .to_string(),
        ),
    };

    let merge_inline_nunits = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-inline-nunits",
            concat!(
                "  table_extern = variance.nunits ? \"\" : \"const \
                 \";\n",
                "  table_extern += \"poly_uint16 mode_nunits\";\n",
            ),
        ),
        operation: Operation::Replace(
            "  table_extern = \"poly_uint16 mode_nunits\";\n"
                .to_string(),
        ),
    };

    let merge_inline_inner = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-inline-inner",
            "  table_extern = \"const unsigned short mode_inner\";\n",
        ),
        operation: Operation::Replace(
            "  table_extern = \"unsigned short mode_inner\";\n"
                .to_string(),
        ),
    };

    let merge_inline_unit_size = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-inline-unit-size",
            "  table_extern = \"CONST_MODE_UNIT_SIZE unsigned char \
             mode_unit_size\";\n",
        ),
        operation: Operation::Replace(
            "  table_extern = \"unsigned char mode_unit_size\";\n"
                .to_string(),
        ),
    };

    let merge_inline_unit_precision = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c6-merge-inline-unit-precision",
            "  table_extern = \"const unsigned short \
             mode_unit_precision\";\n",
        ),
        operation: Operation::Replace(
            "  table_extern = \"unsigned short mode_unit_precision\";\n"
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            merge_variance_helpers,
            merge_inline_variance,
            merge_inline_externs,
            merge_inline_nunits,
            merge_inline_inner,
            merge_inline_unit_size,
            merge_inline_unit_precision,
            genmodes_new_macros,
            genmodes_qual_decl,
            convert_next,
            convert_wider,
            convert_2xwider,
            convert_complex,
            convert_inner,
            convert_unit_precision,
            convert_narrowest,
            min_defines,
            machmode_inner,
            machmode_unit_precision,
            machmode_wider_family,
            machmode_complex,
            machmode_narrowest,
            merge_flatten,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_union_header, emit_union_inline_header"),
                "Spell every const qualifier empty; activation \
                 installs every table.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("print_qual_decl"),
                "New macro.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some(
                    "emit_mode_wider, emit_mode_complex, \
                     emit_mode_inner, emit_mode_unit_precision, \
                     emit_class_narrowest_mode",
                ),
                "Emit under named const qualifier macros.",
            ),
            LogEntry::new(
                "gcc/genmodes.cc",
                Some("emit_insn_modes_h, emit_min_insn_modes_c"),
                "Define them.",
            ),
            LogEntry::new(
                "gcc/machmode.h",
                None,
                "Declare the seven tables under the macros.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/6-mode-table-const".into(),
        title: "Make every mode table installable".into(),
        body: vec![
            "Activation installs the active target's mode values \
             into the shared tables, and seven of them — the wider \
             and next chains, the inner, complex and unit-precision \
             tables, and the class-narrowest table — were \
             unconditionally const, because no single target adjusts \
             them at run time. They now sit under named const \
             qualifier macros like the adjustable tables always \
             have: a single-target build spells every one of the new \
             macros const, so its object code is unchanged and only \
             the generated spelling moves; the union header of a \
             multi-target build spells every qualifier empty — the \
             old variance analysis under-approximated, since \
             installation writes whole tables, not just the \
             properties that differ."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![
            "insn-modes.h",
            "insn-modes.cc",
            "min-insn-modes.cc",
        ],
        style_allowances: vec![],
    }
}

/// Commit 7: the union mode numbering becomes the host numbering.
/// The build's own insn-modes trio comes from genmodes-merge in
/// multi-target builds — union-sized tables holding the primary's
/// values, the primary's own symbolic adjustments appended — and
/// every per-target host unit compiles against the union staging
/// headers, with its native poly_int count predefined for the gates.
fn union_swap_commit() -> CommitPlan {
    let merge_coeffs_vector = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-coeffs-vector",
            "static unsigned int poly_int_coeffs_param = 1;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "static unsigned int poly_int_coeffs_param = 1;\n",
                "\n",
                "/* Each dump's own count, in dump order.  */\n",
                "static std::vector<unsigned int> target_poly_coeffs;\n",
            )
            .to_string(),
        ),
    };

    let merge_coeffs_read = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-coeffs-read",
            concat!(
                "\t  else if (tokens[1] == \"poly_int_coeffs\")\n",
                "\t    poly_int_coeffs_param = MAX \
                 (poly_int_coeffs_param, value);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t  else if (tokens[1] == \"poly_int_coeffs\")\n",
                "\t    {\n",
                "\t      poly_int_coeffs_param = MAX \
                 (poly_int_coeffs_param, value);\n",
                "\t      target_poly_coeffs.push_back (value);\n",
                "\t    }\n",
            )
            .to_string(),
        ),
    };

    let merge_header_native = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-header-native",
            "  printf (\"#define NUM_POLY_INT_COEFFS %u\\n\", \
             poly_int_coeffs_param);\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"#define NUM_POLY_INT_COEFFS %u\\n\", \
                 poly_int_coeffs_param);\n",
                "  printf (\"#ifndef MT_NATIVE_POLY_COEFFS\\n\"\n",
                "\t  \"/* The primary target's own count; a target \
                 unit's compile\\n\"\n",
                "\t  \"   predefines its own.  */\\n\"\n",
                "\t  \"#define MT_NATIVE_POLY_COEFFS %u\\n\"\n",
                "\t  \"#endif\\n\", target_poly_coeffs[0]);\n",
            )
            .to_string(),
        ),
    };

    let merge_core_target_decl = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-core-target-decl",
            concat!(
                "  bool emit_header = false, emit_inline = false;\n",
                "  std::string tables_target;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  bool emit_header = false, emit_inline = false;\n",
                "  std::string tables_target;\n",
                "  std::string core_target;\n",
            )
            .to_string(),
        ),
    };

    let merge_core_arm = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-core-arm",
            concat!(
                "  else if (argc > 2 && !strcmp (argv[1], \"-d\"))\n",
                "    {\n",
                "      tables_target = argv[2];\n",
                "      first_argument = 3;\n",
                "    }\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  else if (argc > 2 && !strcmp (argv[1], \"-d\"))\n",
                "    {\n",
                "      tables_target = argv[2];\n",
                "      first_argument = 3;\n",
                "    }\n",
                "  else if (argc > 2 && !strcmp (argv[1], \"-c\"))\n",
                "    {\n",
                "      core_target = argv[2];\n",
                "      first_argument = 3;\n",
                "    }\n",
            )
            .to_string(),
        ),
    };

    let merge_usage = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-usage",
            "    fatal (\"usage: %s [-h|-i|-d <target>] <name>=<dump> \
             ...\",\n",
        ),
        operation: Operation::Replace(
            "    fatal (\"usage: %s [-h|-i|-d <target>|-c <target>] \
             <name>=<dump> ...\",\n"
                .to_string(),
        ),
    };

    let merge_dispatch = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-dispatch",
            concat!(
                "  if (emit_header || emit_inline || \
                 !tables_target.empty ())\n",
                "    {\n",
                "      if (emit_header)\n",
                "\temit_union_header ();\n",
                "      else if (emit_inline)\n",
                "\temit_union_inline_header ();\n",
                "      else\n",
                "\temit_target_tables (tables_target);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  if (emit_header || emit_inline || \
                 !tables_target.empty ()\n",
                "      || !core_target.empty ())\n",
                "    {\n",
                "      if (emit_header)\n",
                "\temit_union_header ();\n",
                "      else if (emit_inline)\n",
                "\temit_union_inline_header ();\n",
                "      else if (!core_target.empty ())\n",
                "\temit_core_tables (core_target);\n",
                "      else\n",
                "\temit_target_tables (tables_target);\n",
            )
            .to_string(),
        ),
    };

    let merge_core_emitter = Edit::Anchored {
        file: "gcc/genmodes-merge.cc".into(),
        anchor: Anchor::once(
            "p08c7-merge-core-emitter",
            concat!(
                "  printf (\"  }\\n};\\n\");\n",
                "  printf (\"\\n#undef MODE_MASK\\n\");\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"  }\\n};\\n\");\n",
                "  printf (\"\\n#undef MODE_MASK\\n\");\n",
                "}\n",
            )
            .to_string()
                + include_str!(
                    "../../templates/gcc/snippets/p08-merge-core-tables.cc"
                ),
        ),
    };

    let s_modes = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-s-modes",
            concat!(
                "s-modes: build/genmodes$(build_exeext)\n",
                "\t$(RUN_GEN) build/genmodes$(build_exeext) \
                 $(mt_poly_flag) \\\n",
                "\t  > tmp-modes.cc\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "s-modes: build/genmodes$(build_exeext)\n",
                "\tif test -n \"$(multi_target_tags)\"; then \\\n",
                "\t  $(RUN_GEN) build/genmodes-merge$(build_exeext) \
                 -c \\\n",
                "\t    $(firstword $(multi_target_tags)) \
                 $(mt_dump_arguments) \\\n",
                "\t    > tmp-modes.cc; \\\n",
                "\t  $(RUN_GEN) build/genmodes$(build_exeext) -a \
                 $(mt_poly_flag) \\\n",
                "\t    >> tmp-modes.cc; \\\n",
                "\telse \\\n",
                "\t  $(RUN_GEN) build/genmodes$(build_exeext) \
                 $(mt_poly_flag) \\\n",
                "\t    > tmp-modes.cc; \\\n",
                "\tfi\n",
            )
            .to_string(),
        ),
    };

    let includes_union = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-includes-union",
            "INCLUDES = -I. -I$(@D) -I$(srcdir) -I$(srcdir)/$(@D) \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "INCLUDES = $(if $(multi_target_tags),-I mt-union) \
                 \\\n",
                "\t   -I. -I$(@D) -I$(srcdir) -I$(srcdir)/$(@D) \\\n",
            )
            .to_string(),
        ),
    };

    let generated_files_union = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-generated-files-union",
            "generated_files += mt-options-pad.h mt-maxima.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "generated_files += mt-options-pad.h mt-maxima.h \\\n",
                "  mt-union/insn-modes.h mt-union/insn-modes-inline.h\n",
            )
            .to_string(),
        ),
    };

    let prerequisites_union = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-prerequisites-union",
            "  $(TM_H) $(TARGET_H) common/common-target.h opts.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  $(TM_H) $(TARGET_H) common/common-target.h opts.h \
                 \\\n",
                "  mt-union/insn-modes.h mt-union/insn-modes-inline.h \
                 \\\n",
                "  mt-%/insn-modes.dump\n",
            )
            .to_string(),
        ),
    };

    let add_swap_block = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-makefile-swap-block",
            concat!(
                ".PHONY: mt-check-adjust-units\n",
                "mt-check-adjust-units:\n",
                "\t@echo \"mt-check-adjust-units: not a multi-target \
                 build\"\n",
                "\n",
                "endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p08-makefile-union-swap.txt"
            )
            .to_string(),
        ),
    };

    let port_recipe = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-port-recipe",
            concat!(
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \\\n",
                "\t  -I mt-$(patsubst %/,%,$(dir $*)) $(ALL_CPPFLAGS) \
                 -o $@ \\\n",
                "\t  $$mt_source\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                 $(mt_host_context_flags) \\\n",
                "\t  -I mt-$(patsubst %/,%,$(dir $*)) $(ALL_CPPFLAGS) \
                 -o $@ \\\n",
                "\t  $$mt_source\n",
            )
            .to_string(),
        ),
    };

    let backend_def_recipe = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-backend-def-recipe",
            concat!(
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) -I mt-$* \
                 $(ALL_CPPFLAGS) \\\n",
                "\t  -DMT_BACKEND_PREFIX=mt_$*_ \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                 $(mt_host_context_flags) \\\n",
                "\t  -I mt-$* $(ALL_CPPFLAGS) \\\n",
                "\t  -DMT_BACKEND_PREFIX=mt_$*_ \\\n",
            )
            .to_string(),
        ),
    };

    let adjust_recipe = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-adjust-recipe",
            concat!(
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) -I mt-$* \
                 $(ALL_CPPFLAGS) \\\n",
                "\t  -Dinit_adjust_machine_modes=\
                 mt_$*_init_adjust_machine_modes \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                 $(mt_host_context_flags) \\\n",
                "\t  -I mt-$* $(ALL_CPPFLAGS) \\\n",
                "\t  -Dinit_adjust_machine_modes=\
                 mt_$*_init_adjust_machine_modes \\\n",
            )
            .to_string(),
        ),
    };

    let opinit_flag_variable = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p08c7-opinit-flag-variable",
            "static const char *source_file_name = \
             \"init-opinit.c\";\n",
        ),
        operation: Operation::Replace(
            concat!(
                "static const char *source_file_name = \
                 \"init-opinit.c\";\n",
                "\n",
                "/* True when the generated tables must spell machine \
                 modes\n",
                "   symbolically, leaving the numbering to whichever \
                 compile includes\n",
                "   the output; a multi-target build compiles it at \
                 the union\n",
                "   numbering, not this generator's native one.  */\n",
                "static bool mt_symbolic_modes;\n",
            )
            .to_string(),
        ),
    };

    let opinit_flag_parse = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p08c7-opinit-flag-parse",
            concat!(
                "    case 'c':\n",
                "      source_file_name = &arg[2];\n",
                "      return true;\n",
                "    default:\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "    case 'c':\n",
                "      source_file_name = &arg[2];\n",
                "      return true;\n",
                "    case '-':\n",
                "      if (strcmp (arg, \"--mt-symbolic-modes\") \
                 == 0)\n",
                "\t{\n",
                "\t  mt_symbolic_modes = true;\n",
                "\t  return true;\n",
                "\t}\n",
                "      return false;\n",
                "    default:\n",
            )
            .to_string(),
        ),
    };

    let opinit_symbolic_table = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p08c7-opinit-symbolic-table",
            concat!(
                "  fprintf (s_file,\n",
                "\t   \"static const struct optab_pat \
                 pats[NUM_OPTAB_PATTERNS] = {\\n\");\n",
                "  for (i = 0; patterns.iterate (i, &p); ++i)\n",
                "    fprintf (s_file, \"  { %#08x, CODE_FOR_%s },\\n\", \
                 p->sort_num, p->name);\n",
                "  fprintf (s_file, \"};\\n\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  fprintf (s_file,\n",
                "\t   \"static %sstruct optab_pat \
                 pats[NUM_OPTAB_PATTERNS] = {\\n\",\n",
                "\t   mt_symbolic_modes ? \"\" : \"const \");\n",
                "  for (i = 0; patterns.iterate (i, &p); ++i)\n",
                "    {\n",
                "      if (mt_symbolic_modes)\n",
                "\t/* Spelled so that the numbers land in whatever \
                 numbering the\n",
                "\t   compile of the generated source sees.  */\n",
                "\tfprintf (s_file,\n",
                "\t\t \"  { (%uU << 20) | (E_%smode << 10) | \
                 E_%smode, \"\n",
                "\t\t \"CODE_FOR_%s },\\n\",\n",
                "\t\t p->op, GET_MODE_NAME (p->m2), \
                 GET_MODE_NAME (p->m1),\n",
                "\t\t p->name);\n",
                "      else\n",
                "\tfprintf (s_file, \"  { %#08x, CODE_FOR_%s },\\n\", \
                 p->sort_num,\n",
                "\t\t p->name);\n",
                "    }\n",
                "  fprintf (s_file, \"};\\n\\n\");\n",
                "\n",
                "  /* The order above is the generator's native one; \
                 no single order\n",
                "     holds in every enabled target's numbering, so a \
                 symbolic table\n",
                "     sorts itself on first use.  */\n",
                "  if (mt_symbolic_modes)\n",
                "    fprintf (s_file,\n",
                "\t     \"STATIC_ASSERT (NUM_MACHINE_MODES <= \
                 0x3ff);\\n\\n\"\n",
                "\t     \"static int\\n\"\n",
                "\t     \"optab_pat_compare (const void *first_pat, \
                 \"\n",
                "\t     \"const void *second_pat)\\n\"\n",
                "\t     \"{\\n\"\n",
                "\t     \"  unsigned first = ((const struct \
                 optab_pat *) \"\n",
                "\t     \"first_pat)->scode;\\n\"\n",
                "\t     \"  unsigned second = ((const struct \
                 optab_pat *) \"\n",
                "\t     \"second_pat)->scode;\\n\"\n",
                "\t     \"  return first < second ? -1 : first > \
                 second;\\n\"\n",
                "\t     \"}\\n\\n\"\n",
                "\t     \"static void\\n\"\n",
                "\t     \"sort_optab_pats (void)\\n\"\n",
                "\t     \"{\\n\"\n",
                "\t     \"  static bool sorted;\\n\"\n",
                "\t     \"  if (sorted)\\n\"\n",
                "\t     \"    return;\\n\"\n",
                "\t     \"  qsort (pats, NUM_OPTAB_PATTERNS, \
                 sizeof (pats[0]),\\n\"\n",
                "\t     \"\\t optab_pat_compare);\\n\"\n",
                "\t     \"  sorted = true;\\n\"\n",
                "\t     \"}\\n\\n\");\n",
            )
            .to_string(),
        ),
    };

    let opinit_sort_split = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p08c7-opinit-sort-split",
            concat!(
                "      fprintf (s_file, \"void\\ninit_all_optabs \"\n",
                "\t       \"(struct target_optabs *optabs)\\n{\\n\");\n",
                "      for (i = 0; i < num_init_functions; ++i)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      fprintf (s_file, \"void\\ninit_all_optabs \"\n",
                "\t       \"(struct target_optabs *optabs)\\n{\\n\");\n",
                "      if (mt_symbolic_modes)\n",
                "\tfprintf (s_file, \"  sort_optab_pats ();\\n\");\n",
                "      for (i = 0; i < num_init_functions; ++i)\n",
            )
            .to_string(),
        ),
    };

    let opinit_sort_single = Edit::Anchored {
        file: "gcc/genopinit.cc".into(),
        anchor: Anchor::once(
            "p08c7-opinit-sort-single",
            concat!(
                "      fprintf (s_file, \"void\\ninit_all_optabs \"\n",
                "\t       \"(struct target_optabs *optabs)\\n{\\n\");\n",
                "      fprintf (s_file, \"  bool *ena = \
                 optabs->pat_enable;\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      fprintf (s_file, \"void\\ninit_all_optabs \"\n",
                "\t       \"(struct target_optabs *optabs)\\n{\\n\");\n",
                "      if (mt_symbolic_modes)\n",
                "\tfprintf (s_file, \"  sort_optab_pats ();\\n\");\n",
                "      fprintf (s_file, \"  bool *ena = \
                 optabs->pat_enable;\\n\");\n",
            )
            .to_string(),
        ),
    };

    let opinit_primary_recipe = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-opinit-primary-recipe",
            concat!(
                "\t$(RUN_GEN) build/genopinit$(build_exeext) \
                 $(md_file) \\\n",
                "\t  insn-conditions.md -htmp-opinit.h \
                 -ctmp-opinit.cc\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/genopinit$(build_exeext) \
                 $(md_file) \\\n",
                "\t  insn-conditions.md \
                 $(if $(multi_target_tags),--mt-symbolic-modes) \\\n",
                "\t  -htmp-opinit.h -ctmp-opinit.cc\n",
            )
            .to_string(),
        ),
    };

    let opinit_tag_recipe = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c7-opinit-tag-recipe",
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genopinit$(build_exeext) \
                 \\\n",
                "\t  --mt-prefix=mt_$*_ $(srcdir)/common.md \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/mt-$*/genopinit$(build_exeext) \
                 \\\n",
                "\t  --mt-prefix=mt_$*_ --mt-symbolic-modes \
                 $(srcdir)/common.md \\\n",
            )
            .to_string(),
        ),
    };

    let mode_present_predicate = Edit::Anchored {
        file: "gcc/machmode.h".into(),
        anchor: Anchor::once(
            "p08c7-mode-present-predicate",
            concat!(
                "  return mode_to_bytes (mode).coeffs[0];\n",
                "}\n",
                "#endif\n",
                "\n",
                "/* Get the size in bits of an object of mode \
                 MODE.  */\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  return mode_to_bytes (mode).coeffs[0];\n",
                "}\n",
                "#endif\n",
                "\n",
                "/* Return true if the active target has MODE.  In a \
                 multi-target\n",
                "   build the mode enumeration spans every enabled \
                 target's modes;\n",
                "   the value tables keep every mode's intrinsic \
                 properties, so a\n",
                "   dedicated presence table answers.  */\n",
                "\n",
                "#if ENABLE_MULTI_TARGET\n",
                "extern unsigned char \
                 mode_present[NUM_MACHINE_MODES];\n",
                "#endif\n",
                "\n",
                "inline bool\n",
                "mode_present_p (machine_mode mode ATTRIBUTE_UNUSED)\n",
                "{\n",
                "#if ENABLE_MULTI_TARGET\n",
                "  return (mode == VOIDmode || mode == BLKmode\n",
                "\t  || mode_present[mode] != 0);\n",
                "#else\n",
                "  return true;\n",
                "#endif\n",
                "}\n",
                "\n",
                "/* Get the size in bits of an object of mode \
                 MODE.  */\n",
            )
            .to_string(),
        ),
    };

    let selftest_scalar_present = Edit::Anchored {
        file: "gcc/simplify-rtx.cc".into(),
        anchor: Anchor::once(
            "p08c7-selftest-scalar-present",
            concat!(
                "      machine_mode mode = (machine_mode) i;\n",
                "      if (SCALAR_INT_MODE_P (mode) && mode != \
                 BImode)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      machine_mode mode = (machine_mode) i;\n",
                "      if (!mode_present_p (mode))\n",
                "\tcontinue;\n",
                "      if (SCALAR_INT_MODE_P (mode) && mode != \
                 BImode)\n",
            )
            .to_string(),
        ),
    };

    let selftest_subreg_present = Edit::Anchored {
        file: "gcc/simplify-rtx.cc".into(),
        anchor: Anchor::once(
            "p08c7-selftest-subreg-present",
            concat!(
                "      machine_mode outer_mode = (machine_mode) \
                 modei;\n",
                "      if (!VECTOR_MODE_P (outer_mode))\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      machine_mode outer_mode = (machine_mode) \
                 modei;\n",
                "      if (!mode_present_p (outer_mode) || \
                 !VECTOR_MODE_P (outer_mode))\n",
            )
            .to_string(),
        ),
    };

    let selftest_vector_present = Edit::Anchored {
        file: "gcc/simplify-rtx.cc".into(),
        anchor: Anchor::once(
            "p08c7-selftest-vector-present",
            concat!(
                "      machine_mode mode = (machine_mode) i;\n",
                "      if (VECTOR_MODE_P (mode))\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      machine_mode mode = (machine_mode) i;\n",
                "      if (mode_present_p (mode) && VECTOR_MODE_P \
                 (mode))\n",
            )
            .to_string(),
        ),
    };

    let mut edits: Vec<Edit> = Vec::new();
    let needle_absent = "\t  if (!record.present)\n\t    continue;\n";
    let replace_absent = concat!(
        "\t  if (!record.present)\n",
        "\t    {\n",
        "\t      /* Not this target's own mode; leave the value to \
         the\n",
        "\t\t tables.  */\n",
        "\t      can_inline = false;\n",
        "\t      continue;\n",
        "\t    }\n",
    );
    for step in 0..5 {
        edits.push(Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::nth(
                "p08c7-inline-absent",
                needle_absent,
                4 - step,
                5 - step,
            ),
            operation: Operation::Replace(replace_absent.to_string()),
        });
    }
    edits.extend(vec![
        merge_coeffs_vector,
        merge_coeffs_read,
        merge_header_native,
        merge_core_target_decl,
        merge_core_arm,
        merge_usage,
        merge_dispatch,
        merge_core_emitter,
        s_modes,
        includes_union,
        generated_files_union,
        prerequisites_union,
        add_swap_block,
        port_recipe,
        backend_def_recipe,
        adjust_recipe,
        opinit_flag_variable,
        opinit_flag_parse,
        opinit_symbolic_table,
        opinit_sort_split,
        opinit_sort_single,
        opinit_primary_recipe,
        opinit_tag_recipe,
        mode_present_predicate,
        selftest_scalar_present,
        selftest_subreg_present,
        selftest_vector_present,
    ]);

    let needle_single = "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) -I \
                         mt-$* $(ALL_CPPFLAGS) \\\n\t  -o $@ $<\n";
    let replace_single = "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                          $(mt_host_context_flags) \\\n\t  -I mt-$* \
                          $(ALL_CPPFLAGS) -o $@ $<\n";
    // Each replacement removes one occurrence, so aim at the last
    // remaining one each time.
    for step in 0..10 {
        edits.push(Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::nth(
                "p08c7-single-stem-recipes",
                needle_single,
                9 - step,
                10 - step,
            ),
            operation: Operation::Replace(replace_single.to_string()),
        });
    }

    let needle_two = "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \\\n\t  \
                      -I mt-$(patsubst %/,%,$(dir $*)) \
                      $(ALL_CPPFLAGS) -o $@ $<\n";
    let replace_two = "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                       $(mt_host_context_flags) \\\n\t  -I \
                       mt-$(patsubst %/,%,$(dir $*)) $(ALL_CPPFLAGS) \
                       -o $@ $<\n";
    for step in 0..3 {
        edits.push(Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::nth(
                "p08c7-two-stem-recipes",
                needle_two,
                2 - step,
                3 - step,
            ),
            operation: Operation::Replace(replace_two.to_string()),
        });
    }

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("INCLUDES"),
                "Host compiles read the union staging headers first \
                 in multi-target builds; build programs keep the \
                 native ones.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-modes"),
                "In multi-target builds, take insn-modes.cc from \
                 genmodes-merge, with the primary's own adjustments \
                 appended.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-opinit"),
                "Pass --mt-symbolic-modes in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/s-opinit"),
                "Pass --mt-symbolic-modes.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("generated_files"),
                "Add the union staging headers.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_host_context_flags"),
                "New variable; every per-target host compile shadows \
                 the native mode headers with the union staging \
                 copies and predefines its native poly_int count.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_target_code_prerequisites"),
                "Add the union headers and the native dump.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_union_inline_header"),
                "Never inline a mode any target lacks; the absent \
                 read zero from the active table.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("target_poly_coeffs"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_union_header"),
                "Default MT_NATIVE_POLY_COEFFS to the primary's.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_core_table, emit_core_tables"),
                "New functions.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("main"),
                "Handle -c.",
            ),
            LogEntry::new(
                "gcc/genopinit.cc",
                Some("mt_symbolic_modes"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/genopinit.cc",
                Some("handle_arg"),
                "Parse --mt-symbolic-modes.",
            ),
            LogEntry::new(
                "gcc/genopinit.cc",
                Some("main"),
                "Under it, spell each pattern's modes by name and \
                 emit a lookup table that sorts itself on first use.",
            ),
            LogEntry::new(
                "gcc/machmode.h",
                Some("mode_present_p"),
                "New predicate.",
            ),
            LogEntry::new(
                "gcc/simplify-rtx.cc",
                Some("test_scalar_ops, test_vector_subregs_modes, \
                      test_vector_ops"),
                "Skip modes the active target lacks.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/7-union-numbering".into(),
        title: "Compile multi-target host code at the union mode \
                numbering"
            .into(),
        body: vec![
            "A machine mode crosses every boundary in the compiler \
             as a bare enumerator, so host code and every target's \
             own units must agree on the numbering; until now core \
             compiled at the primary's native numbering while each \
             blob compiled at its own. The union numbering — every \
             enabled target's modes, merged by name — becomes the one \
             host numbering: host compiles read the union staging \
             headers ahead of the build directory, the shared \
             insn-modes.cc comes from genmodes-merge — every table \
             union-sized with the primary's values, mutable \
             throughout, the primary's own symbolic adjustments \
             appended from its genmodes — and every per-target host \
             unit shadows its native mode headers the same way. The \
             native headers keep serving the build programs of the \
             primary and of every target alike, whose generated \
             output is symbolic and lands in whatever numbering its \
             compile sees."
                .to_string(),
            "One generator baked the numbering into its output all \
             the same: genopinit packs two mode numbers into each \
             entry of its pre-sorted optab lookup table, so a table \
             generated at one numbering answers every probe made at \
             another with CODE_FOR_nothing. Under the new \
             --mt-symbolic-modes flag it spells the modes by name \
             instead and the compiled table sorts itself on first \
             use, since the generation-time order holds in one \
             numbering only."
                .to_string(),
            "The RTL selftests walk the mode enumeration by raw \
             index and would exercise rows the active target lacks, \
             whose tables all answer zero; the new mode_present_p \
             predicate — constant true in a single-target build — \
             lets them skip those rows."
                .to_string(),
            "The native poly_int count that gates the fixed-size \
             mode view and the checked conversions used to arrive \
             through the native headers; the union header cannot \
             carry a per-includer value, so it defaults to the \
             primary's and each per-target compile predefines its \
             own, read from the target's mode dump. Single-target \
             builds take none of these paths and are unchanged."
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

/// Commit 8: a secondary backend's installation gains its machine
/// mode values and its GTY roots. The mode tables copy over the
/// shared tables; the runtime adjustments route through the
/// descriptor at the established do_compile point; the blob's root
/// tables aggregate through a generated per-tag header and register
/// the way plugin roots always have. The path stays fenced until the
/// remaining surface (register information, machine_function
/// marking) lands.
fn install_surface_commit() -> CommitPlan {
    let forward_declaration = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c8-forward-ggc-root",
            "namespace diagnostics { class context; }\n",
        ),
        operation: Operation::Replace(
            concat!(
                "namespace diagnostics { class context; }\n",
                "struct ggc_root_tab;\n",
            )
            .to_string(),
        ),
    };

    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c8-descriptor-field",
            concat!(
                "  /* The target's runtime mode adjustments \
                 (insn-modes.cc, or the\n",
                "     per-target adjust unit of a multi-target \
                 build); activation\n",
                "     runs it after installing the value tables.  */\n",
                "  void (*init_adjust_machine_modes) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* The target's runtime mode adjustments \
                 (insn-modes.cc, or the\n",
                "     per-target adjust unit of a multi-target \
                 build); runs through\n",
                "     the descriptor at the established point of the\n",
                "     initialization sequence (do_compile).  */\n",
                "  void (*init_adjust_machine_modes) (void);\n",
                "\n",
                "  /* The GTY root tables of the target's blob (the \
                 per-target\n",
                "     gengtype outputs), a null-terminated vector; \
                 null for the\n",
                "     primary, whose roots live in the host \
                 tables.  */\n",
                "  const struct ggc_root_tab *const *gt_ggc_roots;\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let adjust_accessor = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c8-adjust-accessor",
            concat!(
                "  cl_target_option_stream_in (data_in, bitpack, \
                 ptr);\n",
                "#endif\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-backend-adjust-accessor.h"
            )
            .to_string(),
        ),
    };

    let descriptor_ggc_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c8-descriptor-ggc-include",
            "#include \"common/common-target.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"common/common-target.h\"\n",
                "#include \"ggc.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_gt_roots = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c8-descriptor-gt-roots",
            concat!(
                "#ifdef MT_BACKEND_MODE_TABLES\n",
                "extern const struct mode_tables \
                 MT_BACKEND_MODE_TABLES;\n",
                "# define MT_BACKEND_MODE_TABLES_REF \
                 (&MT_BACKEND_MODE_TABLES)\n",
                "#else\n",
                "# define MT_BACKEND_MODE_TABLES_REF NULL\n",
                "#endif\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-descriptor-gt-roots.cc"
            )
            .to_string(),
        ),
    };

    let descriptor_bind_roots = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c8-descriptor-bind-roots",
            concat!(
                "  MT_BACKEND_MODE_TABLES_REF,\n",
                "  MT_RENAMED (init_adjust_machine_modes)\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  MT_BACKEND_MODE_TABLES_REF,\n",
                "  MT_RENAMED (init_adjust_machine_modes),\n",
                "  MT_BACKEND_GT_ROOTS_REF\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let registry_includes = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c8-registry-includes",
            concat!(
                "#include \"common/common-target.h\"\n",
                "#include \"target-registry.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"common/common-target.h\"\n",
                "#include \"ggc.h\"\n",
                "#include \"mode-tables.h\"\n",
                "#include \"real.h\"\n",
                "#include \"target-registry.h\"\n",
            )
            .to_string(),
        ),
    };

    let registry_install_modes = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c8-registry-install-modes",
            "/* Install BACKEND's option machinery: the decode and \
             enumeration\n",
        ),
        operation: Operation::Replace(
            concat!(
                include_str!(
                    "../../templates/gcc/snippets/\
                     p08-registry-install-modes.cc"
                ),
                "/* Install BACKEND's option machinery: the decode \
                 and enumeration\n",
            )
            .to_string(),
        ),
    };

    let registry_install_body = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c8-registry-install-body",
            concat!(
                "  mt_active_init_global_opts_from_cpp\n",
                "    = backend->x_init_global_opts_from_cpp;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_active_init_global_opts_from_cpp\n",
                "    = backend->x_init_global_opts_from_cpp;\n",
                "\n",
                "  if (backend->mode_tables != NULL)\n",
                "    install_mode_tables (backend->mode_tables);\n",
                "\n",
                "  /* Register the target's GTY roots the way plugin \
                 roots register.\n",
                "     The primary carries no vector here; its roots \
                 live in the host\n",
                "     root tables.  Re-activation (libgccjit) must \
                 not register a\n",
                "     vector twice; switching back to a previously \
                 active backend is\n",
                "     a later phase's concern.  */\n",
                "  if (backend->gt_ggc_roots != NULL && \
                 gt_roots_registered != backend)\n",
                "    {\n",
                "      gcc_assert (gt_roots_registered == NULL);\n",
                "      gt_roots_registered = backend;\n",
                "      for (const struct ggc_root_tab *const *table\n",
                "\t     = backend->gt_ggc_roots;\n",
                "\t   *table != NULL; table++)\n",
                "\tggc_register_root_tab (*table);\n",
                "    }\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let toplev_adjust = Edit::Anchored {
        file: "gcc/toplev.cc".into(),
        anchor: Anchor::once(
            "p08c8-toplev-adjust",
            concat!(
                "\t default FP formats.  */\n",
                "      init_adjust_machine_modes ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t default FP formats.  */\n",
                "      target_backend_init_adjust_machine_modes ();\n",
            )
            .to_string(),
        ),
    };

    let makefile_emit_roots = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c8-makefile-emit-roots",
            concat!(
                "\t    -P mt-$*/gt-$$mt_base.h $$mt_gt_headers \
                 $$mt_f \\\n",
                "\t    || exit 1; \\\n",
                "\tdone\n",
                "\t$(STAMP) $@\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t    -P mt-$*/gt-$$mt_base.h $$mt_gt_headers \
                 $$mt_f \\\n",
                "\t    || exit 1; \\\n",
                "\tdone\n",
                "\t$(STAMP) $@\n",
                "\n",
                "# Every root table the tag's gengtype outputs \
                 define, as\n",
                "# MT_GT_ROOT_TAB lines for the descriptor's \
                 aggregation.\n",
                "mt_gt_root_sed = s/^.*ggc_root_tab \\\n",
                "  \\(gt_ggc_r_[a-z0-9_]*\\).*/MT_GT_ROOT_TAB (\\1)/p\n",
                "\n",
                "$(multi_target_tags:%=mt-%/mt-gt-roots.h): \
                 mt-%/mt-gt-roots.h: \\\n",
                "  mt-%/s-gt-headers Makefile\n",
                "\tsed -n '$(mt_gt_root_sed)' mt-$*/gt-*.h \\\n",
                "\t  > tmp-mt-$*-gt-roots.h\n",
                "\t$(SHELL) $(srcdir)/../move-if-change \
                 tmp-mt-$*-gt-roots.h \\\n",
                "\t  mt-$*/mt-gt-roots.h\n",
            )
            .to_string(),
        ),
    };

    let makefile_descriptor_dep = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c8-makefile-descriptor-dep",
            concat!(
                "$(multi_target_tags:%=mt-%/target-backend-def.o): \
                 \\\n",
                "  mt-%/target-backend-def.o: \
                 $(srcdir)/target-backend-def.cc \\\n",
                "  mt-config-%.sh $(CONFIG_H) tree-check.h \
                 all-tree.def gtype-desc.h \\\n",
                "  genrtl.h $(mt_target_code_prerequisites)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "$(multi_target_tags:%=mt-%/target-backend-def.o): \
                 \\\n",
                "  mt-%/target-backend-def.o: \
                 $(srcdir)/target-backend-def.cc \\\n",
                "  mt-config-%.sh mt-%/mt-gt-roots.h $(CONFIG_H) \
                 tree-check.h \\\n",
                "  all-tree.def gtype-desc.h genrtl.h \\\n",
                "  $(mt_target_code_prerequisites)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            forward_declaration,
            descriptor_field,
            adjust_accessor,
            descriptor_ggc_include,
            descriptor_gt_roots,
            descriptor_bind_roots,
            registry_includes,
            registry_install_modes,
            registry_install_body,
            toplev_adjust,
            makefile_emit_roots,
            makefile_descriptor_dep,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_gt_root_sed"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/mt-gt-roots.h"),
                "New rule.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/target-backend-def.o"),
                "Depend on the tag's aggregation header.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Aggregate a secondary's root tables from the \
                 generated mt-gt-roots.h and bind them.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add gt_ggc_roots.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend_init_adjust_machine_modes"),
                "New accessor.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("install_mode_tables"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("gt_roots_registered"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("install_target_backend"),
                "Install the mode tables; register the target's GTY \
                 roots.",
            ),
            LogEntry::new(
                "gcc/toplev.cc",
                Some("do_compile"),
                "Run the mode adjustments through the active \
                 backend's descriptor.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/8-modes-and-roots".into(),
        title: "Install a secondary backend's modes and GC roots"
            .into(),
        body: vec![
            "Installing a backend now carries its machine modes and \
             its garbage collection roots. The descriptor's value \
             tables, emitted at the union numbering, copy over the \
             shared tables host code reads, and the target's runtime \
             mode adjustments run through the descriptor at the \
             established do_compile point — for the primary that is \
             the same function toplev has always called. The root \
             tables a secondary's gengtype outputs define aggregate \
             through a new generated per-tag header into the \
             descriptor and register at installation the way plugin \
             roots always have; the primary's roots live in the host \
             root tables, exactly as in a single-target build."
                .to_string(),
            "The secondary path stays fenced: before the fence can \
             lift, the register information — initializer tables the \
             host compiled from the primary's macros — and the \
             marking of the port-owned machine_function must reach \
             the descriptor too. A single-target build compiles none \
             of this, and the primary descriptor carries neither \
             tables nor roots of its own, so a degenerate \
             installation remains what it was."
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

/// One whole-file bracket conversion: every occurrence of [PATTERN]
/// in FILE becomes the matching superset macro. The pinned COUNT
/// keeps trunk drift loud.
fn push_bracket_conversion(
    edits: &mut Vec<Edit>,
    file: &'static str,
    pattern: &'static str,
    count: usize,
) {
    let replacement = if pattern == "N_REG_CLASSES" {
        "[MAX_REG_CLASSES]"
    } else {
        "[MAX_HARD_REGISTERS]"
    };
    edits.push(Edit::Anchored {
        file: file.into(),
        anchor: Anchor::all(
            "p08c9-bracket",
            format!("[{}]", pattern),
            count,
        ),
        operation: Operation::Replace(replacement.to_string()),
    });
}

/// Commit 9: FIRST_PSEUDO_REGISTER and N_REG_CLASSES become runtime
/// values in multi-target host code, seeded with the primary's
/// constants and installed at activation. Structure sizing moves to
/// the MAX_HARD_REGISTERS / MAX_REG_CLASSES superset macros; the
/// compiler itself enumerates every remaining constant-context use.
fn register_constants_commit() -> CommitPlan {
    let probe_classes = Edit::Anchored {
        file: "gcc/genmt-maxima.cc".into(),
        anchor: Anchor::once(
            "p08c9-probe-classes",
            "  printf (\"first_pseudo_register %d\\n\", \
             FIRST_PSEUDO_REGISTER);\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"first_pseudo_register %d\\n\", \
                 FIRST_PSEUDO_REGISTER);\n",
                "  printf (\"n_reg_classes %d\\n\", \
                 (int) N_REG_CLASSES);\n",
            )
            .to_string(),
        ),
    };

    let maxima_classes = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c9-maxima-classes",
            concat!(
                "\t\tprintf \"#define MT_MAX_HARD_REGISTERS %d\\n\", \
                 \\\n",
                "\t\t  mt_max[\"first_pseudo_register\"]; \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t\tprintf \"#define MT_MAX_HARD_REGISTERS %d\\n\", \
                 \\\n",
                "\t\t  mt_max[\"first_pseudo_register\"]; \\\n",
                "\t\tprintf \"#define MT_MAX_REG_CLASSES %d\\n\", \
                 \\\n",
                "\t\t  mt_max[\"n_reg_classes\"]; \\\n",
            )
            .to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c9-defaults-flip",
            concat!(
                "#ifndef MAX_HARD_REGISTERS\n",
                "#if ENABLE_MULTI_TARGET && !defined \
                 (GENERATOR_FILE)\n",
                "#include \"mt-maxima.h\"\n",
                "#define MAX_HARD_REGISTERS MT_MAX_HARD_REGISTERS\n",
                "#else\n",
                "#define MAX_HARD_REGISTERS FIRST_PSEUDO_REGISTER\n",
                "#endif\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifndef MAX_HARD_REGISTERS\n",
                "#if ENABLE_MULTI_TARGET && !defined \
                 (GENERATOR_FILE)\n",
                "#include \"mt-maxima.h\"\n",
                "#define MAX_HARD_REGISTERS MT_MAX_HARD_REGISTERS\n",
                "#define MAX_REG_CLASSES MT_MAX_REG_CLASSES\n",
                "#else\n",
                "#define MAX_HARD_REGISTERS FIRST_PSEUDO_REGISTER\n",
                "#define MAX_REG_CLASSES N_REG_CLASSES\n",
                "#endif\n",
                "#endif\n",
                "\n",
                "/* Host code of a multi-target build iterates the \
                 ACTIVE target's\n",
                "   registers and register classes: the two counts \
                 become runtime\n",
                "   values that activation installs.  Target code \
                 and generator\n",
                "   programs keep their native constants, and \
                 structures are sized\n",
                "   by the MAX_* superset macros throughout.  The \
                 registry seeds\n",
                "   the runtime values from the primary's constants \
                 under\n",
                "   MT_NATIVE_REGISTER_CONSTANTS.  */\n",
                "#if ENABLE_MULTI_TARGET && !defined \
                 (GENERATOR_FILE) \\\n",
                "  && !defined (IN_TARGET_CODE) \\\n",
                "  && !defined (MT_NATIVE_REGISTER_CONSTANTS)\n",
                "extern unsigned int mt_first_pseudo_register;\n",
                "extern int mt_n_reg_classes;\n",
                "#undef FIRST_PSEUDO_REGISTER\n",
                "#define FIRST_PSEUDO_REGISTER \
                 mt_first_pseudo_register\n",
                "#undef N_REG_CLASSES\n",
                "#define N_REG_CLASSES mt_n_reg_classes\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let registry_marker = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c9-registry-marker",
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
                "/* This unit seeds the runtime register counts from \
                 the primary's\n",
                "   native constants; see defaults.h.  */\n",
                "#define MT_NATIVE_REGISTER_CONSTANTS 1\n",
                "#include \"tm.h\"\n",
            )
            .to_string(),
        ),
    };

    let registry_seeds = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c9-registry-seeds",
            concat!(
                "extern struct gcc_target mt_targetm;\n",
                "struct gcc_target *mt_targetm_pnt = &mt_targetm;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "extern struct gcc_target mt_targetm;\n",
                "struct gcc_target *mt_targetm_pnt = &mt_targetm;\n",
                "\n",
                "/* The active target's register counts — \
                 FIRST_PSEUDO_REGISTER and\n",
                "   N_REG_CLASSES for host code; see defaults.h.  \
                 Activation\n",
                "   installs the selected target's values.  */\n",
                "unsigned int mt_first_pseudo_register = \
                 FIRST_PSEUDO_REGISTER;\n",
                "int mt_n_reg_classes = N_REG_CLASSES;\n",
            )
            .to_string(),
        ),
    };

    let mut edits: Vec<Edit> = vec![
        probe_classes,
        maxima_classes,
        defaults_flip,
        registry_marker,
        registry_seeds,
    ];
    push_bracket_conversion(&mut edits, "gcc/builtins.h",
        "FIRST_PSEUDO_REGISTER", 2);
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "  regno_save_mem[FIRST_PSEUDO_REGISTER][MAX_MOVE_MAX / MIN_UNITS_PER_WORD + 1];\n",
        ),
        operation: Operation::Replace(
            "  regno_save_mem[MAX_HARD_REGISTERS][MAX_MOVE_MAX / MIN_UNITS_PER_WORD + 1];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx save_slots[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx save_slots[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static struct saved_hard_reg *hard_reg_map[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static struct saved_hard_reg *hard_reg_map[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static struct saved_hard_reg *all_saved_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static struct saved_hard_reg *all_saved_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/df-scan.cc",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/dwarf2cfi.cc",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/emit-rtl.cc",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/gcse.cc",
        "N_REG_CLASSES", 2);
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int curr_reg_pressure[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int curr_reg_pressure[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int saved_reg_pressure[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int saved_reg_pressure[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int sched_class_regs_num[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int sched_class_regs_num[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int call_saved_regs_num[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int call_saved_regs_num[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int fixed_regs_num[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int fixed_regs_num[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "  struct model_pressure_limit limits[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  struct model_pressure_limit limits[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/hard-reg-set.h",
        "N_REG_CLASSES", 9);
    edits.push(Edit::Anchored {
        file: "gcc/ira-build.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static pool_allocator *cost_vector_pool[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static pool_allocator *cost_vector_pool[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-color.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static bool allocated_hardreg_p[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static bool allocated_hardreg_p[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-costs.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "  enum reg_class classes[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  enum reg_class classes[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-costs.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "  int index[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  int index[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-costs.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static cost_classes_t cost_classes_aclass_cache[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static cost_classes_t cost_classes_aclass_cache[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/ira-costs.cc",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/ira-emit.cc",
        "FIRST_PSEUDO_REGISTER", 2);
    push_bracket_conversion(&mut edits, "gcc/ira-int.h",
        "N_REG_CLASSES", 21);
    push_bracket_conversion(&mut edits, "gcc/ira-int.h",
        "FIRST_PSEUDO_REGISTER", 4);
    push_bracket_conversion(&mut edits, "gcc/ira-lives.cc",
        "N_REG_CLASSES", 2);
    edits.push(Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int allocno_class_order[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int allocno_class_order[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/ira.h",
        "N_REG_CLASSES", 18);
    push_bracket_conversion(&mut edits, "gcc/ira.h",
        "FIRST_PSEUDO_REGISTER", 2);
    edits.push(Edit::Anchored {
        file: "gcc/loop-invariant.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "  int max_reg_pressure[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  int max_reg_pressure[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/loop-invariant.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int curr_reg_pressure[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "static int curr_reg_pressure[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/lra-assigns.cc",
        "FIRST_PSEUDO_REGISTER", 4);
    push_bracket_conversion(&mut edits, "gcc/lra-eliminations.cc",
        "FIRST_PSEUDO_REGISTER", 3);
    push_bracket_conversion(&mut edits, "gcc/lra-int.h",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/lra-lives.cc",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/postreload.cc",
        "FIRST_PSEUDO_REGISTER", 6);
    push_bracket_conversion(&mut edits, "gcc/regcprop.cc",
        "FIRST_PSEUDO_REGISTER", 1);
    push_bracket_conversion(&mut edits, "gcc/reginfo.cc",
        "N_REG_CLASSES", 1);
    edits.push(Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c9-alloc-order",
            "static int initial_reg_alloc_order[FIRST_PSEUDO_REGISTER] \
             = REG_ALLOC_ORDER;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if !ENABLE_MULTI_TARGET\n",
                "static int initial_reg_alloc_order[FIRST_PSEUDO_REGISTER] \
                 = REG_ALLOC_ORDER;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/regrename.cc",
        "FIRST_PSEUDO_REGISTER", 2);
    push_bracket_conversion(&mut edits, "gcc/regs.h",
        "N_REG_CLASSES", 2);
    push_bracket_conversion(&mut edits, "gcc/regs.h",
        "FIRST_PSEUDO_REGISTER", 2);
    push_bracket_conversion(&mut edits, "gcc/reload.h",
        "FIRST_PSEUDO_REGISTER", 3);
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int reg_reloaded_contents[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static int reg_reloaded_contents[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx_insn *reg_reloaded_insn[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx_insn *reg_reloaded_insn[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx spill_reg_rtx[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx spill_reg_rtx[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx_insn *spill_reg_store[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx_insn *spill_reg_store[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx spill_reg_stored_to[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx spill_reg_stored_to[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static short spill_reg_order[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static short spill_reg_order[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static short spill_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static short spill_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx spill_stack_slot[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx spill_stack_slot[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static poly_uint64 spill_stack_slot_width[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static poly_uint64 spill_stack_slot_width[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int spill_cost[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static int spill_cost[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int spill_add_cost[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static int spill_add_cost[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static int hard_regno_to_pseudo_regno[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static int hard_regno_to_pseudo_regno[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-site",
            "static rtx_insn *new_spill_reg_store[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "static rtx_insn *new_spill_reg_store[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    push_bracket_conversion(&mut edits, "gcc/rtl.h",
        "FIRST_PSEUDO_REGISTER", 2);
    push_bracket_conversion(&mut edits, "gcc/sched-deps.cc",
        "N_REG_CLASSES", 1);
    push_bracket_conversion(&mut edits, "gcc/sel-sched.cc",
        "FIRST_PSEUDO_REGISTER", 2);
    push_bracket_conversion(&mut edits, "gcc/var-tracking.cc",
        "FIRST_PSEUDO_REGISTER", 1);

    edits.push(Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c9-reg-ints",
            "#define N_REG_INTS  \\\n\
             \x20 ((FIRST_PSEUDO_REGISTER + (32 - 1)) / 32)\n",
        ),
        operation: Operation::Replace(
            "#define N_REG_INTS  \\\n\
             \x20 ((MAX_HARD_REGISTERS + (32 - 1)) / 32)\n"
                .to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/varasm.cc".into(),
        anchor: Anchor::once(
            "p08c9-varasm-assert",
            "  static_assert (FIRST_PSEUDO_REGISTER <= INT_MAX, \"\");\n",
        ),
        operation: Operation::Replace(
            "  static_assert (MAX_HARD_REGISTERS <= INT_MAX, \"\");\n"
                .to_string(),
        ),
    });

    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-death",
            "  static int death[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  static int death[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-max-pressure",
            "  static int max_reg_pressure[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  static int max_reg_pressure[MAX_REG_CLASSES];\n"
                .to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c9-last-move-cost",
            "  static unsigned short last_move_cost[N_REG_CLASSES]\
             [N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  static unsigned short\n    \
             last_move_cost[MAX_REG_CLASSES][MAX_REG_CLASSES];\n"
                .to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "      struct saved_hard_reg *call_saved_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "      struct saved_hard_reg *call_saved_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "      rtx prev_save_slots[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "      rtx prev_save_slots[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/caller-save.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  machine_mode save_mode [FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  machine_mode save_mode[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/compare-elim.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  rtx_insn *last_setter[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  rtx_insn *last_setter[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/cselib.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "#define MAX_SETS (FIRST_PSEUDO_REGISTER * 2)\n",
        ),
        operation: Operation::Replace(
            "#define MAX_SETS (MAX_HARD_REGISTERS * 2)\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  } uses[FIRST_PSEUDO_REGISTER + MAX_RECOG_OPERANDS];\n",
        ),
        operation: Operation::Replace(
            "  } uses[MAX_HARD_REGISTERS + MAX_RECOG_OPERANDS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  int delta[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  int delta[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  int insn_death[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  int insn_death[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  int before[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  int before[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/haifa-sched.cc".into(),
        anchor: Anchor::all(
            "p08c9-vla",
            "  int death[N_REG_CLASSES];\n",
            2,
        ),
        operation: Operation::Replace(
            "  int death[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-build.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  bitmap_head dead_points[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  bitmap_head dead_points[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  bool important_class_p[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  bool important_class_p[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  enum reg_class pressure_classes[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  enum reg_class pressure_classes[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-color.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  static int costs[FIRST_PSEUDO_REGISTER], full_costs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  static int costs[MAX_HARD_REGISTERS];\n"
                .to_string()
                + "  static int full_costs[MAX_HARD_REGISTERS];\n",
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-color.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  int costs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  int costs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/ira-costs.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  int map[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  int map[MAX_REG_CLASSES];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/loop-invariant.cc".into(),
        anchor: Anchor::all(
            "p08c9-vla",
            "  unsigned aregs_needed[N_REG_CLASSES]",
            2,
        ),
        operation: Operation::Replace(
            "  unsigned aregs_needed[MAX_REG_CLASSES]".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/loop-invariant.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  unsigned i, regs_used, regs_needed[N_REG_CLASSES], \
             new_regs[N_REG_CLASSES];\n",
        ),
        operation: Operation::Replace(
            "  unsigned i, regs_used, regs_needed[MAX_REG_CLASSES],\n    \
             new_regs[MAX_REG_CLASSES];\n"
                .to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/loop-invariant.cc".into(),
        anchor: Anchor::once(
            "p08c9-regs-set",
            "static rtx regs_set[(FIRST_PSEUDO_REGISTER > \
             MAX_RECOG_OPERANDS\n\t\t     ? FIRST_PSEUDO_REGISTER : \
             MAX_RECOG_OPERANDS) * 2];\n",
        ),
        operation: Operation::Replace(
            "static rtx regs_set[(MAX_HARD_REGISTERS > \
             MAX_RECOG_OPERANDS\n\t\t     ? MAX_HARD_REGISTERS : \
             MAX_RECOG_OPERANDS) * 2];\n"
                .to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/lra.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "      int n_hard_regs, regno, arg_hard_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "      int n_hard_regs, regno, arg_hard_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reg-stack.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  char reg_used_as_output[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  char reg_used_as_output[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reg-stack.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  char implicitly_dies[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  char implicitly_dies[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reg-stack.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  char explicitly_used[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  char explicitly_used[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  static int regno_pseudo_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  static int regno_pseudo_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c9-vla",
            "  static int best_regno_pseudo_regs[FIRST_PSEUDO_REGISTER];\n",
        ),
        operation: Operation::Replace(
            "  static int best_regno_pseudo_regs[MAX_HARD_REGISTERS];\n".to_string(),
        ),
    });
    for (file, identifier, old_line, new_lines) in [
        (
            "gcc/emit-rtl.cc",
            "p08c9-wrap-clobbers",
            "static GTY((deletable)) rtx hard_reg_clobbers \
             [NUM_MACHINE_MODES][MAX_HARD_REGISTERS];\n",
            "static GTY((deletable)) rtx\n  \
             hard_reg_clobbers[NUM_MACHINE_MODES][MAX_HARD_REGISTERS];\n",
        ),
        (
            "gcc/ira-int.h",
            "p08c9-wrap-super",
            "  enum reg_class x_ira_reg_class_super_classes\
             [MAX_REG_CLASSES][MAX_REG_CLASSES];\n",
            "  enum reg_class\n    x_ira_reg_class_super_classes\
             [MAX_REG_CLASSES][MAX_REG_CLASSES];\n",
        ),
        (
            "gcc/ira.h",
            "p08c9-wrap-prohibited",
            "  HARD_REG_SET x_ira_prohibited_class_mode_regs\
             [MAX_REG_CLASSES][NUM_MACHINE_MODES];\n",
            "  HARD_REG_SET\n    x_ira_prohibited_class_mode_regs\
             [MAX_REG_CLASSES][NUM_MACHINE_MODES];\n",
        ),
        (
            "gcc/ira.h",
            "p08c9-wrap-exclude",
            "  HARD_REG_SET x_ira_exclude_class_mode_regs\
             [MAX_REG_CLASSES][NUM_MACHINE_MODES];\n",
            "  HARD_REG_SET\n    x_ira_exclude_class_mode_regs\
             [MAX_REG_CLASSES][NUM_MACHINE_MODES];\n",
        ),
    ] {
        edits.push(Edit::Anchored {
            file: file.into(),
            anchor: Anchor::once(identifier, old_line),
            operation: Operation::Replace(new_lines.to_string()),
        });
    }

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-maxima.h"),
                "Merge the register class counts.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                Some("MAX_REG_CLASSES"),
                "New superset macro.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                Some("FIRST_PSEUDO_REGISTER, N_REG_CLASSES"),
                "Become the runtime counts in multi-target host \
                 code.",
            ),
            LogEntry::new(
                "gcc/genmt-maxima.cc",
                Some("main"),
                "Print N_REG_CLASSES.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_first_pseudo_register, mt_n_reg_classes"),
                "New variables, seeded with the primary's \
                 constants.",
            ),
            LogEntry::new(
                "gcc/builtins.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/caller-save.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/df-scan.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/dwarf2cfi.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/gcse.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/haifa-sched.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira-build.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira-color.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira-costs.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira-emit.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira-int.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira-lives.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/ira.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/loop-invariant.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/lra-assigns.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/lra-eliminations.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/lra-int.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/lra-lives.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/postreload.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/regcprop.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/regrename.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/regs.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/reload.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/rtl.h",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/sched-deps.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/sel-sched.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/var-tracking.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/reginfo.cc",
                Some("N_REG_INTS"),
                "Compute from MAX_HARD_REGISTERS; size the \
                 register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/compare-elim.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/cselib.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/lra.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/reg-stack.cc",
                None,
                "Size register-indexed arrays with the superset macros.",
            ),
            LogEntry::new(
                "gcc/varasm.cc",
                None,
                "Assert against MAX_HARD_REGISTERS.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/9-register-constants".into(),
        title: "Give host code runtime register counts".into(),
        body: vec![
            "Core code iterates hard registers and register classes \
             with FIRST_PSEUDO_REGISTER and N_REG_CLASSES bounds \
             compiled from the primary's macros, and a secondary \
             may well have more of either — an activated backend \
             would see its upper registers simply never visited. In \
             a multi-target build the two names now expand, for \
             host code only, to runtime counts that activation \
             installs; target code and the generator programs keep \
             their native constants, and every structure dimension \
             moves to the MAX_HARD_REGISTERS and new \
             MAX_REG_CLASSES superset macros, which a single-target \
             build defines as exactly the native constants."
                .to_string(),
            "The rows and bits between an active target's counts \
             and the superset stay zero, exactly as the \
             MAX_HARD_REGISTERS commit established for the hard \
             register sets."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "there should be no space before a left square bracket"
                .into(),
            "there should be exactly one space between function \
             name and parenthesis"
                .into(),
        ],
    }
}

/// Commit 10: each backend carries its register information — the
/// initializer tables reginfo.cc read from the primary's macros, plus
/// REGNO_REG_CLASS — captured per target by a new unit compiled in
/// the target's own header context, and installed at activation.
fn register_tables_commit() -> CommitPlan {
    let header = Edit::NewFile {
        path: "gcc/register-tables.h".into(),
        contents: include_str!("../../templates/gcc/register-tables.h")
            .to_string(),
    };
    let unit = Edit::NewFile {
        path: "gcc/target-register-tables.cc".into(),
        contents: include_str!(
            "../../templates/gcc/target-register-tables.cc"
        )
        .to_string(),
    };

    let objects_entry = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c10-objects",
            "  target-backend-def.o \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  target-backend-def.o \\\n",
                "  target-register-tables.o \\\n",
            )
            .to_string(),
        ),
    };

    let backend_link = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c10-backend-link",
            "\ttarget-backend-def.o $(mt_backend_objects) \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\ttarget-backend-def.o target-register-tables.o \\\n",
                "\t$(mt_backend_objects) \\\n",
            )
            .to_string(),
        ),
    };

    let blob_entry = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c10-blob-object",
            "\tmt-$(mt_tag)/insn-modes-adjust.o \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\tmt-$(mt_tag)/insn-modes-adjust.o \\\n",
                "\tmt-$(mt_tag)/target-register-tables.o \\\n",
            )
            .to_string(),
        ),
    };

    let unit_rule = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c10-unit-rule",
            "\t  -Dadjust_mode_mask=mt_$*_adjust_mode_mask -o $@ $<\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t  -Dadjust_mode_mask=mt_$*_adjust_mode_mask -o $@ \
                 $<\n",
                "\n",
                "$(multi_target_tags:%=mt-%/target-register-tables.o):\
                 \\\n",
                "  mt-%/target-register-tables.o: \
                 $(srcdir)/target-register-tables.cc \\\n",
                "  $(srcdir)/register-tables.h $(CONFIG_H) \
                 tree-check.h all-tree.def \\\n",
                "  gtype-desc.h genrtl.h \
                 $(mt_target_code_headers_all)\n",
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                 $(mt_host_context_flags) \\\n",
                "\t  -I mt-$* $(ALL_CPPFLAGS) \\\n",
                "\t  -Dtarget_register_tables=\
                 mt_$*_target_register_tables \\\n",
                "\t  -Dtarget_regno_reg_class=\
                 mt_$*_target_regno_reg_class \\\n",
                "\t  -o $@ $<\n",
            )
            .to_string(),
        ),
    };

    let backend_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c10-backend-field",
            concat!(
                "  const struct ggc_root_tab *const *gt_ggc_roots;\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  const struct ggc_root_tab *const *gt_ggc_roots;\n",
                "\n",
                "  /* The target's register information \
                 (target-register-tables.cc),\n",
                "     read from its macros inside its own header \
                 context.  */\n",
                "  const struct mt_register_tables \
                 *register_tables;\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let backend_forward = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c10-backend-forward",
            "struct ggc_root_tab;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "struct ggc_root_tab;\n",
                "struct mt_register_tables;\n",
            )
            .to_string(),
        ),
    };

    let descriptor_extern = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c10-descriptor-extern",
            concat!(
                "# define MT_BACKEND_GT_ROOTS_REF NULL\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# define MT_BACKEND_GT_ROOTS_REF NULL\n",
                "#endif\n",
                "\n",
                "/* The target's register information \
                 (target-register-tables.cc).  */\n",
                "extern const struct mt_register_tables\n",
                "  MT_RENAMED (target_register_tables);\n",
            )
            .to_string(),
        ),
    };

    let descriptor_bind = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c10-descriptor-bind",
            concat!(
                "  MT_BACKEND_GT_ROOTS_REF\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  MT_BACKEND_GT_ROOTS_REF,\n",
                "  &MT_RENAMED (target_register_tables)\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c10-descriptor-include",
            "#include \"ggc.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"ggc.h\"\n",
                "#include \"register-tables.h\"\n",
            )
            .to_string(),
        ),
    };

    let defaults_regno_class = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c10-defaults-regno-class",
            concat!(
                "#undef N_REG_CLASSES\n",
                "#define N_REG_CLASSES mt_n_reg_classes\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef N_REG_CLASSES\n",
                "#define N_REG_CLASSES mt_n_reg_classes\n",
                "extern int (*mt_regno_reg_class) (unsigned int);\n",
                "#undef REGNO_REG_CLASS\n",
                "#define REGNO_REG_CLASS(REGNO) \\\n",
                "  ((enum reg_class) mt_regno_reg_class (REGNO))\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let registry_includes = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c10-registry-includes",
            "#include \"mode-tables.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"mode-tables.h\"\n",
                "#include \"register-tables.h\"\n",
                "#include \"rtl.h\"\n",
            )
            .to_string(),
        ),
    };

    let registry_seed = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c10-registry-seed",
            concat!(
                "unsigned int mt_first_pseudo_register = \
                 FIRST_PSEUDO_REGISTER;\n",
                "int mt_n_reg_classes = N_REG_CLASSES;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "unsigned int mt_first_pseudo_register = \
                 FIRST_PSEUDO_REGISTER;\n",
                "int mt_n_reg_classes = N_REG_CLASSES;\n",
                "\n",
                "/* REGNO_REG_CLASS for host code; see defaults.h.  \
                 The seed is the\n",
                "   primary's own copy.  */\n",
                "extern int target_regno_reg_class (unsigned int);\n",
                "int (*mt_regno_reg_class) (unsigned int) = \
                 target_regno_reg_class;\n",
            )
            .to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c10-registry-install",
            concat!(
                "\tggc_register_root_tab (*table);\n",
                "    }\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tggc_register_root_tab (*table);\n",
                "    }\n",
                "\n",
                "  mt_first_pseudo_register\n",
                "    = backend->register_tables->\
                 x_first_pseudo_register;\n",
                "  mt_n_reg_classes = \
                 backend->register_tables->x_n_reg_classes;\n",
                "  mt_regno_reg_class = \
                 backend->register_tables->x_regno_reg_class;\n",
                "\n",
                "  /* Register usage was initialized from the \
                 primary during\n",
                "     general_init; redo it from the tables just \
                 installed.  The\n",
                "     switches that may override it have not been \
                 decoded yet.  */\n",
                "  init_reg_sets ();\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let names_declaration = Edit::Anchored {
        file: "gcc/hard-reg-set.h".into(),
        anchor: Anchor::once(
            "p08c10-names-declaration",
            "extern const char * reg_class_names[];\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "/* The active target's class names; installed with \
                 its register\n",
                "   tables.  */\n",
                "extern const char *const *reg_class_names;\n",
                "#else\n",
                "extern const char * reg_class_names[];\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let names_definition = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c10-names-definition",
            concat!(
                "/* Array containing all of the register class \
                 names.  */\n",
                "const char * reg_class_names[] = REG_CLASS_NAMES;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Array containing all of the register class \
                 names.  */\n",
                "#if ENABLE_MULTI_TARGET\n",
                "static const char *const initial_reg_class_names[]\n",
                "  = REG_CLASS_NAMES;\n",
                "const char *const *reg_class_names = \
                 initial_reg_class_names;\n",
                "#else\n",
                "const char * reg_class_names[] = REG_CLASS_NAMES;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let reginfo_includes = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c10-reginfo-includes",
            "#include \"regs.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"regs.h\"\n",
                "#include \"target-backend.h\"\n",
                "#include \"register-tables.h\"\n",
            )
            .to_string(),
        ),
    };

    let init_body = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c10-init-body",
            concat!(
                "  /* First copy the register information from the \
                 initial int form into\n",
                "     the regsets.  */\n",
                "\n",
                "  for (i = 0; i < N_REG_CLASSES; i++)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  /* Read the ACTIVE target's tables; the initial \
                 tables above are\n",
                "     only ever the primary's.  */\n",
                "  const struct mt_register_tables *tables\n",
                "    = this_target_backend->register_tables;\n",
                "  int registers = (int) \
                 tables->x_first_pseudo_register;\n",
                "\n",
                "  for (i = 0; i < tables->x_n_reg_classes; i++)\n",
                "    {\n",
                "      CLEAR_HARD_REG_SET (reg_class_contents[i]);\n",
                "\n",
                "      /* Note that this hard-codes 32, not \
                 HOST_BITS_PER_INT.  */\n",
                "      for (j = 0; j < registers; j++)\n",
                "\tif (tables->x_reg_class_contents[i * \
                 tables->x_n_reg_ints + j / 32]\n",
                "\t    & ((unsigned) 1 << (j % 32)))\n",
                "\t  SET_HARD_REG_BIT (reg_class_contents[i], j);\n",
                "    }\n",
                "  for (; i < MAX_REG_CLASSES; i++)\n",
                "    CLEAR_HARD_REG_SET (reg_class_contents[i]);\n",
                "\n",
                "  memset (fixed_regs, 0, sizeof fixed_regs);\n",
                "  memset (call_used_regs, 0, sizeof \
                 call_used_regs);\n",
                "  memcpy (fixed_regs, tables->x_fixed_regs, \
                 registers);\n",
                "  memcpy (call_used_regs, tables->x_call_used_regs, \
                 registers);\n",
                "  if (tables->x_reg_alloc_order != NULL)\n",
                "    memcpy (reg_alloc_order, \
                 tables->x_reg_alloc_order,\n",
                "\t    registers * sizeof (int));\n",
                "  else\n",
                "    for (i = 0; i < registers; i++)\n",
                "      reg_alloc_order[i] = i;\n",
                "  for (i = 0; i < registers; i++)\n",
                "    reg_names[i] = tables->x_reg_names[i];\n",
                "  for (; i < MAX_HARD_REGISTERS; i++)\n",
                "    reg_names[i] = \"\";\n",
                "  reg_class_names = tables->x_reg_class_names;\n",
                "#else\n",
                "  /* First copy the register information from the \
                 initial int form into\n",
                "     the regsets.  */\n",
                "\n",
                "  for (i = 0; i < N_REG_CLASSES; i++)\n",
            )
            .to_string(),
        ),
    };

    let init_body_close = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c10-init-body-close",
            concat!(
                "  memcpy (reg_names, initial_reg_names, sizeof \
                 initial_reg_names);\n",
                "\n",
                "  SET_HARD_REG_SET (accessible_reg_set);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  memcpy (reg_names, initial_reg_names, sizeof \
                 initial_reg_names);\n",
                "#endif\n",
                "\n",
                "  SET_HARD_REG_SET (accessible_reg_set);\n",
            )
            .to_string(),
        ),
    };

    let initial_tables_guard = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c10-initial-guard",
            "/* Used to initialize reg_alloc_order.  */\n",
        ),
        operation: Operation::Replace(
            concat!(
                "/* In a multi-target build these initial tables — \
                 the primary's —\n",
                "   only boot the runtime copies; init_reg_sets \
                 reads the active\n",
                "   target's own tables (register-tables.h).  */\n",
                "#if !ENABLE_MULTI_TARGET\n",
                "/* Used to initialize reg_alloc_order.  */\n",
            )
            .to_string(),
        ),
    };

    let initial_tables_guard_close = Edit::Anchored {
        file: "gcc/reginfo.cc".into(),
        anchor: Anchor::once(
            "p08c10-initial-guard-close",
            concat!(
                "/* Array containing all of the register names.  */\n",
                "static const char *const initial_reg_names[] = \
                 REGISTER_NAMES;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Array containing all of the register names.  */\n",
                "static const char *const initial_reg_names[] = \
                 REGISTER_NAMES;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            header,
            unit,
            objects_entry,
            backend_link,
            blob_entry,
            unit_rule,
            backend_forward,
            backend_field,
            descriptor_include,
            descriptor_extern,
            descriptor_bind,
            defaults_regno_class,
            registry_includes,
            registry_seed,
            registry_install,
            names_declaration,
            reginfo_includes,
            initial_tables_guard,
            initial_tables_guard_close,
            names_definition,
            init_body,
            init_body_close,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("OBJS"),
                "Add target-register-tables.o.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/target-register-tables.o"),
                "New rule; link it into each blob.",
            ),
            LogEntry::new(
                "gcc/register-tables.h",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add register_tables.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Bind it.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                Some("REGNO_REG_CLASS"),
                "Route through the active target in multi-target \
                 host code.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_regno_reg_class"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("install_target_backend"),
                "Install the register counts and REGNO_REG_CLASS; \
                 rerun init_reg_sets.",
            ),
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("reg_class_names"),
                "An installable pointer in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/reginfo.cc",
                Some("init_reg_sets"),
                "Read the active target's tables in multi-target \
                 builds; compile the initial tables out.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/10-register-tables".into(),
        title: "Give each backend its register information".into(),
        body: vec![
            "The register information the compiler boots from — \
             FIXED_REGISTERS, CALL_USED_REGISTERS, \
             REG_CLASS_CONTENTS, REG_ALLOC_ORDER, the register and \
             class names, and REGNO_REG_CLASS — lived in initializer \
             tables reginfo.cc compiled from the primary's macros. A \
             new unit, compiled once per enabled target inside the \
             target's own header context and under its symbol \
             renames, captures them into a descriptor-visible \
             structure; installation copies the counts, repoints \
             REGNO_REG_CLASS, and reruns init_reg_sets from the \
             installed tables, before any option is decoded."
                .to_string(),
            "An empty REG_ALLOC_ORDER, and a missing one, both mean \
             register number order, which the initialization now \
             spells out. A single-target build compiles the unit for \
             its one target but keeps reading the macros directly; \
             its behavior is unchanged."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "dot, space, space, end of comment".into(),
        ],
    }
}

/// Commit 11: cfun->machine belongs to the port, but the host's
/// generated walkers mark it with the primary's layout. Under a new
/// gengtype --mt-thunk flag the wrapper macros of the main run route
/// the type's markers through the registry to the active backend's
/// own renamed walker, aggregated per tag like the GTY roots.
fn machine_thunk_commit() -> CommitPlan {
    let gengtype_variable = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p08c11-gengtype-variable",
            "static const char *mt_prefix_string;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "static const char *mt_prefix_string;\n",
                "\n",
                "/* The one type whose markers route through the \
                 multi-target\n",
                "   backend registry; see --mt-thunk.  */\n",
                "static const char *mt_thunk_type_string;\n",
            )
            .to_string(),
        ),
    };

    let gengtype_option = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p08c11-gengtype-option",
            "  {\"mt-prefix\", required_argument, NULL, 'm'},\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  {\"mt-prefix\", required_argument, NULL, 'm'},\n",
                "  {\"mt-thunk\", required_argument, NULL, 'k'},\n",
            )
            .to_string(),
        ),
    };

    let gengtype_getopt = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p08c11-gengtype-getopt",
            "\"hVvdP:S:B:I:w:r:Dm:\"",
        ),
        operation: Operation::Replace(
            "\"hVvdP:S:B:I:w:r:Dm:k:\"".to_string(),
        ),
    };

    let gengtype_case = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p08c11-gengtype-case",
            concat!(
                "\tcase 'm':\t\t/* --mt-prefix */\n",
                "\t  if (optarg)\n",
                "\t    mt_prefix_string = optarg;\n",
                "\t  else\n",
                "\t    fatal (\"missing multi-target prefix\");\n",
                "\t  break;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tcase 'm':\t\t/* --mt-prefix */\n",
                "\t  if (optarg)\n",
                "\t    mt_prefix_string = optarg;\n",
                "\t  else\n",
                "\t    fatal (\"missing multi-target prefix\");\n",
                "\t  break;\n",
                "\tcase 'k':\t\t/* --mt-thunk */\n",
                "\t  if (optarg)\n",
                "\t    mt_thunk_type_string = optarg;\n",
                "\t  else\n",
                "\t    fatal (\"missing multi-target thunk type\");\n",
                "\t  break;\n",
            )
            .to_string(),
        ),
    };

    let gengtype_emission = Edit::Anchored {
        file: "gcc/gengtype.cc".into(),
        anchor: Anchor::once(
            "p08c11-gengtype-emission",
            r##"	oprintf (output_header, "#define gt_%s_", wtd->prefix);
	output_mangled_typename (output_header, s);
	oprintf (output_header, "(X) do { \\\n");
	oprintf (output_header,
		 "  if ((intptr_t)(X) != 0) gt_%sx_%s (X);\\\n",
		 wtd->prefix, s_id_for_tag);
	oprintf (output_header, "  } while (0)\n");
"##,
        ),
        operation: Operation::Replace(
            r##"	if (mt_prefix_string != NULL)
	  {
	    /* The main run's header is read alongside this one and
	       may define the wrapper already — machine_function's
	       routes through the registry; this run's local marker
	       takes over.  */
	    oprintf (output_header, "#undef gt_%s_", wtd->prefix);
	    output_mangled_typename (output_header, s);
	    oprintf (output_header, "\n");
	  }
	oprintf (output_header, "#define gt_%s_", wtd->prefix);
	output_mangled_typename (output_header, s);
	oprintf (output_header, "(X) do { \\\n");
	if (mt_thunk_type_string != NULL
	    && strcmp (s->u.s.tag, mt_thunk_type_string) == 0)
	  {
	    /* The type belongs to the active target; its markers
	       route through the backend registry.  */
	    oprintf (output_header,
		     "  if ((intptr_t)(X) != 0) mt_active_%sx_%s (X);\\\n",
		     wtd->prefix, s_id_for_tag);
	    oprintf (output_header, "  } while (0)\n");
	    oprintf (output_header,
		     "extern void mt_active_%sx_%s (void *);\n",
		     wtd->prefix, s_id_for_tag);
	  }
	else
	  {
	    oprintf (output_header,
		     "  if ((intptr_t)(X) != 0) gt_%sx_%s (X);\\\n",
		     wtd->prefix, s_id_for_tag);
	    oprintf (output_header, "  } while (0)\n");
	  }
"##.to_string(),
        ),
    };

    let makefile_gtype = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c11-makefile-gtype",
            concat!(
                "\t$(RUN_GEN) build/gengtype$(build_exeext) \
                 $(GENGTYPE_FLAGS) \\\n",
                "                    -r gtype.state\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t$(RUN_GEN) build/gengtype$(build_exeext) \
                 $(GENGTYPE_FLAGS) \\\n",
                "                    $(if $(multi_target_tags),\
                 --mt-thunk=machine_function) \\\n",
                "                    -r gtype.state\n",
            )
            .to_string(),
        ),
    };

    let makefile_machine_sed = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c11-makefile-machine-sed",
            concat!(
                "mt_gt_root_sed = s/^.*ggc_root_tab \\\n",
                "  \\(gt_ggc_r_[a-z0-9_]*\\).*/MT_GT_ROOT_TAB \
                 (\\1)/p\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "mt_gt_root_sed = s/^.*ggc_root_tab \\\n",
                "  \\(gt_ggc_r_[a-z0-9_]*\\).*/MT_GT_ROOT_TAB \
                 (\\1)/p\n",
                "\n",
                "# The tag's renamed machine_function marker, when \
                 the port\n",
                "# has one.\n",
                "mt_gt_machine_sed = s/^\\#define \
                 gt_ggc_mx_machine_function /\\#define \\\n",
                "  MT_GT_MACHINE_FUNCTION_GGC_MX /p\n",
            )
            .to_string(),
        ),
    };

    let makefile_machine_emit = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c11-makefile-machine-emit",
            concat!(
                "\tsed -n '$(mt_gt_root_sed)' mt-$*/gt-*.h \\\n",
                "\t  > tmp-mt-$*-gt-roots.h\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\tsed -n '$(mt_gt_root_sed)' mt-$*/gt-*.h \\\n",
                "\t  > tmp-mt-$*-gt-roots.h\n",
                "\tsed -n '$(mt_gt_machine_sed)' mt-$*/gt-*.h \\\n",
                "\t  >> tmp-mt-$*-gt-roots.h\n",
            )
            .to_string(),
        ),
    };

    let backend_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c11-backend-fields",
            concat!(
                "  const struct mt_register_tables \
                 *register_tables;\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  const struct mt_register_tables \
                 *register_tables;\n",
                "\n",
                "  /* The port-owned machine_function markers \
                 (per-target gengtype\n",
                "     outputs); null when the port has no \
                 machine_function, and the\n",
                "     PCH walker is null for secondaries until PCH \
                 carries target\n",
                "     identity.  */\n",
                "  void (*x_ggc_mx_machine_function) (void *);\n",
                "  void (*x_pch_nx_machine_function) (void *);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_machine = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c11-descriptor-machine",
            concat!(
                "extern const struct mt_register_tables\n",
                "  MT_RENAMED (target_register_tables);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "extern const struct mt_register_tables\n",
                "  MT_RENAMED (target_register_tables);\n",
                "\n",
                "/* The port's machine_function markers.  A \
                 secondary's aggregation\n",
                "   header names its renamed marker; the primary's \
                 are the host's\n",
                "   own, whose presence the generated wrapper macro \
                 signals.  In a\n",
                "   multi-target build the primary must define \
                 machine_function\n",
                "   whenever any enabled target does, or the field \
                 walk of struct\n",
                "   function omits it.  */\n",
                "#include \"gtype-desc.h\"\n",
                "#if defined (MT_BACKEND_PREFIX) && defined \
                 (MT_TARGETM_RENAMED)\n",
                "# ifdef MT_GT_MACHINE_FUNCTION_GGC_MX\n",
                "extern void MT_GT_MACHINE_FUNCTION_GGC_MX \
                 (void *);\n",
                "#  define MT_BACKEND_MACHINE_GGC_MX \
                 MT_GT_MACHINE_FUNCTION_GGC_MX\n",
                "# else\n",
                "#  define MT_BACKEND_MACHINE_GGC_MX NULL\n",
                "# endif\n",
                "# define MT_BACKEND_MACHINE_PCH_NX NULL\n",
                "#elif defined (gt_ggc_m_16machine_function)\n",
                "# define MT_BACKEND_MACHINE_GGC_MX \
                 gt_ggc_mx_machine_function\n",
                "# define MT_BACKEND_MACHINE_PCH_NX \
                 gt_pch_nx_machine_function\n",
                "#else\n",
                "# define MT_BACKEND_MACHINE_GGC_MX NULL\n",
                "# define MT_BACKEND_MACHINE_PCH_NX NULL\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let descriptor_bind = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c11-descriptor-bind",
            concat!(
                "  &MT_RENAMED (target_register_tables)\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  &MT_RENAMED (target_register_tables),\n",
                "  MT_BACKEND_MACHINE_GGC_MX,\n",
                "  MT_BACKEND_MACHINE_PCH_NX\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let registry_thunks = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c11-registry-thunks",
            concat!(
                "  init_reg_sets ();\n",
                "}\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  init_reg_sets ();\n",
                "}\n",
                "\n",
                "/* cfun->machine belongs to the port; the generated \
                 wrapper macros\n",
                "   of a multi-target build route its markers here \
                 (gengtype's\n",
                "   --mt-thunk).  The wrappers only call on non-null \
                 pointers, so a\n",
                "   port with no machine_function never arrives \
                 here.  */\n",
                "\n",
                "void\n",
                "mt_active_ggc_mx_machine_function (void *x_p)\n",
                "{\n",
                "  gcc_assert \
                 (this_target_backend->x_ggc_mx_machine_function\n",
                "\t      != NULL);\n",
                "  this_target_backend->x_ggc_mx_machine_function \
                 (x_p);\n",
                "}\n",
                "\n",
                "void\n",
                "mt_active_pch_nx_machine_function (void *x_p)\n",
                "{\n",
                "  gcc_assert \
                 (this_target_backend->x_pch_nx_machine_function\n",
                "\t      != NULL);\n",
                "  this_target_backend->x_pch_nx_machine_function \
                 (x_p);\n",
                "}\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            gengtype_variable,
            gengtype_option,
            gengtype_getopt,
            gengtype_case,
            gengtype_emission,
            makefile_gtype,
            makefile_machine_sed,
            makefile_machine_emit,
            backend_fields,
            descriptor_machine,
            descriptor_bind,
            registry_thunks,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-gtype"),
                "Pass --mt-thunk=machine_function in multi-target \
                 builds.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_gt_machine_sed"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/mt-gt-roots.h"),
                "Also name the tag's renamed machine_function \
                 marker.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("mt_thunk_type_string"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("main"),
                "Parse --mt-thunk.",
            ),
            LogEntry::new(
                "gcc/gengtype.cc",
                Some("write_types"),
                "Route the flagged type's wrapper macros through \
                 the registry thunks.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the machine_function markers.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Bind them.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_ggc_mx_machine_function, \
                      mt_active_pch_nx_machine_function"),
                "New functions.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/11-machine-function".into(),
        title: "Mark machine_function through the active backend"
            .into(),
        body: vec![
            "cfun->machine points at a type each port defines for \
             itself, and the host's generated walker marks it with \
             the primary's layout — an activated secondary's \
             machine_function would be walked as the primary's. \
             Under a new gengtype --mt-thunk flag, the main run's \
             wrapper macros for the type route through registry \
             thunks to the active backend's walker: the primary \
             binds the host's own, and a secondary binds the \
             renamed walker its plugin outputs define, named by the \
             same generated per-tag aggregation header as the GTY \
             roots. A port with no machine_function binds null and \
             is never reached, since the wrappers skip null \
             pointers."
                .to_string(),
            "The PCH walker of a secondary stays null until PCH \
             carries target identity; the primary's PCH path is \
             unchanged. A single-target build passes no flag and \
             its generated output is untouched."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "dot, space, space, end of comment".into(),
        ],
    }
}

/// Commit 12: the fence lifts — a secondary backend's activation
/// installs its descriptor surface exactly as the primary's does.
fn fence_lift_commit() -> CommitPlan {
    let lift = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c12-fence-lift",
            concat!(
                "  /* The installation of a secondary backend's \
                 surface lands with the\n",
                "     activation machinery proper.  */\n",
                "  fatal_error (UNKNOWN_LOCATION,\n",
                "\t       \"activation of the secondary target %qs \
                 is not yet\"\n",
                "\t       \" implemented\", by_triple);\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  install_target_backend (backend);\n",
                "#else\n",
                "  /* A single-target build knows only the \
                 configured target; the\n",
                "     registry never lists another.  */\n",
                "  gcc_unreachable ();\n",
                "#endif\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![lift],
        log: vec![
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("activate_target_backend"),
                "Install secondary backends instead of the staged \
                 error.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/12-activate-secondaries".into(),
        title: "Activate secondary backends".into(),
        body: vec![
            "Everything a secondary needs at activation now travels \
             with its descriptor: the hook vectors, the option \
             tables and state images, the machine mode values and \
             adjustments, the GTY roots, the register information \
             and the machine_function markers. The staged error \
             gives way to the same installation the primary takes, \
             run before option decoding; a single-target registry \
             never lists a second entry, so that path is \
             unreachable there."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 13: one option sentinel space for every context. Each
/// target's options.h ended its enum at its own count, so N_OPTS and
/// the OPT_SPECIAL_* values baked into host code disagreed with the
/// values a secondary's table rows carry.
fn option_sentinel_commit() -> CommitPlan {
    let opth = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p08c13-opth",
            "print \"  N_OPTS,\"\nprint \"  OPT_SPECIAL_unknown,\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "if (mt_pin_sentinel != \"\") {\n",
                "\t# Every context of a multi-target build shares \
                 one sentinel\n",
                "\t# space above any target's option count.\n",
                "\tprint \"  N_OPTS_REAL,\"\n",
                "\tprint \"  N_OPTS = 28672,\"\n",
                "} else\n",
                "\tprint \"  N_OPTS,\"\n",
                "print \"  OPT_SPECIAL_unknown,\"\n",
            )
            .to_string(),
        ),
    };
    let optc = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p08c13-optc",
            "print \"const unsigned int cl_options_count = \
             N_OPTS;\\n\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "if (mt_pin_sentinel != \"\")\n",
                "\tprint \"const unsigned int cl_options_count = \
                 N_OPTS_REAL;\\n\"\n",
                "else\n",
                "\tprint \"const unsigned int cl_options_count = \
                 N_OPTS;\\n\"\n",
            )
            .to_string(),
        ),
    };
    let host_optc = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c13-host-optc",
            "\t       -v multi_target=\"$(multi_target_triples)\" \
             < $< > $@\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t       -v multi_target=\
                 \"$(multi_target_triples)\" \\\n",
                "\t       $(if $(multi_target_tags),\
                 -v mt_pin_sentinel=1) < $< > $@\n",
            )
            .to_string(),
        ),
    };
    let host_opth = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c13-host-opth",
            "\t       -f $(srcdir)/opth-gen.awk \\\n\t       < $< > \
             tmp-options.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t       -f $(srcdir)/opth-gen.awk \\\n",
                "\t       $(if $(multi_target_tags),\
                 -v mt_pin_sentinel=1) \\\n",
                "\t       < $< > tmp-options.h\n",
            )
            .to_string(),
        ),
    };
    let tag_opth = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c13-tag-opth",
            "\t  -f $(srcdir)/opth-gen.awk \\\n\t  < mt-$*/\
             optionlist > tmp-mt-$*-options.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t  -f $(srcdir)/opth-gen.awk \\\n",
                "\t  -v mt_pin_sentinel=1 \\\n",
                "\t  < mt-$*/optionlist > tmp-mt-$*-options.h\n",
            )
            .to_string(),
        ),
    };
    let tag_optc = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c13-tag-optc",
            "\t  -f $(srcdir)/optc-gen.awk -v mt_prefix=mt_$*_ \
             \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t  -f $(srcdir)/optc-gen.awk -v mt_prefix=mt_$*_ \
                 \\\n",
                "\t  -v mt_pin_sentinel=1 \\\n",
            )
            .to_string(),
        ),
    };

    let chain_walk = Edit::Anchored {
        file: "gcc/opts-common.cc".into(),
        anchor: Anchor::once(
            "p08c13-chain-walk",
            r##"      /* Try the next possibility.  This is cl_options_count if there
	 are no more.  */
      mn = opt->back_chain;
    }
  while (mn != cl_options_count);
"##,
        ),
        operation: Operation::Replace(
            r##"      /* Try the next possibility.  This is N_OPTS - the shared
	 sentinel of a multi-target build - if there are no more.  */
      mn = opt->back_chain;
    }
  while (mn != N_OPTS);
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![opth, optc, host_optc, host_opth, tag_opth,
                    tag_optc, chain_walk],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-options, s-options-h, mt-%/options.h, \
                      mt-%/s-options"),
                "Pass mt_pin_sentinel in multi-target builds.",
            ),
            LogEntry::new(
                "gcc/opts-common.cc",
                Some("find_opt"),
                "Back chains terminate at the N_OPTS sentinel, not \
                 the active table's count.",
            ),
            LogEntry::new(
                "gcc/opth-gen.awk",
                None,
                "Under mt_pin_sentinel, pin N_OPTS and the \
                 OPT_SPECIAL_* values above any target's count; \
                 N_OPTS_REAL keeps the real count.",
            ),
            LogEntry::new(
                "gcc/optc-gen.awk",
                None,
                "Count options with N_OPTS_REAL under \
                 mt_pin_sentinel.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/13-option-sentinel".into(),
        title: "Share one option sentinel space between targets"
            .into(),
        body: vec![
            "A table row spells \"no alias\" as N_OPTS, and the \
             OPT_SPECIAL_* codes follow it — values host code bakes \
             from the primary's enum while each blob's rows carry \
             its own: an activated secondary's every plain option \
             looked like an alias to a garbage row. In a \
             multi-target build every options.h now pins N_OPTS at \
             one value above any target's count — the specials \
             follow uniformly, and the real count keeps flowing \
             through cl_options_count via N_OPTS_REAL. Single-target \
             output is untouched."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 14: host code queries modes the union defines but the
/// active target lacks; their table rows are zero and their real
/// format null. Guard the query sites with mode_present_p as they
/// surface.
fn absent_mode_guards_commit() -> CommitPlan {
    let floatn_first = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c14-floatn-first",
            r##"      if (cand1.exists (&mode)
	  && REAL_MODE_FORMAT (mode)->ieee_bits > n
"##,
        ),
        operation: Operation::Replace(
            r##"      if (cand1.exists (&mode)
	  && mode_present_p (mode)
	  && REAL_MODE_FORMAT (mode)->ieee_bits > n
"##.to_string(),
        ),
    };
    let floatn_second = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c14-floatn-second",
            r##"      if (cand2.exists (&mode)
	  && REAL_MODE_FORMAT (mode)->ieee_bits > n
"##,
        ),
        operation: Operation::Replace(
            r##"      if (cand2.exists (&mode)
	  && mode_present_p (mode)
	  && REAL_MODE_FORMAT (mode)->ieee_bits > n
"##.to_string(),
        ),
    };

    let floatn_plain = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c14-floatn-plain",
            r##"      if (cand.exists (&mode)
	  && REAL_MODE_FORMAT (mode)->ieee_bits == n
"##,
        ),
        operation: Operation::Replace(
            r##"      if (cand.exists (&mode)
	  && mode_present_p (mode)
	  && REAL_MODE_FORMAT (mode)->ieee_bits == n
"##.to_string(),
        ),
    };

    let complex_loop = Edit::Anchored {
        file: "gcc/tree.cc".into(),
        anchor: Anchor::once(
            "p08c14-complex-loop",
            r##"	type = lang_hooks.types.type_for_mode ((machine_mode) mode, 0);
	if (type == NULL)
	  continue;
"##,
        ),
        operation: Operation::Replace(
            r##"	if (!mode_present_p ((machine_mode) mode))
	  continue;
	type = lang_hooks.types.type_for_mode ((machine_mode) mode, 0);
	if (type == NULL)
	  continue;
"##.to_string(),
        ),
    };
    let transform = Transform {
        edits: vec![floatn_first, floatn_second, floatn_plain,
                    complex_loop],
        log: vec![
            LogEntry::new(
                "gcc/tree.cc",
                Some("build_common_builtin_nodes"),
                "Skip complex modes the active target lacks.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_floatn_mode"),
                "Skip candidate modes the active target lacks.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/14-absent-mode-guards".into(),
        title: "Skip absent modes in the floatn queries".into(),
        body: vec![
            "Host code of a multi-target build sees HAVE_<mode> for \
             every mode of the union, and the active target answers \
             zero rows - and a null real format - for the ones it \
             lacks: default_floatn_mode dereferenced the format of a \
             candidate the primary contributed. mode_present_p, \
             constant true in a single-target build, guards the \
             candidates."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 15: a port reads its generated insn_data table directly;
/// in a secondary blob that name bound the host's table. It joins
/// the secondary tm.h rename list.
fn insn_data_rename_commit() -> CommitPlan {
    let rename = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c15-rename",
            concat!(
                "\t  for mt_name in targetm targetm_common \\\n",
                "\t    ms_va_list_type_node linux_libc_has_function \
                 \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t  for mt_name in targetm targetm_common \
                 insn_data \\\n",
                "\t    ms_va_list_type_node linux_libc_has_function \
                 \\\n",
            )
            .to_string(),
        ),
    };
    let field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c15-field",
            "  const struct insn_data_d *insn_data;\n",
        ),
        operation: Operation::Replace(
            "  const struct insn_data_d *x_insn_data;\n".to_string(),
        ),
    };
    let route = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p08c15-route",
            "#define insn_data (this_target_backend->insn_data)\n",
        ),
        operation: Operation::Replace(
            "#define insn_data (this_target_backend->x_insn_data)\n"
                .to_string(),
        ),
    };
    let transform = Transform {
        edits: vec![rename, field, route],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/cs-tm.h"),
                "Rename insn_data for secondary port code.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "The table field becomes x_insn_data; the rename \
                 rewrote the member in secondary contexts.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                None,
                "Route through the renamed field.",
            ),
        ],
    };
    CommitPlan {
        slug: "p08-activate/15-insn-data-rename".into(),
        title: "Give secondary port code its own insn_data".into(),
        body: vec![
            "Port code indexes insn_data with its own insn codes, \
             and a secondary blob's reference bound the host's \
             table: aarch64's builtin setup walked i386's rows. The \
             name joins the secondary tm.h renames, binding each \
             blob's own generated table; the primary and \
             single-target builds bind exactly what they always \
             did."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 16: runtime-valued target macros are expressions over the
/// decoded option state on many ports, compiled into host code at
/// the primary's field offsets. Each target exports them as
/// callables; multi-target host code reads the C type sizes from the
/// active target's. The remaining captured scalars flip in later
/// commits, each with its own conversion sweep.
fn target_scalars_commit() -> CommitPlan {
    let header = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c16-header",
            r##"struct mt_register_tables
{
"##,
        ),
        operation: Operation::Replace(
            r##"/* Runtime-valued target macros host code must read from the ACTIVE
   target: on many ports these are expressions over the decoded
   option state, at the port's own field offsets, so each entry is a
   callable evaluated inside the target's context.  The mode-valued
   entries return the union mode number.  */

struct mt_target_scalars
{
  int (*x_char_type_size) (void);
  int (*x_short_type_size) (void);
  int (*x_int_type_size) (void);
  int (*x_long_type_size) (void);
  int (*x_long_long_type_size) (void);
  int (*x_pointer_size) (void);
  int (*x_units_per_word) (void);
  int (*x_bits_per_word) (void);
  int (*x_pmode) (void);
  int (*x_function_mode) (void);
  int (*x_stack_boundary) (void);
  int (*x_biggest_alignment) (void);
};

struct mt_register_tables
{
"##.to_string(),
        ),
    };
    let header_field = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c16-header-field",
            r##"  int (*x_regno_reg_class) (unsigned int);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  int (*x_regno_reg_class) (unsigned int);

  /* The runtime-valued macros above.  */
  const struct mt_target_scalars *x_scalars;
};
"##.to_string(),
        ),
    };
    let unit = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c16-unit",
            r##"/* extern: a const object would otherwise have internal linkage in
"##,
        ),
        operation: Operation::Replace(
            r##"/* The runtime-valued macros, evaluated in this target's context at
   call time; several read the decoded option state.  */

static int
scalar_char_type_size (void)
{
  return CHAR_TYPE_SIZE;
}

static int
scalar_short_type_size (void)
{
  return SHORT_TYPE_SIZE;
}

static int
scalar_int_type_size (void)
{
  return INT_TYPE_SIZE;
}

static int
scalar_long_type_size (void)
{
  return LONG_TYPE_SIZE;
}

static int
scalar_long_long_type_size (void)
{
  return LONG_LONG_TYPE_SIZE;
}

static int
scalar_pointer_size (void)
{
  return POINTER_SIZE;
}

static int
scalar_units_per_word (void)
{
  return UNITS_PER_WORD;
}

static int
scalar_bits_per_word (void)
{
  return BITS_PER_WORD;
}

static int
scalar_pmode (void)
{
  return (int) Pmode;
}

static int
scalar_function_mode (void)
{
  return (int) FUNCTION_MODE;
}

static int
scalar_stack_boundary (void)
{
  return STACK_BOUNDARY;
}

static int
scalar_biggest_alignment (void)
{
  return BIGGEST_ALIGNMENT;
}

static const struct mt_target_scalars target_scalars =
{
  scalar_char_type_size,
  scalar_short_type_size,
  scalar_int_type_size,
  scalar_long_type_size,
  scalar_long_long_type_size,
  scalar_pointer_size,
  scalar_units_per_word,
  scalar_bits_per_word,
  scalar_pmode,
  scalar_function_mode,
  scalar_stack_boundary,
  scalar_biggest_alignment,
};

/* extern: a const object would otherwise have internal linkage in
"##.to_string(),
        ),
    };
    let unit_bind = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c16-unit-bind",
            r##"  table_class_names,
  target_regno_reg_class
};
"##,
        ),
        operation: Operation::Replace(
            r##"  table_class_names,
  target_regno_reg_class,
  &target_scalars
};
"##.to_string(),
        ),
    };
    let defaults = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c16-defaults",
            r##"#undef REGNO_REG_CLASS
#define REGNO_REG_CLASS(REGNO) \
  ((enum reg_class) mt_regno_reg_class (REGNO))
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#undef REGNO_REG_CLASS
#define REGNO_REG_CLASS(REGNO) \
  ((enum reg_class) mt_regno_reg_class (REGNO))
#include "register-tables.h"
extern const struct mt_target_scalars *mt_active_target_scalars;
#undef CHAR_TYPE_SIZE
#define CHAR_TYPE_SIZE (mt_active_target_scalars->x_char_type_size ())
#undef SHORT_TYPE_SIZE
#define SHORT_TYPE_SIZE (mt_active_target_scalars->x_short_type_size ())
#undef INT_TYPE_SIZE
#define INT_TYPE_SIZE (mt_active_target_scalars->x_int_type_size ())
#undef LONG_TYPE_SIZE
#define LONG_TYPE_SIZE (mt_active_target_scalars->x_long_type_size ())
#undef LONG_LONG_TYPE_SIZE
#define LONG_LONG_TYPE_SIZE (mt_active_target_scalars->x_long_long_type_size ())
#endif
"##.to_string(),
        ),
    };
    let registry = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c16-registry",
            r##"extern int target_regno_reg_class (unsigned int);
int (*mt_regno_reg_class) (unsigned int) = target_regno_reg_class;
"##,
        ),
        operation: Operation::Replace(
            r##"extern int target_regno_reg_class (unsigned int);
int (*mt_regno_reg_class) (unsigned int) = target_regno_reg_class;

/* The runtime-valued macros of the active target; see defaults.h.
   The seed is the primary's own table.  */
extern const struct mt_register_tables target_register_tables;
const struct mt_target_scalars *mt_active_target_scalars;

/* Boot the pointer before any host macro reads it; dynamic
   initialization runs before main.  */
static const int mt_scalars_boot
  = (mt_active_target_scalars
     = target_register_tables.x_scalars, 0);
"##.to_string(),
        ),
    };
    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c16-registry-install",
            r##"  mt_regno_reg_class = backend->register_tables->x_regno_reg_class;
"##,
        ),
        operation: Operation::Replace(
            r##"  mt_regno_reg_class = backend->register_tables->x_regno_reg_class;
  mt_active_target_scalars = backend->register_tables->x_scalars;
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![header, header_field, unit, unit_bind, defaults, registry, registry_install],
        log: vec![
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route the C type sizes through the active target's \
                 scalars in multi-target host code.",
            ),
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New structure.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                None,
                "Capture the runtime-valued macros as callables.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_target_scalars"),
                "New variable; boot it from the primary, install the \
                 active target's.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/16-target-scalars".into(),
        title: "Read runtime-valued target macros from the active backend"
            .into(),
        body: vec![
            "UNITS_PER_WORD, POINTER_SIZE, the C type sizes, Pmode \
             and their kin are runtime expressions over the decoded \
             option state on many ports, compiled into host code at \
             the primary's own field offsets: with a secondary's \
             option block installed they read garbage — \
             default_scalar_mode_supported_p rejected TImode and the \
             C front end lost its __int128 nodes. Each target's \
             tables now carry these macros as callables evaluated \
             inside the target's context. Host code reads the C type \
             sizes from the active target now; the other captured \
             scalars keep their native macros until their own \
             conversion sweeps land. Target code, the generator \
             programs and single-target builds are untouched."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 17: the word and pointer sizes join the type sizes — the
/// TImode acceptance in default_scalar_mode_supported_p is
/// 2 * BITS_PER_WORD, and word_mode itself derives from these.
fn word_size_flip_commit() -> CommitPlan {
    let flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c17-flip",
            r##"#undef LONG_LONG_TYPE_SIZE
#define LONG_LONG_TYPE_SIZE (mt_active_target_scalars->x_long_long_type_size ())
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#undef LONG_LONG_TYPE_SIZE
#define LONG_LONG_TYPE_SIZE (mt_active_target_scalars->x_long_long_type_size ())
#undef UNITS_PER_WORD
#define UNITS_PER_WORD (mt_active_target_scalars->x_units_per_word ())
#undef BITS_PER_WORD
#define BITS_PER_WORD (mt_active_target_scalars->x_bits_per_word ())
#undef POINTER_SIZE
#define POINTER_SIZE (mt_active_target_scalars->x_pointer_size ())
#endif
"##.to_string(),
        ),
    };
    let transform = Transform {
        edits: vec![flip],
        log: vec![
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route UNITS_PER_WORD, BITS_PER_WORD and \
                 POINTER_SIZE through the active target's scalars in \
                 multi-target host code.",
            ),
        ],
    };
    CommitPlan {
        slug: "p08-activate/17-word-sizes".into(),
        title: "Read the word and pointer sizes from the active \
                backend"
            .into(),
        body: vec![
            "The TImode acceptance in default_scalar_mode_supported_p \
             is 2 * BITS_PER_WORD, word_mode and ptr_mode derive \
             from these at initialization, and on the primary all \
             three are runtime reads of its own option flags: under \
             a secondary they read another target's bits. They join \
             the type sizes behind the active target's scalars for \
             multi-target host code."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 18: the C family's target macro registration reaches the
/// active backend. TARGET_CPU_CPP_BUILTINS and
/// REGISTER_TARGET_PRAGMAS are the primary's tm.h macros baked into
/// c-cppbuiltin.cc and c-pragma.cc; under a secondary they invoked
/// the primary's port. Each target's surface is captured by a thunk
/// unit compiled in the target's header context, registered by
/// triple on the C-family side through weak declarations, and the
/// two call sites route through the registry.
fn c_family_backend_commit(config: &Config) -> CommitPlan {
    let surface_header = Edit::NewFile {
        path: "gcc/c-family/c-backend.h".into(),
        contents: include_str!("../../templates/gcc/c-family/c-backend.h")
            .to_string(),
    };
    let surface_unit = Edit::NewFile {
        path: "gcc/c-family/c-backend-def.cc".into(),
        contents: include_str!(
            "../../templates/gcc/c-family/c-backend-def.cc"
        )
        .to_string(),
    };
    let registry_unit = Edit::NewFile {
        path: "gcc/c-family/c-backend.cc".into(),
        contents: include_str!("../../templates/gcc/c-family/c-backend.cc")
            .to_string(),
    };

    let cppbuiltin_include = Edit::Anchored {
        file: "gcc/c-family/c-cppbuiltin.cc".into(),
        anchor: Anchor::once(
            "p08c18-cppbuiltin-include",
            "#include \"cppbuiltin.h\"\n#include \"configargs.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"cppbuiltin.h\"\n",
                "#include \"configargs.h\"\n",
                "#include \"c-backend.h\"\n",
            )
            .to_string(),
        ),
    };

    let cppbuiltin_route = Edit::Anchored {
        file: "gcc/c-family/c-cppbuiltin.cc".into(),
        anchor: Anchor::once(
            "p08c18-cppbuiltin-route",
            "  TARGET_CPU_CPP_BUILTINS ();\n  TARGET_OS_CPP_BUILTINS ();\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  /* The target's own macros come from the active \
                 target's C-family\n",
                "     surface; the OS and object format macros remain \
                 the primary's,\n",
                "     shared by every built-in target.  */\n",
                "  mt_c_cpu_cpp_builtins (pfile);\n",
                "#else\n",
                "  TARGET_CPU_CPP_BUILTINS ();\n",
                "#endif\n",
                "  TARGET_OS_CPP_BUILTINS ();\n",
            )
            .to_string(),
        ),
    };

    let pragma_include = Edit::Anchored {
        file: "gcc/c-family/c-pragma.cc".into(),
        anchor: Anchor::once(
            "p08c18-pragma-include",
            "#include \"opt-suggestions.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"opt-suggestions.h\"\n",
                "#include \"c-backend.h\"\n",
            )
            .to_string(),
        ),
    };

    let pragma_route = Edit::Anchored {
        file: "gcc/c-family/c-pragma.cc".into(),
        anchor: Anchor::once(
            "p08c18-pragma-route",
            concat!(
                "#ifdef REGISTER_TARGET_PRAGMAS\n",
                "  REGISTER_TARGET_PRAGMAS ();\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  mt_c_register_pragmas ();\n",
                "#else\n",
                "# ifdef REGISTER_TARGET_PRAGMAS\n",
                "  REGISTER_TARGET_PRAGMAS ();\n",
                "# endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let family_objects_variable = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c18-family-objects-variable",
            "# Language-specific object files shared by all C-family \
             front ends.\n",
        ),
        operation: Operation::Replace(
            concat!(
                "# In a multi-target build, the C-family binaries also \
                 carry the\n",
                "# registry of the targets' C-family surfaces and the \
                 primary\n",
                "# target's surface; the variable is empty in a \
                 single-target build.\n",
                "MT_C_FAMILY_OBJS = @multi_target_c_family_objects@\n",
                "\n",
                "# Language-specific object files shared by all \
                 C-family front ends.\n",
            )
            .to_string(),
        ),
    };

    let family_objects_link = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c18-family-objects-link",
            "  c-family/c-type-mismatch.o\n",
        ),
        operation: Operation::Replace(
            "  c-family/c-type-mismatch.o $(MT_C_FAMILY_OBJS)\n".to_string(),
        ),
    };

    let port_objects_variable = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c18-port-objects-variable",
            "mt_port_objects = @multi_target_port_objects@\n",
        ),
        operation: Operation::Replace(
            concat!(
                "mt_port_objects = @multi_target_port_objects@\n",
                "mt_c_port_objects = @multi_target_c_port_objects@\n",
            )
            .to_string(),
        ),
    };

    let port_rule_targets = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c18-port-rule-targets",
            "$(mt_port_objects): mt-%.o: $(CONFIG_H) tree-check.h \
             all-tree.def \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "$(mt_port_objects) $(mt_c_port_objects): mt-%.o: \
                 $(CONFIG_H) \\\n",
                "  tree-check.h all-tree.def \\\n",
            )
            .to_string(),
        ),
    };

    let surface_rule = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c18-surface-rule",
            concat!(
                "mt_backend_descriptor_objects = \\\n",
                "\t$(multi_target_tags:%=mt-%/target-backend-def.o)\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p08-makefile-c-backend.txt"
            )
            .to_string(),
        ),
    };

    let registry_list_dependency = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c18-registry-list-dependency",
            "target-registry.o: mt-backend-list.h\n",
        ),
        operation: Operation::Replace(
            concat!(
                "target-registry.o: mt-backend-list.h\n",
                "\n",
                "c-family/c-backend.o: mt-backend-list.h\n",
            )
            .to_string(),
        ),
    };

    let configure_objects = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p08c18-configure-objects",
            concat!(
                "multi_target_port_objects=",
                "`echo $multi_target_port_objects`\n",
                "AC_SUBST(multi_target_port_objects)\n",
            ),
        ),
        operation: Operation::InsertAfter(
            include_str!(
                "../../templates/gcc/snippets/p08-configure-c-objects.ac"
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
            surface_header,
            surface_unit,
            registry_unit,
            cppbuiltin_include,
            cppbuiltin_route,
            pragma_include,
            pragma_route,
            family_objects_variable,
            family_objects_link,
            port_objects_variable,
            port_rule_targets,
            surface_rule,
            registry_list_dependency,
            configure_objects,
            regenerate_configure,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("MT_C_FAMILY_OBJS"),
                "New variable: the registry of the targets' C-family \
                 surfaces and the primary target's surface.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("C_COMMON_OBJS"),
                "Link them into the C-family binaries.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_c_port_objects"),
                "New variable.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%.o"),
                "Compile the secondary targets' port C-family objects \
                 like their other port units.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/c-backend-def.o"),
                "New rule; compile each secondary target's C-family \
                 surface inside the target's header context.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("c-family/c-backend.o"),
                "Depend on mt-backend-list.h.",
            ),
            LogEntry::new(
                "gcc/configure.ac",
                Some("multi_target_c_port_objects"),
                "Substitute the secondary targets' port C-family \
                 objects.",
            ),
            LogEntry::new(
                "gcc/configure.ac",
                Some("multi_target_c_family_objects"),
                "Substitute the surface registry's objects; link the \
                 C front end against every target's surface.",
            ),
            LogEntry::new("gcc/configure", None, "Regenerate."),
            LogEntry::new(
                "gcc/c-family/c-backend.h",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/c-family/c-backend.cc",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/c-family/c-backend-def.cc",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/c-family/c-cppbuiltin.cc",
                Some("c_cpp_builtins"),
                "Invoke the active target's TARGET_CPU_CPP_BUILTINS \
                 through its C-family surface in a multi-target \
                 build.",
            ),
            LogEntry::new(
                "gcc/c-family/c-pragma.cc",
                Some("init_pragma"),
                "Likewise for REGISTER_TARGET_PRAGMAS.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/18-c-family-surface".into(),
        title: "Route the C-family target hooks through the active \
                backend"
            .into(),
        style_allowances: vec![
            "dot, space, space, end of comment",
            "there should be exactly one space between function name \
             and parenthesis",
        ],
        body: vec![
            "TARGET_CPU_CPP_BUILTINS and REGISTER_TARGET_PRAGMAS are \
             the target's own tm.h macros expanded in c-cppbuiltin.cc \
             and c-pragma.cc, so the C family registered the \
             primary's macros and pragmas whatever backend was \
             active. Each target's two hooks are now captured as \
             callables by a small surface unit compiled inside the \
             target's header context — where a macro-only definition \
             like m68k's expands against its own tm.h — and a \
             C-family-side registry resolves the active backend's \
             triplet to its surface at the two call sites. The \
             surfaces stay out of the targets' blobs: the \
             declarations are weak, the objects link into the \
             C-family binaries only, and a front end without a \
             target's C-family objects reports the target as \
             unsupported. A secondary target's own <cpu>-c.cc \
             compiles once per target like its other port units, \
             while the OS-level C-family objects remain the \
             primary's host copies, shared by every built-in \
             target."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
    }
}

/// Commit 19: OVERRIDE_ABI_FORMAT reaches the active backend. The
/// macro is the target's per-function ABI setup expanded directly
/// into allocate_struct_function — under a secondary it invoked the
/// primary's port (ix86_call_abi_override reading x86 option state
/// against the installed block). The descriptor captures it as a
/// callable, null for targets that define none.
fn override_abi_format_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c19-descriptor-field",
            concat!(
                "  void (*x_ggc_mx_machine_function) (void *);\n",
                "  void (*x_pch_nx_machine_function) (void *);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void (*x_ggc_mx_machine_function) (void *);\n",
                "  void (*x_pch_nx_machine_function) (void *);\n",
                "\n",
                "  /* OVERRIDE_ABI_FORMAT, the per-function ABI setup \
                 a target may\n",
                "     expand into allocate_struct_function; null when \
                 the target\n",
                "     defines none.  */\n",
                "  void (*x_override_abi_format) (const_tree);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c19-descriptor-include",
            "#include \"register-tables.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"register-tables.h\"\n",
                "/* For the declaration of the target's \
                 OVERRIDE_ABI_FORMAT function;\n",
                "   tm.h itself arrives through backend.h.  */\n",
                "#include \"tm_p.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c19-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "/* OVERRIDE_ABI_FORMAT is the target's per-function \
                 ABI setup,\n",
                "   expanded into allocate_struct_function; captured \
                 when the target\n",
                "   defines one.  */\n",
                "#ifdef OVERRIDE_ABI_FORMAT\n",
                "static void\n",
                "backend_override_abi_format (const_tree fndecl)\n",
                "{\n",
                "  OVERRIDE_ABI_FORMAT (fndecl);\n",
                "}\n",
                "#endif\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c19-descriptor-initializer",
            "  MT_BACKEND_MACHINE_PCH_NX\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  MT_BACKEND_MACHINE_PCH_NX,\n",
                "\n",
                "#ifdef OVERRIDE_ABI_FORMAT\n",
                "  backend_override_abi_format,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let function_include = Edit::Anchored {
        file: "gcc/function.cc".into(),
        anchor: Anchor::once(
            "p08c19-function-include",
            "#include \"tm_p.h\"\n#include \"stringpool.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"tm_p.h\"\n",
                "#include \"target-backend.h\"\n",
                "#include \"stringpool.h\"\n",
            )
            .to_string(),
        ),
    };

    let function_route = Edit::Anchored {
        file: "gcc/function.cc".into(),
        anchor: Anchor::once(
            "p08c19-function-route",
            concat!(
                "#ifdef OVERRIDE_ABI_FORMAT\n",
                "  OVERRIDE_ABI_FORMAT (fndecl);\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  if (this_target_backend->x_override_abi_format \
                 != NULL)\n",
                "    this_target_backend->x_override_abi_format \
                 (fndecl);\n",
                "#else\n",
                "# ifdef OVERRIDE_ABI_FORMAT\n",
                "  OVERRIDE_ABI_FORMAT (fndecl);\n",
                "# endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_include,
            descriptor_thunk,
            descriptor_initializer,
            function_include,
            function_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_override_abi_format.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_override_abi_format"),
                "New function; capture OVERRIDE_ABI_FORMAT when the \
                 target defines one.",
            ),
            LogEntry::new(
                "gcc/function.cc",
                Some("allocate_struct_function"),
                "Invoke the active backend's capture in a \
                 multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/19-override-abi-format".into(),
        title: "Capture OVERRIDE_ABI_FORMAT in the backend descriptor"
            .into(),
        body: vec![
            "The macro is the target's per-function ABI setup, \
             expanded directly into allocate_struct_function, so the \
             primary's — x86's MS ABI override, reading its own \
             option flags — ran whatever backend was active. Each \
             descriptor now captures the macro as a callable inside \
             the target's header context, null for the targets that \
             define none, and allocate_struct_function routes \
             through the active descriptor."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 20: INIT_EXPANDERS reaches the active backend. The macro
/// is the target's per-function expander setup (aarch64 assigns
/// init_machine_status there), expanded directly into init_emit and
/// init_emit_once — under a secondary the primary's definition (or,
/// for x86, none at all) ran, so cfun->machine stayed unallocated
/// and the port's set_current_function dereferenced null.
fn init_expanders_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c20-descriptor-field",
            concat!(
                "  void (*x_override_abi_format) (const_tree);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void (*x_override_abi_format) (const_tree);\n",
                "\n",
                "  /* INIT_EXPANDERS, the per-function expander state \
                 setup a target\n",
                "     may expand into init_emit; null when the target \
                 defines none.  */\n",
                "  void (*x_init_expanders) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c20-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "/* INIT_EXPANDERS is the target's per-function \
                 expander state setup,\n",
                "   expanded into init_emit; captured when the target \
                 defines one.  */\n",
                "#ifdef INIT_EXPANDERS\n",
                "static void\n",
                "backend_init_expanders (void)\n",
                "{\n",
                "  INIT_EXPANDERS;\n",
                "}\n",
                "#endif\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c20-descriptor-initializer",
            concat!(
                "#ifdef OVERRIDE_ABI_FORMAT\n",
                "  backend_override_abi_format,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifdef OVERRIDE_ABI_FORMAT\n",
                "  backend_override_abi_format,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "\n",
                "#ifdef INIT_EXPANDERS\n",
                "  backend_init_expanders,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let emit_include = Edit::Anchored {
        file: "gcc/emit-rtl.cc".into(),
        anchor: Anchor::once(
            "p08c20-emit-include",
            "#include \"tm_p.h\"\n#include \"stringpool.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"tm_p.h\"\n",
                "#include \"target-backend.h\"\n",
                "#include \"stringpool.h\"\n",
            )
            .to_string(),
        ),
    };

    let init_emit_route = Edit::Anchored {
        file: "gcc/emit-rtl.cc".into(),
        anchor: Anchor::once(
            "p08c20-init-emit-route",
            "#ifdef INIT_EXPANDERS\n  INIT_EXPANDERS;\n#endif\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  if (this_target_backend->x_init_expanders != NULL)\n",
                "    this_target_backend->x_init_expanders ();\n",
                "#else\n",
                "# ifdef INIT_EXPANDERS\n",
                "  INIT_EXPANDERS;\n",
                "# endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let init_emit_once_route = Edit::Anchored {
        file: "gcc/emit-rtl.cc".into(),
        anchor: Anchor::once(
            "p08c20-init-emit-once-route",
            concat!(
                "#ifdef INIT_EXPANDERS\n",
                "  /* This is to initialize \
                 {init|mark|free}_machine_status before the first\n",
                "     call to push_function_context_to.  This is \
                 needed by the Chill front\n",
                "     end which calls push_function_context_to before \
                 the first call to\n",
                "     init_function_start.  */\n",
                "  INIT_EXPANDERS;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* This is to initialize \
                 {init|mark|free}_machine_status before the first\n",
                "     call to push_function_context_to.  This is \
                 needed by the Chill front\n",
                "     end which calls push_function_context_to before \
                 the first call to\n",
                "     init_function_start.  */\n",
                "#if ENABLE_MULTI_TARGET\n",
                "  if (this_target_backend->x_init_expanders != NULL)\n",
                "    this_target_backend->x_init_expanders ();\n",
                "#else\n",
                "# ifdef INIT_EXPANDERS\n",
                "  INIT_EXPANDERS;\n",
                "# endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_thunk,
            descriptor_initializer,
            emit_include,
            init_emit_route,
            init_emit_once_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_init_expanders.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_init_expanders"),
                "New function; capture INIT_EXPANDERS when the target \
                 defines one.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.cc",
                Some("init_emit"),
                "Invoke the active backend's capture in a \
                 multi-target build.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.cc",
                Some("init_emit_once"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/20-init-expanders".into(),
        title: "Capture INIT_EXPANDERS in the backend descriptor"
            .into(),
        body: vec![
            "The macro is the target's per-function expander state \
             setup, expanded directly into init_emit and \
             init_emit_once, so under a secondary the primary's \
             definition ran instead — and x86 defines none, leaving \
             aarch64's init_machine_status assignment unmade and \
             cfun->machine null when its set_current_function hook \
             first dereferenced it. Each descriptor now captures the \
             macro as a callable inside the target's header context, \
             null for the targets that define none, and both call \
             sites route through the active descriptor."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 21: a secondary port's cl_target_option entry points bind
/// its own generated copies. The port's calls carry the shared names
/// and so linked against the host's options-save.cc — x86's restore,
/// writing x86 fields at x86 offsets over the shared option block
/// (found as seven wiped aarch64 slots, stack-protector-guard among
/// them, matching the host image byte-for-byte). The names join the
/// secondary tm.h rename list, and the descriptor undefines them
/// before spelling the rename itself, as it already does for
/// insn_data.
fn option_entry_points_rename_commit() -> CommitPlan {
    let rename_list = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c21-rename-list",
            "\t  for mt_name in targetm targetm_common insn_data \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t  for mt_name in targetm targetm_common insn_data \\\n",
                "\t    cl_target_option_save cl_target_option_restore \\\n",
                "\t    cl_target_option_print \\\n",
                "\t    cl_target_option_print_diff \\\n",
                "\t    cl_target_option_eq cl_target_option_hash \\\n",
                "\t    cl_target_option_stream_out \\\n",
                "\t    cl_target_option_stream_in \\\n",
            )
            .to_string(),
        ),
    };

    let descriptor_undefs = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c21-descriptor-undefs",
            "extern void MT_RENAMED (cl_target_option_save)\n",
        ),
        operation: Operation::InsertBefore(
            concat!(
                "/* A secondary target's tm.h renames these entry \
                 points for the\n",
                "   port's own references; the descriptor spells the \
                 rename itself.  */\n",
                "#undef cl_target_option_save\n",
                "#undef cl_target_option_restore\n",
                "#undef cl_target_option_print\n",
                "#undef cl_target_option_print_diff\n",
                "#undef cl_target_option_eq\n",
                "#undef cl_target_option_hash\n",
                "#undef cl_target_option_stream_out\n",
                "#undef cl_target_option_stream_in\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![rename_list, descriptor_undefs],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/cs-tm.h"),
                "Rename the cl_target_option entry points in a \
                 secondary target's tm.h.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Undefine the renames before declaring the entry \
                 points; the descriptor spells the rename itself.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/21-option-entry-points".into(),
        title: "Give secondary port code its own option entry points"
            .into(),
        body: vec![
            "A port names cl_target_option_save and its siblings \
             directly — aarch64's set_current_function restores the \
             selected node on every function — and the shared \
             spelling linked a secondary's port against the host's \
             options-save.cc: the primary's restore wrote the \
             primary's fields at the primary's offsets over the \
             shared option block, wiping the fields of the target \
             actually active. The entry points join the secondary \
             tm.h rename list beside targetm and insn_data, binding \
             every port reference to the target's own generated \
             copies; the descriptor, which captures the renamed \
             symbols through its own prefix macro, undefines the \
             tm.h spellings first, exactly as it already does for \
             insn_data."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 22: ADJUST_REG_ALLOC_ORDER reaches the active backend. The
/// macro rewrites the register allocation order at allocator setup —
/// x86's rewrite ran under every backend, leaving high secondary
/// registers unreachable through reg_alloc_order and tripping the
/// setup_class_hard_regs count assert. The descriptor captures it
/// per target (the register-tables unit cannot: the port protos
/// guard the rewrite function's declaration behind RTX_CODE), null
/// when the target defines none.
fn adjust_reg_alloc_order_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c22-descriptor-field",
            concat!(
                "  void (*x_init_expanders) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void (*x_init_expanders) (void);\n",
                "\n",
                "  /* ADJUST_REG_ALLOC_ORDER, the allocation-order \
                 rewrite a target\n",
                "     may run at allocator setup; null when the \
                 target defines none.  */\n",
                "  void (*x_adjust_reg_alloc_order) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c22-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "/* ADJUST_REG_ALLOC_ORDER is the target's \
                 allocation-order rewrite,\n",
                "   run at allocator setup against the target's own \
                 options; captured\n",
                "   when the target defines one.  */\n",
                "#ifdef ADJUST_REG_ALLOC_ORDER\n",
                "static void\n",
                "backend_adjust_reg_alloc_order (void)\n",
                "{\n",
                "  ADJUST_REG_ALLOC_ORDER;\n",
                "}\n",
                "#endif\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c22-descriptor-initializer",
            concat!(
                "#ifdef INIT_EXPANDERS\n",
                "  backend_init_expanders,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifdef INIT_EXPANDERS\n",
                "  backend_init_expanders,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "\n",
                "#ifdef ADJUST_REG_ALLOC_ORDER\n",
                "  backend_adjust_reg_alloc_order,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let ira_include = Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c22-ira-include",
            "#include \"regs.h\"\n#include \"ira.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"regs.h\"\n",
                "#include \"target-backend.h\"\n",
                "#include \"ira.h\"\n",
            )
            .to_string(),
        ),
    };

    let ira_route = Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c22-ira-route",
            concat!(
                "#ifdef ADJUST_REG_ALLOC_ORDER\n",
                "  ADJUST_REG_ALLOC_ORDER;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  if (this_target_backend->x_adjust_reg_alloc_order \
                 != NULL)\n",
                "    this_target_backend->x_adjust_reg_alloc_order \
                 ();\n",
                "#else\n",
                "# ifdef ADJUST_REG_ALLOC_ORDER\n",
                "  ADJUST_REG_ALLOC_ORDER;\n",
                "# endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_thunk,
            descriptor_initializer,
            ira_include,
            ira_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_adjust_reg_alloc_order.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_adjust_reg_alloc_order"),
                "New function; capture ADJUST_REG_ALLOC_ORDER when \
                 the target defines one.",
            ),
            LogEntry::new(
                "gcc/ira.cc",
                Some("setup_alloc_regs"),
                "Invoke the active backend's capture in a \
                 multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/22-adjust-reg-alloc-order".into(),
        title: "Capture ADJUST_REG_ALLOC_ORDER in the backend \
                descriptor"
            .into(),
        body: vec![
            "The macro rewrites the register allocation order at \
             allocator setup, reading the target's own option flags, \
             and its expansion in setup_alloc_regs is the primary's, \
             so under a secondary the primary's rewrite ran instead: \
             it filled reg_alloc_order with the primary's numbering, \
             the secondary's higher registers became unreachable \
             through the order, and setup_class_hard_regs tripped \
             its count assert. Each descriptor captures the macro as \
             a callable inside the target's header context — the \
             per-target register-tables unit cannot carry this one, \
             because the ports declare the rewrite functions behind \
             RTX_CODE, which that unit's minimal includes never \
             define — null for the targets that define none, and \
             the call site routes through the active descriptor."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 23: the init_sched_attrs routing tolerates targets without
/// a tune attribute. Their generated insn-attr.h makes the name an
/// empty statement and their descriptor carries null — x86 has the
/// attribute, so the host expand pass calls the routed pointer and
/// crashed on null under aarch64.
fn init_sched_attrs_null_commit() -> CommitPlan {
    let null_safe_wrapper = Edit::Anchored {
        file: "gcc/insn-attr-ops.h".into(),
        anchor: Anchor::once(
            "p08c23-null-safe-wrapper",
            "#define init_sched_attrs \
             (this_target_backend->attr_ops.x_init_sched_attrs)\n",
        ),
        operation: Operation::Replace(
            concat!(
                "/* A target without a tune attribute has no \
                 init_sched_attrs: its\n",
                "   generated insn-attr.h makes the name an empty \
                 statement and its\n",
                "   descriptor carries null, so the routed call \
                 checks first.  */\n",
                "inline void\n",
                "target_backend_init_sched_attrs (void)\n",
                "{\n",
                "  if (this_target_backend->attr_ops.x_init_sched_attrs \
                 != NULL)\n",
                "    this_target_backend->attr_ops.x_init_sched_attrs \
                 ();\n",
                "}\n",
                "#define init_sched_attrs \
                 target_backend_init_sched_attrs\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![null_safe_wrapper],
        log: vec![
            LogEntry::new(
                "gcc/insn-attr-ops.h",
                Some("target_backend_init_sched_attrs"),
                "New function; route init_sched_attrs through it and \
                 accept a null capture.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/23-init-sched-attrs-null".into(),
        title: "Tolerate targets without init_sched_attrs in its \
                routing"
            .into(),
        body: vec![
            "Only targets with a tune attribute have the generated \
             init_sched_attrs; for the others the generated \
             insn-attr.h makes the name an empty statement and the \
             descriptor carries null. The primary has the attribute, \
             so the expand pass's call site compiles to a call \
             through the routed pointer and crashed on the null \
             under a tuneless secondary. The routing macro becomes \
             an inline wrapper that skips a null capture."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 24: the stack alignment macros read the active backend.
/// PREFERRED_STACK_BOUNDARY on the primary is a runtime option
/// variable its override hook never set under a secondary — expand
/// divided by zero computing the frame phase. It joins the captured
/// scalars, and the already-captured STACK_BOUNDARY and
/// BIGGEST_ALIGNMENT flip with it.
fn stack_boundary_flip_commit() -> CommitPlan {
    let scalars_member = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c24-scalars-member",
            concat!(
                "  int (*x_biggest_alignment) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  int (*x_biggest_alignment) (void);\n",
                "  int (*x_preferred_stack_boundary) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_function = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c24-capture-function",
            concat!(
                "static int\n",
                "scalar_biggest_alignment (void)\n",
                "{\n",
                "  return BIGGEST_ALIGNMENT;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static int\n",
                "scalar_biggest_alignment (void)\n",
                "{\n",
                "  return BIGGEST_ALIGNMENT;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_preferred_stack_boundary (void)\n",
                "{\n",
                "  return PREFERRED_STACK_BOUNDARY;\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c24-capture-initializer",
            concat!(
                "  scalar_stack_boundary,\n",
                "  scalar_biggest_alignment,\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  scalar_stack_boundary,\n",
                "  scalar_biggest_alignment,\n",
                "  scalar_preferred_stack_boundary,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c24-flips",
            concat!(
                "#undef POINTER_SIZE\n",
                "#define POINTER_SIZE \
                 (mt_active_target_scalars->x_pointer_size ())\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef POINTER_SIZE\n",
                "#define POINTER_SIZE \
                 (mt_active_target_scalars->x_pointer_size ())\n",
                "#undef STACK_BOUNDARY\n",
                "#define STACK_BOUNDARY \
                 (mt_active_target_scalars->x_stack_boundary ())\n",
                "#undef PREFERRED_STACK_BOUNDARY\n",
                "#define PREFERRED_STACK_BOUNDARY \\\n",
                "  (mt_active_target_scalars\
->x_preferred_stack_boundary ())\n",
                "#undef BIGGEST_ALIGNMENT\n",
                "#define BIGGEST_ALIGNMENT \
                 (mt_active_target_scalars->x_biggest_alignment ())\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalars_member,
            capture_function,
            capture_initializer,
            flips,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New member x_preferred_stack_boundary.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_preferred_stack_boundary"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route STACK_BOUNDARY, PREFERRED_STACK_BOUNDARY and \
                 BIGGEST_ALIGNMENT through the active target's \
                 scalars in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/24-stack-boundary".into(),
        title: "Read the stack alignment macros from the active \
                backend"
            .into(),
        body: vec![
            "PREFERRED_STACK_BOUNDARY on the primary is a runtime \
             option variable that only its own override hook sets, \
             so under a secondary the expand pass read zero and \
             divided by it computing the frame phase. The macro \
             joins the captured per-target scalars, and \
             STACK_BOUNDARY and BIGGEST_ALIGNMENT — captured since \
             the scalars landed, with their flips deferred — flip \
             alongside, since the same host code derives stack and \
             alignment decisions from all three."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 25: MAX_STACK_ALIGNMENT reads the active backend. x86
/// defines it above STACK_BOUNDARY, so host code compiled
/// SUPPORTS_STACK_ALIGNMENT as true and walked into the DRAP logic
/// under aarch64, whose get_drap_rtx hook is the null default. The
/// scalar is unsigned: x86's value is MAX_OFILE_ALIGNMENT, past
/// INT_MAX.
fn max_stack_alignment_flip_commit() -> CommitPlan {
    let scalars_member = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c25-scalars-member",
            concat!(
                "  int (*x_preferred_stack_boundary) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  int (*x_preferred_stack_boundary) (void);\n",
                "  unsigned int (*x_max_stack_alignment) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_function = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c25-capture-function",
            concat!(
                "static int\n",
                "scalar_preferred_stack_boundary (void)\n",
                "{\n",
                "  return PREFERRED_STACK_BOUNDARY;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static int\n",
                "scalar_preferred_stack_boundary (void)\n",
                "{\n",
                "  return PREFERRED_STACK_BOUNDARY;\n",
                "}\n",
                "\n",
                "static unsigned int\n",
                "scalar_max_stack_alignment (void)\n",
                "{\n",
                "  return MAX_STACK_ALIGNMENT;\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c25-capture-initializer",
            concat!(
                "  scalar_preferred_stack_boundary,\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  scalar_preferred_stack_boundary,\n",
                "  scalar_max_stack_alignment,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c25-flip",
            concat!(
                "#undef BIGGEST_ALIGNMENT\n",
                "#define BIGGEST_ALIGNMENT \
                 (mt_active_target_scalars->x_biggest_alignment ())\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef BIGGEST_ALIGNMENT\n",
                "#define BIGGEST_ALIGNMENT \
                 (mt_active_target_scalars->x_biggest_alignment ())\n",
                "#undef MAX_STACK_ALIGNMENT\n",
                "#define MAX_STACK_ALIGNMENT \\\n",
                "  (mt_active_target_scalars->x_max_stack_alignment \
                 ())\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalars_member,
            capture_function,
            capture_initializer,
            flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New member x_max_stack_alignment.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_max_stack_alignment"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route MAX_STACK_ALIGNMENT through the active \
                 target's scalars in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/25-max-stack-alignment".into(),
        title: "Read MAX_STACK_ALIGNMENT from the active backend"
            .into(),
        body: vec![
            "x86 raises MAX_STACK_ALIGNMENT above STACK_BOUNDARY, so \
             host code compiled SUPPORTS_STACK_ALIGNMENT — defined \
             as their comparison — as true and walked into the DRAP \
             stack realignment logic under a secondary whose \
             get_drap_rtx hook is the null default. With the macro \
             behind the captured scalars, the comparison and the \
             derived MAX_SUPPORTED_STACK_ALIGNMENT evaluate against \
             the active target: the flip placed before the defaults \
             that derive from the macro keeps those derivations \
             routed too. The scalar is unsigned, since x86's value \
             is MAX_OFILE_ALIGNMENT, past INT_MAX."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 26: the special register numbers read the active backend.
/// STACK/FRAME/HARD_FRAME/ARG_POINTER_REGNUM are the primary's
/// constants throughout host RTL code — init_emit_regs builds the
/// global pointer rtxes from them, and ira compares elimination
/// pairs against them. The four join the captured scalars; the
/// global_rtl enum topology and two derived preprocessor
/// conditionals, which cannot evaluate runtime scalars, take an
/// explicit multi-target branch with the aliasing done at runtime.
fn pointer_regnum_flip_commit() -> CommitPlan {
    let scalars_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c26-scalars-members",
            concat!(
                "  unsigned int (*x_max_stack_alignment) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  unsigned int (*x_max_stack_alignment) (void);\n",
                "  int (*x_stack_pointer_regnum) (void);\n",
                "  int (*x_frame_pointer_regnum) (void);\n",
                "  int (*x_hard_frame_pointer_regnum) (void);\n",
                "  int (*x_arg_pointer_regnum) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_functions = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c26-capture-functions",
            concat!(
                "static unsigned int\n",
                "scalar_max_stack_alignment (void)\n",
                "{\n",
                "  return MAX_STACK_ALIGNMENT;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static unsigned int\n",
                "scalar_max_stack_alignment (void)\n",
                "{\n",
                "  return MAX_STACK_ALIGNMENT;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_stack_pointer_regnum (void)\n",
                "{\n",
                "  return STACK_POINTER_REGNUM;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_frame_pointer_regnum (void)\n",
                "{\n",
                "  return FRAME_POINTER_REGNUM;\n",
                "}\n",
                "\n",
                "/* rtl.h supplies this default; this unit reads the \
                 target macros\n",
                "   without it.  */\n",
                "#ifndef HARD_FRAME_POINTER_REGNUM\n",
                "# define HARD_FRAME_POINTER_REGNUM \
                 FRAME_POINTER_REGNUM\n",
                "#endif\n",
                "\n",
                "static int\n",
                "scalar_hard_frame_pointer_regnum (void)\n",
                "{\n",
                "  return HARD_FRAME_POINTER_REGNUM;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_arg_pointer_regnum (void)\n",
                "{\n",
                "  return ARG_POINTER_REGNUM;\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c26-capture-initializer",
            concat!(
                "  scalar_max_stack_alignment,\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  scalar_max_stack_alignment,\n",
                "  scalar_stack_pointer_regnum,\n",
                "  scalar_frame_pointer_regnum,\n",
                "  scalar_hard_frame_pointer_regnum,\n",
                "  scalar_arg_pointer_regnum,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c26-flips",
            concat!(
                "#undef MAX_STACK_ALIGNMENT\n",
                "#define MAX_STACK_ALIGNMENT \\\n",
                "  (mt_active_target_scalars->x_max_stack_alignment \
                 ())\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef MAX_STACK_ALIGNMENT\n",
                "#define MAX_STACK_ALIGNMENT \\\n",
                "  (mt_active_target_scalars->x_max_stack_alignment \
                 ())\n",
                "#undef STACK_POINTER_REGNUM\n",
                "#define STACK_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_stack_pointer_regnum \
                 ())\n",
                "#undef FRAME_POINTER_REGNUM\n",
                "#define FRAME_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_frame_pointer_regnum \
                 ())\n",
                "#undef HARD_FRAME_POINTER_REGNUM\n",
                "#define HARD_FRAME_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars\
->x_hard_frame_pointer_regnum ())\n",
                "#undef ARG_POINTER_REGNUM\n",
                "#define ARG_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_arg_pointer_regnum \
                 ())\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let global_rtl_topology = Edit::Anchored {
        file: "gcc/rtl.h".into(),
        anchor: Anchor::once(
            "p08c26-global-rtl-topology",
            concat!(
                "#if FRAME_POINTER_REGNUM == ARG_POINTER_REGNUM\n",
                "  GR_ARG_POINTER = GR_FRAME_POINTER,\n",
                "#endif\n",
                "#if HARD_FRAME_POINTER_IS_FRAME_POINTER\n",
                "  GR_HARD_FRAME_POINTER = GR_FRAME_POINTER,\n",
                "#else\n",
                "  GR_HARD_FRAME_POINTER,\n",
                "#endif\n",
                "#if FRAME_POINTER_REGNUM != ARG_POINTER_REGNUM\n",
                "#if HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "  GR_ARG_POINTER = GR_HARD_FRAME_POINTER,\n",
                "#else\n",
                "  GR_ARG_POINTER,\n",
                "#endif\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "/* A multi-target host cannot compare the active \
                 target's register\n",
                "   numbers here, so every slot stays distinct, in \
                 target code too:\n",
                "   every translation unit must lay target_rtl out \
                 the same way.\n",
                "   When the active target's pointers share a \
                 register,\n",
                "   initialization stores one rtx through every \
                 alias.  */\n",
                "  GR_HARD_FRAME_POINTER,\n",
                "  GR_ARG_POINTER,\n",
                "#else\n",
                "#if FRAME_POINTER_REGNUM == ARG_POINTER_REGNUM\n",
                "  GR_ARG_POINTER = GR_FRAME_POINTER,\n",
                "#endif\n",
                "#if HARD_FRAME_POINTER_IS_FRAME_POINTER\n",
                "  GR_HARD_FRAME_POINTER = GR_FRAME_POINTER,\n",
                "#else\n",
                "  GR_HARD_FRAME_POINTER,\n",
                "#endif\n",
                "#if FRAME_POINTER_REGNUM != ARG_POINTER_REGNUM\n",
                "#if HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "  GR_ARG_POINTER = GR_HARD_FRAME_POINTER,\n",
                "#else\n",
                "  GR_ARG_POINTER,\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let emit_alias_slots = Edit::Anchored {
        file: "gcc/emit-rtl.cc".into(),
        anchor: Anchor::once(
            "p08c26-emit-alias-slots",
            "  arg_pointer_rtx = gen_raw_REG (Pmode, \
             ARG_POINTER_REGNUM);\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  arg_pointer_rtx = gen_raw_REG (Pmode, \
                 ARG_POINTER_REGNUM);\n",
                "#if ENABLE_MULTI_TARGET\n",
                "  /* The multi-target global_rtl keeps every pointer \
                 slot distinct;\n",
                "     a target whose pointers share a register must \
                 still expose one\n",
                "     rtx through every alias, as the single-target \
                 enum does.  */\n",
                "  if (HARD_FRAME_POINTER_IS_FRAME_POINTER)\n",
                "    hard_frame_pointer_rtx = frame_pointer_rtx;\n",
                "  if (FRAME_POINTER_REGNUM == ARG_POINTER_REGNUM)\n",
                "    arg_pointer_rtx = frame_pointer_rtx;\n",
                "  else if (HARD_FRAME_POINTER_IS_ARG_POINTER)\n",
                "    arg_pointer_rtx = hard_frame_pointer_rtx;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let emit_arg_pointer_branch = Edit::Anchored {
        file: "gcc/emit-rtl.cc".into(),
        anchor: Anchor::once(
            "p08c26-emit-arg-pointer-branch",
            concat!(
                "#if !HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "      if (FRAME_POINTER_REGNUM != ARG_POINTER_REGNUM\n",
                "\t  && regno == ARG_POINTER_REGNUM)\n",
                "\treturn arg_pointer_rtx;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "      if (!HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "\t  && FRAME_POINTER_REGNUM != ARG_POINTER_REGNUM\n",
                "\t  && regno == ARG_POINTER_REGNUM)\n",
                "\treturn arg_pointer_rtx;\n",
                "#else\n",
                "#if !HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "      if (FRAME_POINTER_REGNUM != ARG_POINTER_REGNUM\n",
                "\t  && regno == ARG_POINTER_REGNUM)\n",
                "\treturn arg_pointer_rtx;\n",
                "#endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let dwarf_arg_pointer_branch = Edit::Anchored {
        file: "gcc/dwarf2out.cc".into(),
        anchor: Anchor::once(
            "p08c26-dwarf-arg-pointer-branch",
            concat!(
                "#if !HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "\t\t   || REGNO (XEXP (rtl, 0)) == \
                 ARG_POINTER_REGNUM\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "\t\t   || (!HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "\t\t       && (REGNO (XEXP (rtl, 0))\n",
                "\t\t\t   == (unsigned) ARG_POINTER_REGNUM))\n",
                "#else\n",
                "#if !HARD_FRAME_POINTER_IS_ARG_POINTER\n",
                "\t\t   || REGNO (XEXP (rtl, 0)) == \
                 ARG_POINTER_REGNUM\n",
                "#endif\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalars_members,
            capture_functions,
            capture_initializer,
            flips,
            global_rtl_topology,
            emit_alias_slots,
            emit_arg_pointer_branch,
            dwarf_arg_pointer_branch,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New members for the four special register numbers.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_stack_pointer_regnum"),
                "New function; likewise its three siblings.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route the four pointer register numbers through the \
                 active target's scalars in multi-target host code.",
            ),
            LogEntry::new(
                "gcc/rtl.h",
                Some("global_rtl_index"),
                "Keep every pointer slot distinct in a multi-target \
                 host, where the aliasing conditions are not \
                 preprocessor constants.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.cc",
                Some("init_emit_regs"),
                "Alias the pointer rtxes at runtime for a target \
                 whose pointers share a register.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.cc",
                Some("gen_rtx_REG"),
                "Test the arg pointer aliasing at runtime in a \
                 multi-target host.",
            ),
            LogEntry::new(
                "gcc/dwarf2out.cc",
                Some("rtl_for_decl_location"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/26-pointer-regnums".into(),
        title: "Read the pointer register numbers from the active \
                backend"
            .into(),
        body: vec![
            "STACK_POINTER_REGNUM, FRAME_POINTER_REGNUM, \
             HARD_FRAME_POINTER_REGNUM and ARG_POINTER_REGNUM are \
             the primary's constants throughout host RTL code: \
             init_emit_regs builds the global pointer rtxes from \
             them, and the allocators compare elimination pairs \
             against them. The four join the captured per-target \
             scalars. Three places evaluate them in preprocessor \
             conditionals, which cannot call a runtime scalar: the \
             global_rtl enum keeps every pointer slot distinct in a \
             multi-target host — with init_emit_regs storing one rtx \
             through every alias for a target whose pointers share a \
             register — and the two guarded uses in gen_rtx_REG and \
             dwarf2out test the aliasing at runtime instead. Target \
             code sees the distinct slots as well: target_rtl is one \
             structure shared across every surface, so a backend \
             whose own aliasing conditions collapse the enum, as \
             m68k's frame pointer does, would otherwise read every \
             member after the slot array through a shifted layout."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 27: the boolean attribute getters tolerate targets without
/// the attribute. Their native stub is hook_int_rtx_1 — always one —
/// and the descriptor carries null; recog's alternative masks reach
/// the preferred_for getters whenever the target has `enabled` at
/// all, so the null must read as the stub's constant, not crash.
fn bool_attr_getters_null_commit() -> CommitPlan {
    let null_safe_getters = Edit::Anchored {
        file: "gcc/insn-attr-ops.h".into(),
        anchor: Anchor::once(
            "p08c27-null-safe-getters",
            concat!(
                "#define get_attr_enabled \
                 (this_target_backend->attr_ops.x_get_attr_enabled)\n",
                "#define get_attr_preferred_for_size \\\n",
                "  (this_target_backend->attr_ops\
.x_get_attr_preferred_for_size)\n",
                "#define get_attr_preferred_for_speed \\\n",
                "  (this_target_backend->attr_ops\
.x_get_attr_preferred_for_speed)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* A target without one of the boolean attributes \
                 stubs its getter\n",
                "   out as hook_int_rtx_1 and its descriptor carries \
                 null: recog's\n",
                "   alternative masks reach the preferred_for \
                 getters whenever the\n",
                "   target has the enabled attribute at all, so a \
                 null capture reads\n",
                "   as the stub's constant one.  */\n",
                "inline int\n",
                "target_backend_get_attr_enabled (rtx_insn *insn)\n",
                "{\n",
                "  if (this_target_backend->attr_ops\
.x_get_attr_enabled == NULL)\n",
                "    return 1;\n",
                "  return this_target_backend->attr_ops\
.x_get_attr_enabled (insn);\n",
                "}\n",
                "\n",
                "inline int\n",
                "target_backend_get_attr_preferred_for_size \
                 (rtx_insn *insn)\n",
                "{\n",
                "  if (this_target_backend->attr_ops\
.x_get_attr_preferred_for_size\n",
                "      == NULL)\n",
                "    return 1;\n",
                "  return this_target_backend->attr_ops\n",
                "    .x_get_attr_preferred_for_size (insn);\n",
                "}\n",
                "\n",
                "inline int\n",
                "target_backend_get_attr_preferred_for_speed \
                 (rtx_insn *insn)\n",
                "{\n",
                "  if (this_target_backend->attr_ops\
.x_get_attr_preferred_for_speed\n",
                "      == NULL)\n",
                "    return 1;\n",
                "  return this_target_backend->attr_ops\n",
                "    .x_get_attr_preferred_for_speed (insn);\n",
                "}\n",
                "\n",
                "#define get_attr_enabled \
                 target_backend_get_attr_enabled\n",
                "#define get_attr_preferred_for_size \\\n",
                "  target_backend_get_attr_preferred_for_size\n",
                "#define get_attr_preferred_for_speed \\\n",
                "  target_backend_get_attr_preferred_for_speed\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![null_safe_getters],
        log: vec![
            LogEntry::new(
                "gcc/insn-attr-ops.h",
                Some("target_backend_get_attr_enabled"),
                "New function; route get_attr_enabled through it and \
                 read a null capture as the stub's one.",
            ),
            LogEntry::new(
                "gcc/insn-attr-ops.h",
                Some("target_backend_get_attr_preferred_for_size"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/insn-attr-ops.h",
                Some("target_backend_get_attr_preferred_for_speed"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/27-bool-attr-getters".into(),
        title: "Tolerate absent boolean attributes in the getter \
                routing"
            .into(),
        body: vec![
            "A target without enabled, preferred_for_size or \
             preferred_for_speed stubs the getter out as \
             hook_int_rtx_1 in its own generated header, and its \
             descriptor carries null. recog's alternative masks \
             invoke the preferred_for getters whenever the target \
             has the enabled attribute at all, so under a secondary \
             with enabled but not preferred_for_speed the routed \
             call crashed on the null. The three routing macros \
             become inline wrappers that read a null capture as the \
             stub's constant one."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 28: the register elimination pairs read the active
/// backend. LRA's pair table is a namespace-scope static built from
/// ELIMINABLE_REGS — with the register numbers now runtime scalars
/// it dynamic-initializes at startup, before activation, baking the
/// primary's pairs; ira's function-local static only got the right
/// pairs by initialization timing. The register-tables unit captures
/// the pairs natively per target and both allocators route.
fn eliminable_regs_commit() -> CommitPlan {
    let pair_struct = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c28-pair-struct",
            "\nstruct mt_register_tables\n{\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\n/* One register elimination pair, as \
                 ELIMINABLE_REGS lists them.  */\n",
                "struct mt_eliminable_pair\n",
                "{\n",
                "  int from;\n",
                "  int to;\n",
                "};\n",
                "\n",
                "struct mt_register_tables\n{\n",
            )
            .to_string(),
        ),
    };

    let tables_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c28-tables-members",
            concat!(
                "  /* The runtime-valued macros above.  */\n",
                "  const struct mt_target_scalars *x_scalars;\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* The runtime-valued macros above.  */\n",
                "  const struct mt_target_scalars *x_scalars;\n",
                "\n",
                "  /* ELIMINABLE_REGS: the target's register \
                 elimination pairs.  */\n",
                "  const struct mt_eliminable_pair *x_eliminable_regs;\n",
                "  int x_eliminable_regs_count;\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_table = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c28-capture-table",
            concat!(
                "static constexpr std::initializer_list<int> \
                 table_alloc_order\n",
                "  = REG_ALLOC_ORDER;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static constexpr std::initializer_list<int> \
                 table_alloc_order\n",
                "  = REG_ALLOC_ORDER;\n",
                "#endif\n",
                "\n",
                "static const struct mt_eliminable_pair \
                 table_eliminable_regs[]\n",
                "  = ELIMINABLE_REGS;\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c28-capture-initializer",
            "  &target_scalars\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  &target_scalars,\n",
                "  table_eliminable_regs,\n",
                "  (int) ARRAY_SIZE (table_eliminable_regs),\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let lra_includes = Edit::Anchored {
        file: "gcc/lra-eliminations.cc".into(),
        anchor: Anchor::once(
            "p08c28-lra-includes",
            "#include \"lra-int.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"lra-int.h\"\n",
                "#include \"target-backend.h\"\n",
                "#include \"register-tables.h\"\n",
            )
            .to_string(),
        ),
    };

    let lra_table = Edit::Anchored {
        file: "gcc/lra-eliminations.cc".into(),
        anchor: Anchor::once(
            "p08c28-lra-table",
            concat!(
                "/* This is an intermediate structure to initialize \
                 the table.  It has\n",
                "   exactly the members provided by ELIMINABLE_REGS.  \
                 */\n",
                "static const struct elim_table_1\n",
                "{\n",
                "  const int from;\n",
                "  const int to;\n",
                "} reg_eliminate_1[] =\n",
                "\n",
                "  ELIMINABLE_REGS;\n",
                "\n",
                "#define NUM_ELIMINABLE_REGS ARRAY_SIZE \
                 (reg_eliminate_1)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "/* The active target's elimination pairs; a static \
                 image of\n",
                "   ELIMINABLE_REGS would initialize before \
                 activation and bake the\n",
                "   primary's register numbers in.  */\n",
                "#define reg_eliminate_1 \\\n",
                "  (this_target_backend->register_tables\
->x_eliminable_regs)\n",
                "#define NUM_ELIMINABLE_REGS \\\n",
                "  ((size_t) \
                 this_target_backend->register_tables\
->x_eliminable_regs_count)\n",
                "#else\n",
                "/* This is an intermediate structure to initialize \
                 the table.  It has\n",
                "   exactly the members provided by ELIMINABLE_REGS.  \
                 */\n",
                "static const struct elim_table_1\n",
                "{\n",
                "  const int from;\n",
                "  const int to;\n",
                "} reg_eliminate_1[] =\n",
                "\n",
                "  ELIMINABLE_REGS;\n",
                "\n",
                "#define NUM_ELIMINABLE_REGS ARRAY_SIZE \
                 (reg_eliminate_1)\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let lra_iterator_type = Edit::Anchored {
        file: "gcc/lra-eliminations.cc".into(),
        anchor: Anchor::once(
            "p08c28-lra-iterator-type",
            "  const struct elim_table_1 *ep1;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  const struct mt_eliminable_pair *ep1;\n",
                "#else\n",
                "  const struct elim_table_1 *ep1;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let ira_include = Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c28-ira-include",
            "#include \"target-backend.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"register-tables.h\"\n",
            )
            .to_string(),
        ),
    };

    let ira_table = Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c28-ira-table",
            "  static const struct {const int from, to; } \
             eliminables[] = ELIMINABLE_REGS;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  /* A static image of ELIMINABLE_REGS would \
                 capture whichever\n",
                "     target was active when this function first \
                 ran.  */\n",
                "  const struct mt_eliminable_pair *eliminables\n",
                "    = this_target_backend->register_tables\
->x_eliminable_regs;\n",
                "  const int num_eliminables\n",
                "    = this_target_backend->register_tables\
->x_eliminable_regs_count;\n",
                "#else\n",
                "  static const struct {const int from, to; } \
                 eliminables[] = ELIMINABLE_REGS;\n",
                "  const int num_eliminables = (int) ARRAY_SIZE \
                 (eliminables);\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let ira_loop = Edit::Anchored {
        file: "gcc/ira.cc".into(),
        anchor: Anchor::once(
            "p08c28-ira-loop",
            "  for (i = 0; i < (int) ARRAY_SIZE (eliminables); i++)\n",
        ),
        operation: Operation::Replace(
            "  for (i = 0; i < num_eliminables; i++)\n".to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            pair_struct,
            tables_members,
            capture_table,
            capture_initializer,
            lra_includes,
            lra_table,
            lra_iterator_type,
            ira_include,
            ira_table,
            ira_loop,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_eliminable_pair"),
                "New type.",
            ),
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_register_tables"),
                "New members x_eliminable_regs and \
                 x_eliminable_regs_count.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("table_eliminable_regs"),
                "New table; capture ELIMINABLE_REGS.",
            ),
            LogEntry::new(
                "gcc/lra-eliminations.cc",
                Some("reg_eliminate_1"),
                "Read the active backend's pairs in a multi-target \
                 build.",
            ),
            LogEntry::new(
                "gcc/lra-eliminations.cc",
                Some("init_elim_table"),
                "Iterate them with the captured pair type.",
            ),
            LogEntry::new(
                "gcc/ira.cc",
                Some("ira_setup_eliminable_regset"),
                "Likewise, instead of a lazily initialized static \
                 image.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/28-eliminable-regs".into(),
        title: "Read the register elimination pairs from the active \
                backend"
            .into(),
        body: vec![
            "ELIMINABLE_REGS names the pointer register numbers, \
             which are now runtime scalars, so the static pair \
             tables built from it no longer hold translation-time \
             constants: LRA's namespace-scope table \
             dynamic-initializes at startup, before activation, \
             baking the primary's pairs — under a secondary its \
             can_eliminate hook then rejected them — and ira's \
             function-local static only captured the right pairs by \
             the timing of its first call. The per-target \
             register-tables unit, which compiles inside the \
             target's header context where the numbers are \
             constants, captures the pairs, and both allocators \
             read the active backend's table. The old reload keeps \
             its static image: every port with a secondary-target \
             capture uses LRA."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 29: every target sees one rtl_data layout. CUMULATIVE_ARGS
/// is a per-target type embedded in crtl->args, so each context laid
/// the following members out at different offsets — aarch64's frame
/// layout read crtl->abi as null through its own skewed view. The
/// maxima probe measures the cursor per target and the shared layout
/// pads it to the largest.
fn cumulative_args_pad_commit() -> CommitPlan {
    let maxima_probe = Edit::Anchored {
        file: "gcc/genmt-maxima.cc".into(),
        anchor: Anchor::once(
            "p08c29-maxima-probe",
            "  printf (\"n_reg_classes %d\\n\", (int) N_REG_CLASSES);\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  printf (\"n_reg_classes %d\\n\", (int) \
                 N_REG_CLASSES);\n",
                "  printf (\"cumulative_args_size %d\\n\",\n",
                "\t  (int) sizeof (CUMULATIVE_ARGS));\n",
            )
            .to_string(),
        ),
    };

    let maxima_merge = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c29-maxima-merge",
            concat!(
                "\t\tprintf \"#define MT_MAX_REG_CLASSES %d\\n\", \\\n",
                "\t\t  mt_max[\"n_reg_classes\"]; \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t\tprintf \"#define MT_MAX_REG_CLASSES %d\\n\", \\\n",
                "\t\t  mt_max[\"n_reg_classes\"]; \\\n",
                "\t\tprintf \"#define MT_MAX_CUMULATIVE_ARGS_SIZE \
                 %d\\n\", \\\n",
                "\t\t  mt_max[\"cumulative_args_size\"]; \\\n",
            )
            .to_string(),
        ),
    };

    let pad_macro = Edit::Anchored {
        file: "gcc/emit-rtl.h".into(),
        anchor: Anchor::once(
            "p08c29-pad-macro",
            "struct GTY(()) incoming_args {\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE)\n",
                "/* Every enabled target must see one rtl_data \
                 layout, so the\n",
                "   argument cursor below pads out to the largest \
                 among them.  */\n",
                "#define MT_CUMULATIVE_ARGS_PAD \\\n",
                "  (MT_MAX_CUMULATIVE_ARGS_SIZE - sizeof \
                 (CUMULATIVE_ARGS))\n",
                "#endif\n",
                "\n",
                "struct GTY(()) incoming_args {\n",
            )
            .to_string(),
        ),
    };

    let pad_member = Edit::Anchored {
        file: "gcc/emit-rtl.h".into(),
        anchor: Anchor::once(
            "p08c29-pad-member",
            concat!(
                "  /* Quantities of various kinds of registers\n",
                "     used for the current function's args.  */\n",
                "  CUMULATIVE_ARGS info;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* Quantities of various kinds of registers\n",
                "     used for the current function's args.  */\n",
                "  CUMULATIVE_ARGS info;\n",
                "#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE)\n",
                "  /* gengtype walks the primary's own cursor only; \
                 garbage\n",
                "     collected members of a secondary's cursor are \
                 a known gap\n",
                "     here.  */\n",
                "  char mt_info_pad[MT_CUMULATIVE_ARGS_PAD];\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![maxima_probe, maxima_merge, pad_macro, pad_member],
        log: vec![
            LogEntry::new(
                "gcc/genmt-maxima.cc",
                Some("main"),
                "Print the argument cursor's size.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-maxima.h"),
                "Emit MT_MAX_CUMULATIVE_ARGS_SIZE.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.h",
                Some("incoming_args"),
                "Pad the argument cursor to the largest enabled \
                 target's in a multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/29-cumulative-args-pad".into(),
        title: "Give every target one rtl_data layout".into(),
        body: vec![
            "CUMULATIVE_ARGS is a per-target type embedded in the \
             middle of crtl->args, so host code and each target's \
             own code laid out every following rtl_data member at \
             different offsets: aarch64's frame layout read \
             crtl->abi — stored by host code at the host's offset — \
             as null through its own view of the structure. The \
             maxima probe now measures the argument cursor once per \
             enabled target, and the shared layout pads the cursor \
             out to the largest, exactly as the option structures \
             already pad. gengtype keeps walking the primary's own \
             cursor only; garbage collected members of a secondary's \
             cursor are a known gap, kept alongside the other \
             per-target GC work."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 30: INITIAL_ELIMINATION_OFFSET reads the active backend.
/// The macro computes a target's elimination offsets from its own
/// frame layout — x86's assert-laden version ran under aarch64 once
/// the pairs themselves were right. The descriptor captures it, and
/// the LRA and rtlanal call sites redefine the macro over the
/// capture; rtlanal's own pair table routes like ira's.
fn initial_elimination_offset_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c30-descriptor-field",
            concat!(
                "  void (*x_adjust_reg_alloc_order) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void (*x_adjust_reg_alloc_order) (void);\n",
                "\n",
                "  /* INITIAL_ELIMINATION_OFFSET, storing the offset \
                 between the pair\n",
                "     through the third argument.  */\n",
                "  void (*x_initial_elimination_offset) (int, int, \
                 poly_int64 *);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c30-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "/* INITIAL_ELIMINATION_OFFSET computes the target's \
                 elimination\n",
                "   offsets from its own frame layout.  */\n",
                "static void\n",
                "backend_initial_elimination_offset (int from, int \
                 to,\n",
                "\t\t\t\t    poly_int64 *offset)\n",
                "{\n",
                "  INITIAL_ELIMINATION_OFFSET (from, to, *offset);\n",
                "}\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c30-descriptor-initializer",
            concat!(
                "#ifdef ADJUST_REG_ALLOC_ORDER\n",
                "  backend_adjust_reg_alloc_order,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifdef ADJUST_REG_ALLOC_ORDER\n",
                "  backend_adjust_reg_alloc_order,\n",
                "#else\n",
                "  NULL,\n",
                "#endif\n",
                "\n",
                "  backend_initial_elimination_offset,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let lra_redefine = Edit::Anchored {
        file: "gcc/lra-eliminations.cc".into(),
        anchor: Anchor::once(
            "p08c30-lra-redefine",
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"register-tables.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"register-tables.h\"\n",
                "\n",
                "#if ENABLE_MULTI_TARGET\n",
                "/* The offsets must come from the target actually \
                 active.  */\n",
                "#undef INITIAL_ELIMINATION_OFFSET\n",
                "#define INITIAL_ELIMINATION_OFFSET(FROM, TO, \
                 OFFSET) \\\n",
                "  this_target_backend->x_initial_elimination_offset \
                 ((FROM), (TO), \\\n",
                "\t\t\t\t\t\t     &(OFFSET))\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let rtlanal_includes = Edit::Anchored {
        file: "gcc/rtlanal.cc".into(),
        anchor: Anchor::once(
            "p08c30-rtlanal-includes",
            "#include \"rtl-iter.h\"\n#include \"hard-reg-set.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"rtl-iter.h\"\n",
                "#include \"hard-reg-set.h\"\n",
                "#include \"target-backend.h\"\n",
                "#include \"register-tables.h\"\n",
                "\n",
                "#if ENABLE_MULTI_TARGET\n",
                "/* The offsets must come from the target actually \
                 active.  */\n",
                "#undef INITIAL_ELIMINATION_OFFSET\n",
                "#define INITIAL_ELIMINATION_OFFSET(FROM, TO, \
                 OFFSET) \\\n",
                "  this_target_backend->x_initial_elimination_offset \
                 ((FROM), (TO), \\\n",
                "\t\t\t\t\t\t     &(OFFSET))\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let rtlanal_sizes = Edit::Anchored {
        file: "gcc/rtlanal.cc".into(),
        anchor: Anchor::all(
            "p08c30-rtlanal-sizes",
            "ARRAY_SIZE (table)",
            3,
        ),
        operation: Operation::Replace("table_size".to_string()),
    };

    let rtlanal_table = Edit::Anchored {
        file: "gcc/rtlanal.cc".into(),
        anchor: Anchor::once(
            "p08c30-rtlanal-table",
            concat!(
                "  static const struct elim_table_t\n",
                "  {\n",
                "    const int from;\n",
                "    const int to;\n",
                "  } table[] = ELIMINABLE_REGS;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET\n",
                "  /* A static image of ELIMINABLE_REGS would \
                 capture whichever\n",
                "     target was active when this function first \
                 ran.  */\n",
                "  const struct mt_eliminable_pair *table\n",
                "    = this_target_backend->register_tables\
->x_eliminable_regs;\n",
                "  const unsigned int table_size\n",
                "    = this_target_backend->register_tables\
->x_eliminable_regs_count;\n",
                "#else\n",
                "  static const struct elim_table_t\n",
                "  {\n",
                "    const int from;\n",
                "    const int to;\n",
                "  } table[] = ELIMINABLE_REGS;\n",
                "  const unsigned int table_size = ARRAY_SIZE \
                 (table);\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_thunk,
            descriptor_initializer,
            lra_redefine,
            rtlanal_includes,
            rtlanal_sizes,
            rtlanal_table,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_initial_elimination_offset.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_initial_elimination_offset"),
                "New function; capture INITIAL_ELIMINATION_OFFSET.",
            ),
            LogEntry::new(
                "gcc/lra-eliminations.cc",
                None,
                "Redefine INITIAL_ELIMINATION_OFFSET over the active \
                 backend's capture in a multi-target build.",
            ),
            LogEntry::new(
                "gcc/rtlanal.cc",
                None,
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/rtlanal.cc",
                Some("get_initial_register_offset"),
                "Read the active backend's elimination pairs instead \
                 of a lazily initialized static image.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/30-initial-elimination-offset".into(),
        title: "Capture INITIAL_ELIMINATION_OFFSET in the backend \
                descriptor"
            .into(),
        body: vec![
            "The macro computes a target's elimination offsets from \
             its own frame layout, and its expansions in \
             lra-eliminations.cc and rtlanal.cc are the primary's, \
             so once the elimination pairs themselves came from the \
             active target, the primary's offset function ran on \
             them and tripped its own asserts. Each descriptor \
             captures the macro as a callable inside the target's \
             header context, both files redefine the macro over the \
             capture, and rtlanal's own copy of the pair table \
             routes to the captured pairs like ira's. The old \
             reload again keeps its static image: every port with a \
             secondary-target capture uses LRA."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 31: the generated constraint surface reads the active
/// backend. tm-preds.h is inline host code over the primary's
/// constraint enumeration and tables, so LRA matched aarch64
/// operands against x86 constraints and could satisfy no
/// alternative. The descriptor captures the sixteen entry points
/// with the per-target enumerations carried as integers, and the
/// host's tm_p.h routes the shared spellings through the capture.
fn constraint_ops_commit() -> CommitPlan {
    let ops_header = Edit::NewFile {
        path: "gcc/tm-preds-ops.h".into(),
        contents: include_str!("../../templates/gcc/tm-preds-ops.h")
            .to_string(),
    };

    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c31-descriptor-field",
            concat!(
                "  void (*x_initial_elimination_offset) (int, int, \
                 poly_int64 *);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void (*x_initial_elimination_offset) (int, int, \
                 poly_int64 *);\n",
                "\n",
                "  /* The generated constraint entry points \
                 (tm-preds-ops.h).  */\n",
                "  const struct mt_constraint_ops *constraint_ops;\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_surface_define = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c31-descriptor-surface-define",
            "#include \"config.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "/* The descriptor captures the native target \
                 surface; the routing\n",
                "   headers must not send it back through the \
                 descriptor.  The macro\n",
                "   must precede every include: defaults.h reads \
                 it, and tm.h pulls\n",
                "   defaults.h in through backend.h.  */\n",
                "#define MT_NATIVE_TARGET_SURFACE 1\n",
                "\n",
                "#include \"config.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_recog_route = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p08c31-recog-native-surface",
            r##"#if ENABLE_MULTI_TARGET && !defined IN_TARGET_CODE
/* Core code addresses the active target's instruction table through
   the backend descriptor; target code and the registry itself keep
   the underlying array in scope.  */
#define insn_data (this_target_backend->x_insn_data)
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET && !defined IN_TARGET_CODE \
  && !defined MT_NATIVE_TARGET_SURFACE
/* Core code addresses the active target's instruction table through
   the backend descriptor; target code and the registry itself keep
   the underlying array in scope — as does a native descriptor
   surface, whose tm.h renames the array to the target's own.  */
#define insn_data (this_target_backend->x_insn_data)
#endif
"##
            .to_string(),
        ),
    };

    let descriptor_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c31-descriptor-include",
            "#include \"tm_p.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"tm_p.h\"\n",
                "#include \"tm-preds-ops.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_adapters = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c31-descriptor-adapters",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/\
                 p08-descriptor-constraint-ops.cc"
            )
            .to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c31-descriptor-initializer",
            "  backend_initial_elimination_offset,\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  backend_initial_elimination_offset,\n",
                "\n",
                "  &backend_constraint_ops,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let tm_p_headers = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c31-tm-p-headers",
            "\tHEADERS=\"$(tm_p_include_list)\" DEFINES=\"\" \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\tHEADERS=\"$(tm_p_include_list)$(if \
                 $(multi_target_tags), tm-preds-ops.h)\" \\\n",
                "\tDEFINES=\"\" \\\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            ops_header,
            descriptor_field,
            descriptor_surface_define,
            descriptor_recog_route,
            descriptor_include,
            descriptor_adapters,
            descriptor_initializer,
            tm_p_headers,
        ],
        log: vec![
            LogEntry::new(
                "gcc/tm-preds-ops.h",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                None,
                "Keep insn_data unrouted on a native descriptor \
                 surface.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member constraint_ops.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_constraint_ops"),
                "New table; capture the constraint entry points with \
                 the enumerations carried as integers.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("cs-tm_p.h"),
                "Append tm-preds-ops.h to the host tm_p.h in a \
                 multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/31-constraint-ops".into(),
        style_allowances: vec!["dot, space, space, end of comment"],
        title: "Route the constraint surface through the active \
                backend"
            .into(),
        body: vec![
            "The constraint entry points genpreds generates — \
             lookup, satisfaction, length, kind and register class \
             queries, and the register filters — are inline host \
             code over the primary's constraint enumeration, so LRA \
             matched every operand of a secondary's instructions \
             against the primary's constraints and could satisfy no \
             alternative for even a register move. Each descriptor \
             now captures the sixteen entry points inside the \
             target's header context, with constraint numbers, \
             constraint types and register classes crossing as \
             plain integers, since their enumerations are \
             per-target. The host's tm_p.h gains tm-preds-ops.h, \
             which routes the shared spellings through the active \
             capture; ports, the descriptors and generator programs \
             keep their native surfaces. The registry's boot \
             descriptor makes the primary's capture the default, so \
             a compilation without a selected target behaves as \
             today."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
    }
}

/// Commit 32: Pmode and FUNCTION_MODE read the active backend. Both
/// were captured with the other scalars; the flip waited. x86's
/// Pmode reads its own option flags, which under aarch64 evaluate
/// to the 32-bit pointer mode — LRA built SImode stack addresses on
/// a 64-bit target and could not reload them.
fn pmode_flip_commit() -> CommitPlan {
    let flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c32-flips",
            concat!(
                "#undef ARG_POINTER_REGNUM\n",
                "#define ARG_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_arg_pointer_regnum \
                 ())\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef ARG_POINTER_REGNUM\n",
                "#define ARG_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_arg_pointer_regnum \
                 ())\n",
                "#undef Pmode\n",
                "#define Pmode \\\n",
                "  (scalar_int_mode ((scalar_int_mode::from_int) \\\n",
                "\t\t    mt_active_target_scalars->x_pmode ()))\n",
                "#undef FUNCTION_MODE\n",
                "#define FUNCTION_MODE \\\n",
                "  (scalar_int_mode ((scalar_int_mode::from_int) \\\n",
                "\t\t    mt_active_target_scalars->x_function_mode \
                 ()))\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![flips],
        log: vec![
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route Pmode and FUNCTION_MODE through the active \
                 target's scalars in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/32-pmode".into(),
        title: "Read Pmode and FUNCTION_MODE from the active backend"
            .into(),
        body: vec![
            "Both modes were captured with the other per-target \
             scalars; the flip waited for the sites between to \
             land. The primary's Pmode is a runtime read of its own \
             option flags — under a secondary they answer for the \
             wrong target, and LRA built 32-bit stack addresses on \
             a 64-bit target and could not reload them. Since the \
             primary's definitions are already runtime expressions, \
             no host use requires a translation-time constant."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 33: the addressing register classes read the active
/// backend. addresses.h unifies the base and index class macros as
/// host inlines over the primary's definitions, and
/// REGNO_OK_FOR_INDEX_P is used raw — LRA judged every address
/// against x86's base and index classes and could reload none. The
/// descriptor captures four entry points through addresses.h itself
/// compiled in the target's context.
fn addressing_classes_commit() -> CommitPlan {
    let descriptor_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c33-descriptor-fields",
            concat!(
                "  const struct mt_constraint_ops *constraint_ops;\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  const struct mt_constraint_ops *constraint_ops;\n",
                "\n",
                "  /* The addressing register class queries \
                 (addresses.h), with\n",
                "     register classes and rtx codes carried as \
                 integers.  */\n",
                "  int (*x_base_reg_class) (machine_mode, \
                 addr_space_t, int, int,\n",
                "\t\t\t   rtx_insn *);\n",
                "  int (*x_index_reg_class) (rtx_insn *);\n",
                "  bool (*x_ok_for_base_p_1) (unsigned int, \
                 machine_mode,\n",
                "\t\t\t     addr_space_t, int, int, rtx_insn *);\n",
                "  bool (*x_regno_ok_for_index_p) (unsigned int);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let descriptor_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c33-descriptor-include",
            "#include \"tm-preds-ops.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"tm-preds-ops.h\"\n",
                "#include \"regs.h\"\n",
                "#include \"addresses.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_adapters = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c33-descriptor-adapters",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "/* The addressing register class queries, captured \
                 through\n",
                "   addresses.h compiled in this target's own header \
                 context.  */\n",
                "\n",
                "static int\n",
                "backend_base_reg_class (machine_mode mode, \
                 addr_space_t as,\n",
                "\t\t\tint outer_code, int index_code,\n",
                "\t\t\trtx_insn *insn)\n",
                "{\n",
                "  return (int) base_reg_class (mode, as, (enum \
                 rtx_code) outer_code,\n",
                "\t\t\t       (enum rtx_code) index_code, insn);\n",
                "}\n",
                "\n",
                "static int\n",
                "backend_index_reg_class (rtx_insn *insn)\n",
                "{\n",
                "  return (int) index_reg_class (insn);\n",
                "}\n",
                "\n",
                "static bool\n",
                "backend_ok_for_base_p_1 (unsigned int regno, \
                 machine_mode mode,\n",
                "\t\t\t addr_space_t as, int outer_code,\n",
                "\t\t\t int index_code, rtx_insn *insn)\n",
                "{\n",
                "  return ok_for_base_p_1 (regno, mode, as,\n",
                "\t\t\t  (enum rtx_code) outer_code,\n",
                "\t\t\t  (enum rtx_code) index_code, insn);\n",
                "}\n",
                "\n",
                "static bool\n",
                "backend_regno_ok_for_index_p (unsigned int regno)\n",
                "{\n",
                "  return REGNO_OK_FOR_INDEX_P (regno);\n",
                "}\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c33-descriptor-initializer",
            "  &backend_constraint_ops,\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  &backend_constraint_ops,\n",
                "\n",
                "  backend_base_reg_class,\n",
                "  backend_index_reg_class,\n",
                "  backend_ok_for_base_p_1,\n",
                "  backend_regno_ok_for_index_p,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let base_class_route = Edit::Anchored {
        file: "gcc/addresses.h".into(),
        anchor: Anchor::once(
            "p08c33-base-class-route",
            concat!(
                "{\n",
                "#ifdef INSN_BASE_REG_CLASS\n",
                "  return INSN_BASE_REG_CLASS (insn);\n",
                "#else\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "{\n",
                "#if ENABLE_MULTI_TARGET && !defined (IN_TARGET_CODE) \\\n",
                "    && !defined (MT_NATIVE_TARGET_SURFACE)\n",
                "  return ((enum reg_class)\n",
                "\t  this_target_backend->x_base_reg_class (mode, \
                 as,\n",
                "\t\t\t\t\t\t (int) outer_code,\n",
                "\t\t\t\t\t\t (int) index_code,\n",
                "\t\t\t\t\t\t insn));\n",
                "#else\n",
                "#ifdef INSN_BASE_REG_CLASS\n",
                "  return INSN_BASE_REG_CLASS (insn);\n",
                "#else\n",
            )
            .to_string(),
        ),
    };

    let base_class_route_end = Edit::Anchored {
        file: "gcc/addresses.h".into(),
        anchor: Anchor::once(
            "p08c33-base-class-route-end",
            concat!(
                "  return BASE_REG_CLASS;\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  return BASE_REG_CLASS;\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let index_class_route = Edit::Anchored {
        file: "gcc/addresses.h".into(),
        anchor: Anchor::once(
            "p08c33-index-class-route",
            concat!(
                "{\n",
                "#ifdef INSN_INDEX_REG_CLASS\n",
                "  return INSN_INDEX_REG_CLASS (insn);\n",
                "#else\n",
                "  return INDEX_REG_CLASS;\n",
                "#endif\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "{\n",
                "#if ENABLE_MULTI_TARGET && !defined (IN_TARGET_CODE) \\\n",
                "    && !defined (MT_NATIVE_TARGET_SURFACE)\n",
                "  return ((enum reg_class)\n",
                "\t  this_target_backend->x_index_reg_class \
                 (insn));\n",
                "#else\n",
                "#ifdef INSN_INDEX_REG_CLASS\n",
                "  return INSN_INDEX_REG_CLASS (insn);\n",
                "#else\n",
                "  return INDEX_REG_CLASS;\n",
                "#endif\n",
                "#endif\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let ok_for_base_route = Edit::Anchored {
        file: "gcc/addresses.h".into(),
        anchor: Anchor::once(
            "p08c33-ok-for-base-route",
            concat!(
                "{\n",
                "#ifdef REGNO_OK_FOR_INSN_BASE_P\n",
                "  return REGNO_OK_FOR_INSN_BASE_P (regno, insn);\n",
                "#else\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "{\n",
                "#if ENABLE_MULTI_TARGET && !defined (IN_TARGET_CODE) \\\n",
                "    && !defined (MT_NATIVE_TARGET_SURFACE)\n",
                "  return this_target_backend->x_ok_for_base_p_1 \
                 (regno, mode, as,\n",
                "\t\t\t\t\t\t (int) outer_code,\n",
                "\t\t\t\t\t\t (int) index_code,\n",
                "\t\t\t\t\t\t insn);\n",
                "#else\n",
                "#ifdef REGNO_OK_FOR_INSN_BASE_P\n",
                "  return REGNO_OK_FOR_INSN_BASE_P (regno, insn);\n",
                "#else\n",
            )
            .to_string(),
        ),
    };

    let ok_for_base_route_end = Edit::Anchored {
        file: "gcc/addresses.h".into(),
        anchor: Anchor::once(
            "p08c33-ok-for-base-route-end",
            concat!(
                "  return REGNO_OK_FOR_BASE_P (regno);\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  return REGNO_OK_FOR_BASE_P (regno);\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
                "#endif\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let index_p_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c33-index-p-flip",
            concat!(
                "#undef FUNCTION_MODE\n",
                "#define FUNCTION_MODE \\\n",
                "  (scalar_int_mode ((scalar_int_mode::from_int) \\\n",
                "\t\t    mt_active_target_scalars->x_function_mode \
                 ()))\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef FUNCTION_MODE\n",
                "#define FUNCTION_MODE \\\n",
                "  (scalar_int_mode ((scalar_int_mode::from_int) \\\n",
                "\t\t    mt_active_target_scalars->x_function_mode \
                 ()))\n",
                "#undef REGNO_OK_FOR_INDEX_P\n",
                "#define REGNO_OK_FOR_INDEX_P(REGNO) \\\n",
                "  (this_target_backend->x_regno_ok_for_index_p \
                 (REGNO))\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_fields,
            descriptor_include,
            descriptor_adapters,
            descriptor_initializer,
            base_class_route,
            base_class_route_end,
            index_class_route,
            ok_for_base_route,
            ok_for_base_route_end,
            index_p_flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members for the addressing register class \
                 queries.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_base_reg_class"),
                "New function; likewise its three siblings, captured \
                 through addresses.h in the target's context.",
            ),
            LogEntry::new(
                "gcc/addresses.h",
                Some("base_reg_class"),
                "Route through the active backend in a multi-target \
                 host; likewise index_reg_class and \
                 ok_for_base_p_1.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route REGNO_OK_FOR_INDEX_P through the active \
                 backend in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/33-addressing-classes".into(),
        title: "Read the addressing register classes from the active \
                backend"
            .into(),
        body: vec![
            "addresses.h unifies the base and index register class \
             macros as host inline code over the primary's \
             definitions, and REGNO_OK_FOR_INDEX_P is used raw in \
             several passes, so LRA judged every address of a \
             secondary's code against the primary's classes and \
             register numbers and could reload none of them. The \
             descriptor captures the three addresses.h wrappers — \
             compiled once per target inside its own header \
             context, where the macro maze resolves natively — and \
             the index predicate beside them, with register classes \
             and rtx codes carried as integers across the surface."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 34: the argument cursors host code holds read the active
/// backend. INIT_CUMULATIVE_ARGS is the primary's macro over locals
/// of the primary's own CUMULATIVE_ARGS type, so a secondary's hooks
/// read another layout — function_arg pushed register arguments to
/// the stack and the prologue keyed off garbage. The descriptor
/// captures the init family, and every host cursor pads to the
/// largest enabled target.
fn cumulative_args_init_commit() -> CommitPlan {
    let edits = vec![
        Edit::Anchored {
            file: "gcc/calls.cc".into(),
            anchor: Anchor::all("p08c34-decl-0", r##"  CUMULATIVE_ARGS args_so_far_v;
  cumulative_args_t args_so_far;
"##, 2),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  /* The active target's cursor may be larger than the primary's.  */
  union
  {
    CUMULATIVE_ARGS args_so_far_v;
    char mt_args_so_far_pad[MT_MAX_CUMULATIVE_ARGS_SIZE];
  };
#else
  CUMULATIVE_ARGS args_so_far_v;
#endif
  cumulative_args_t args_so_far;
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/dse.cc".into(),
            anchor: Anchor::once("p08c34-decl-1", r##"  CUMULATIVE_ARGS args_so_far_v;
  cumulative_args_t args_so_far;
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  /* The active target's cursor may be larger than the primary's.  */
  union
  {
    CUMULATIVE_ARGS args_so_far_v;
    char mt_args_so_far_pad[MT_MAX_CUMULATIVE_ARGS_SIZE];
  };
#else
  CUMULATIVE_ARGS args_so_far_v;
#endif
  cumulative_args_t args_so_far;
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/var-tracking.cc".into(),
            anchor: Anchor::once("p08c34-decl-2", r##"  CUMULATIVE_ARGS args_so_far_v;
  cumulative_args_t args_so_far;
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  /* The active target's cursor may be larger than the primary's.  */
  union
  {
    CUMULATIVE_ARGS args_so_far_v;
    char mt_args_so_far_pad[MT_MAX_CUMULATIVE_ARGS_SIZE];
  };
#else
  CUMULATIVE_ARGS args_so_far_v;
#endif
  cumulative_args_t args_so_far;
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/function.cc".into(),
            anchor: Anchor::once("p08c34-decl-3", r##"  CUMULATIVE_ARGS args_so_far_v;
  cumulative_args_t args_so_far;
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  /* The active target's cursor may be larger than the primary's.  */
  union
  {
    CUMULATIVE_ARGS args_so_far_v;
    char mt_args_so_far_pad[MT_MAX_CUMULATIVE_ARGS_SIZE];
  };
#else
  CUMULATIVE_ARGS args_so_far_v;
#endif
  cumulative_args_t args_so_far;
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/expr.cc".into(),
            anchor: Anchor::once("p08c34-decl-4", r##"    CUMULATIVE_ARGS args_so_far_v;
    cumulative_args_t args_so_far;
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
    /* The active target's cursor may be larger than the primary's.  */
    union
    {
      CUMULATIVE_ARGS args_so_far_v;
      char mt_args_so_far_pad[MT_MAX_CUMULATIVE_ARGS_SIZE];
    };
#else
    CUMULATIVE_ARGS args_so_far_v;
#endif
    cumulative_args_t args_so_far;
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/function.cc".into(),
            anchor: Anchor::once("p08c34-init-incoming-5", r##"#ifdef INIT_CUMULATIVE_INCOMING_ARGS
  INIT_CUMULATIVE_INCOMING_ARGS (all->args_so_far_v, fntype, NULL_RTX);
#else
  INIT_CUMULATIVE_ARGS (all->args_so_far_v, fntype, NULL_RTX,
			current_function_decl, -1);
#endif
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  this_target_backend->x_init_cumulative_incoming_args
    (&all->args_so_far_v, fntype, NULL_RTX, current_function_decl);
#else
#ifdef INIT_CUMULATIVE_INCOMING_ARGS
  INIT_CUMULATIVE_INCOMING_ARGS (all->args_so_far_v, fntype, NULL_RTX);
#else
  INIT_CUMULATIVE_ARGS (all->args_so_far_v, fntype, NULL_RTX,
			current_function_decl, -1);
#endif
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/calls.cc".into(),
            anchor: Anchor::once("p08c34-init-call-6", r##"  INIT_CUMULATIVE_ARGS (args_so_far_v, funtype, NULL_RTX, fndecl, n_named_args);
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  this_target_backend->x_init_cumulative_args (&args_so_far_v, funtype,
						NULL_RTX, fndecl,
						n_named_args);
#else
  INIT_CUMULATIVE_ARGS (args_so_far_v, funtype, NULL_RTX, fndecl, n_named_args);
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/calls.cc".into(),
            anchor: Anchor::once("p08c34-init-libcall-7", r##"#ifdef INIT_CUMULATIVE_LIBCALL_ARGS
  INIT_CUMULATIVE_LIBCALL_ARGS (args_so_far_v, outmode, fun);
#else
  INIT_CUMULATIVE_ARGS (args_so_far_v, NULL_TREE, fun, 0, nargs);
#endif
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  this_target_backend->x_init_cumulative_libcall_args (&args_so_far_v,
						       (int) outmode, fun,
						       nargs);
#else
#ifdef INIT_CUMULATIVE_LIBCALL_ARGS
  INIT_CUMULATIVE_LIBCALL_ARGS (args_so_far_v, outmode, fun);
#else
  INIT_CUMULATIVE_ARGS (args_so_far_v, NULL_TREE, fun, 0, nargs);
#endif
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/dse.cc".into(),
            anchor: Anchor::once("p08c34-init-8", r##"  INIT_CUMULATIVE_ARGS (args_so_far_v, TREE_TYPE (fn), NULL_RTX, 0, 3);
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  this_target_backend->x_init_cumulative_args (&args_so_far_v,
						TREE_TYPE (fn), NULL_RTX,
						NULL_TREE, 3);
#else
  INIT_CUMULATIVE_ARGS (args_so_far_v, TREE_TYPE (fn), NULL_RTX, 0, 3);
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/expr.cc".into(),
            anchor: Anchor::once("p08c34-init-9", r##"    INIT_CUMULATIVE_ARGS (args_so_far_v, TREE_TYPE (fn), NULL_RTX, 0, 3);
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
    this_target_backend->x_init_cumulative_args (&args_so_far_v,
						  TREE_TYPE (fn), NULL_RTX,
						  NULL_TREE, 3);
#else
    INIT_CUMULATIVE_ARGS (args_so_far_v, TREE_TYPE (fn), NULL_RTX, 0, 3);
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/var-tracking.cc".into(),
            anchor: Anchor::once("p08c34-init-a-10", r##"		  INIT_CUMULATIVE_ARGS (args_so_far_v, type, NULL_RTX, fndecl,
					nargs + 1);
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
		  this_target_backend->x_init_cumulative_args
		    (&args_so_far_v, type, NULL_RTX, fndecl, nargs + 1);
#else
		  INIT_CUMULATIVE_ARGS (args_so_far_v, type, NULL_RTX, fndecl,
					nargs + 1);
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/var-tracking.cc".into(),
            anchor: Anchor::once("p08c34-init-b-11", r##"		INIT_CUMULATIVE_ARGS (args_so_far_v, type, NULL_RTX, fndecl,
				      nargs);
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
		this_target_backend->x_init_cumulative_args
		  (&args_so_far_v, type, NULL_RTX, fndecl, nargs);
#else
		INIT_CUMULATIVE_ARGS (args_so_far_v, type, NULL_RTX, fndecl,
				      nargs);
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/function.cc".into(),
            anchor: Anchor::once("p08c34-info-copy-12", r##"  crtl->args.info = all.args_so_far_v;
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET
  /* The pad carries the active target's tail of the cursor.  */
  memcpy (&crtl->args.info, &all.args_so_far_v,
	  MT_MAX_CUMULATIVE_ARGS_SIZE);
#else
  crtl->args.info = all.args_so_far_v;
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-backend.h".into(),
            anchor: Anchor::once("p08c34-fields-13", r##"  bool (*x_regno_ok_for_index_p) (unsigned int);
};
"##),
            operation: Operation::Replace(r##"  bool (*x_regno_ok_for_index_p) (unsigned int);

  /* The INIT_CUMULATIVE_ARGS family, writing the target's cursor
     through the untyped pointer.  */
  void (*x_init_cumulative_args) (void *, tree, rtx, tree, int);
  void (*x_init_cumulative_incoming_args) (void *, tree, rtx, tree);
  void (*x_init_cumulative_libcall_args) (void *, int, rtx, int);
};
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-backend-def.cc".into(),
            anchor: Anchor::once("p08c34-thunks-14", r##"/* C++ gives a const object internal linkage unless it is declared
   extern first; the registry must see this symbol.  */
"##),
            operation: Operation::Replace(r##"/* The INIT_CUMULATIVE_ARGS family, writing the target's cursor
   through the untyped pointer.  */

static void
backend_init_cumulative_args (void *cum, tree fntype ATTRIBUTE_UNUSED,
			      rtx libname ATTRIBUTE_UNUSED,
			      tree fndecl ATTRIBUTE_UNUSED,
			      int n_named_args ATTRIBUTE_UNUSED)
{
  CUMULATIVE_ARGS *pcum = (CUMULATIVE_ARGS *) cum;
  INIT_CUMULATIVE_ARGS (*pcum, fntype, libname, fndecl, n_named_args);
}

static void
backend_init_cumulative_incoming_args (void *cum,
				       tree fntype ATTRIBUTE_UNUSED,
				       rtx libname ATTRIBUTE_UNUSED,
				       tree fndecl ATTRIBUTE_UNUSED)
{
  CUMULATIVE_ARGS *pcum = (CUMULATIVE_ARGS *) cum;
#ifdef INIT_CUMULATIVE_INCOMING_ARGS
  INIT_CUMULATIVE_INCOMING_ARGS (*pcum, fntype, libname);
#else
  INIT_CUMULATIVE_ARGS (*pcum, fntype, libname, fndecl, -1);
#endif
}

static void
backend_init_cumulative_libcall_args (void *cum,
				      int outmode ATTRIBUTE_UNUSED,
				      rtx fun ATTRIBUTE_UNUSED,
				      int nargs ATTRIBUTE_UNUSED)
{
  CUMULATIVE_ARGS *pcum = (CUMULATIVE_ARGS *) cum;
#ifdef INIT_CUMULATIVE_LIBCALL_ARGS
  INIT_CUMULATIVE_LIBCALL_ARGS (*pcum, (machine_mode) outmode, fun);
#else
  INIT_CUMULATIVE_ARGS (*pcum, NULL_TREE, fun, NULL_TREE, nargs);
#endif
}

/* C++ gives a const object internal linkage unless it is declared
   extern first; the registry must see this symbol.  */
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-backend-def.cc".into(),
            anchor: Anchor::once("p08c34-init-15", r##"  backend_regno_ok_for_index_p,
};
"##),
            operation: Operation::Replace(r##"  backend_regno_ok_for_index_p,

  backend_init_cumulative_args,
  backend_init_cumulative_incoming_args,
  backend_init_cumulative_libcall_args,
};
"##.to_string()),
        },
    ];

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members for the INIT_CUMULATIVE_ARGS family.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_init_cumulative_args"),
                "New function; likewise its two siblings.",
            ),
            LogEntry::new(
                "gcc/function.cc",
                Some("assign_parms_initialize"),
                "Initialize the incoming cursor through the active \
                 backend; pad the cursor to the largest enabled \
                 target and copy it whole into crtl->args.info.",
            ),
            LogEntry::new(
                "gcc/calls.cc",
                Some("expand_call"),
                "Likewise for the outgoing cursors.",
            ),
            LogEntry::new(
                "gcc/calls.cc",
                Some("emit_library_call_value_1"),
                "Likewise.",
            ),
            LogEntry::new("gcc/dse.cc", Some("get_call_args"), "Likewise."),
            LogEntry::new(
                "gcc/expr.cc",
                Some("block_move_libcall_safe_for_call_parm"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/var-tracking.cc",
                Some("prepare_call_arguments"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/34-cumulative-args-init".into(),
        title: "Initialize argument cursors through the active \
                backend"
            .into(),
        body: vec![
            "INIT_CUMULATIVE_ARGS and its incoming and libcall \
             variants are the primary's macros, expanded in host \
             code over locals of the primary's own CUMULATIVE_ARGS \
             type, so under a secondary its hooks read another \
             layout entirely: function_arg pushed register arguments \
             to the stack, and the prologue keyed its ISA mode off \
             garbage. The descriptor captures the family as \
             callables writing through an untyped pointer, every \
             host cursor becomes a union padded to the largest \
             enabled target's, and assign_parms copies the whole \
             padded cursor into crtl->args.info, whose pad the \
             layout commit reserved."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 35: the generator programs number modes in the union.
/// genemit's byte-encoded rtl templates carry raw mode numbers, but
/// the generators ran against the host's or their target's own
/// insn-modes.h and min tables while the compiler proper numbers
/// modes in the union — the decoder built a stack adjustment whose
/// PLUS carried another target's mode. genmodes-merge grows -m,
/// emitting a target's generator-facing min tables at the union
/// numbering, and every generator build gets the union headers.
fn generator_union_modes_commit() -> CommitPlan {
    let edits = vec![
        Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::once("p08c35-doc", r##"   With -h the tool emits the union insn-modes.h, with -i the
   matching insn-modes-inline.h, and with -d <target> the value
   tables of one target at the union numbering (mode-tables.h);
   without a flag, a report of the union.

   Usage: genmodes-merge [-h|-i|-d <target>] <name>=<dump> ...  */
"##),
            operation: Operation::Replace(r##"   With -h the tool emits the union insn-modes.h, with -i the
   matching insn-modes-inline.h, with -d <target> the value
   tables of one target at the union numbering (mode-tables.h),
   and with -m <target> the generator-facing min-insn-modes.cc of
   one target at the union numbering;
   without a flag, a report of the union.

   Usage: genmodes-merge [-h|-i|-d <target>|-m <target>]
     <name>=<dump> ...  */
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::once("p08c35-emitters", r##"/* Emit the value tables of the target named TARGET_NAME at the union
   mode numbering, as a mode_tables instance.  */
"##),
            operation: Operation::Replace(r##"/* Row producers and emission for -m: the generator-facing
   min-insn-modes.cc of one target at the union numbering.  */

static std::string
name_row (size_t i, size_t)
{
  return "\"" + union_modes[i].name + "\"";
}

static std::string
class_row (size_t i, size_t)
{
  return mode_class_names[union_modes[i].cl];
}

/* Emit one standalone array of the union min tables: DECLARATION
   carries the type and name, with one row per union mode from ROW and
   absent-mode rows filled with FILLER.  A null FILLER marks a row
   producer that is defined for every union mode.  */

static void
emit_min_table (const char *declaration, size_t target,
		const char *filler, std::string (*row) (size_t, size_t))
{
  printf ("%s[NUM_MACHINE_MODES] =\n{\n", declaration);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      std::string text;
      if (filler == NULL || union_modes[i].per_target[target].present)
	text = row (i, target);
      else
	text = filler;
      printf ("  %s,\t\t/* %s */\n", text.c_str (),
	      union_modes[i].name.c_str ());
    }
  printf ("};\n\n");
}

/* Emit the min-insn-modes.cc of the target named TARGET_NAME at the
   union mode numbering: the shape genmodes -m emits, with the union's
   indexes and the target's own values, so that the generator programs
   that build a target's code number modes exactly as the compiler
   proper does.  */

static void
emit_min_tables (const std::string &target_name)
{
  size_t target = target_names.size ();
  for (size_t i = 0; i < target_names.size (); i++)
    if (target_names[i] == target_name)
      target = i;
  if (target == target_names.size ())
    fatal ("%s is not one of the dumped targets", target_name.c_str ());

  printf ("/* Generated automatically by genmodes-merge from the mode"
	  " tables of:");
  for (size_t i = 0; i < target_names.size (); i++)
    printf (" %s", target_names[i].c_str ());
  printf (".\n   The generator-facing tables of target %s at the union"
	  " mode\n   numbering.  */\n\n", target_name.c_str ());
  printf ("#include \"bconfig.h\"\n"
	  "#include \"system.h\"\n"
	  "#include \"coretypes.h\"\n\n");
  emit_min_table ("const char *const mode_name", target, NULL, name_row);
  emit_min_table ("const unsigned char mode_class", target, NULL,
		  class_row);
  std::string nunits_filler = poly_row (1);
  emit_min_table ("poly_uint16 mode_nunits", target,
		  nunits_filler.c_str (), nunits_row);
  emit_min_table ("CONST_MODE_WIDER unsigned short mode_next", target,
		  "E_VOIDmode", next_row);
  emit_min_table ("CONST_MODE_WIDER unsigned short mode_wider", target,
		  "E_VOIDmode", wider_row);
  emit_min_table ("CONST_MODE_WIDER unsigned short mode_2xwider", target,
		  "E_VOIDmode", wider_2x_row);
  emit_min_table ("CONST_MODE_INNER unsigned short mode_inner", target,
		  "E_VOIDmode", inner_row);

  printf ("CONST_MODE_NARROWEST unsigned short "
	  "class_narrowest_mode[MAX_MODE_CLASS] =\n{\n");
  for (int cl = 0; cl < MAX_MODE_CLASS; cl++)
    {
      std::string narrowest = "-";
      /* genmodes never counts a boolean mode as a class's narrowest,
	 keeping BImode out of the MODE_INT iteration range.  */
      for (size_t i = 0; i < union_modes.size (); i++)
	if (union_modes[i].cl == cl
	    && union_modes[i].per_target[target].present
	    && !union_modes[i].per_target[target].boolean_flag)
	  {
	    narrowest = union_modes[i].name;
	    break;
	  }
      printf ("  %s,\t\t/* %s */\n",
	      mode_reference (narrowest).c_str (), mode_class_names[cl]);
    }
  printf ("};\n");
}

/* Emit the value tables of the target named TARGET_NAME at the union
   mode numbering, as a mode_tables instance.  */
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::once("p08c35-decl", r##"  std::string core_target;
"##),
            operation: Operation::Replace(r##"  std::string core_target;
  std::string min_target;
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::once("p08c35-branch", r##"  else if (argc > 2 && !strcmp (argv[1], "-c"))
    {
      core_target = argv[2];
      first_argument = 3;
    }
"##),
            operation: Operation::Replace(r##"  else if (argc > 2 && !strcmp (argv[1], "-c"))
    {
      core_target = argv[2];
      first_argument = 3;
    }
  else if (argc > 2 && !strcmp (argv[1], "-m"))
    {
      min_target = argv[2];
      first_argument = 3;
    }
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::once("p08c35-usage", r##"    fatal ("usage: %s [-h|-i|-d <target>|-c <target>] <name>=<dump> ...",
	   progname);
"##),
            operation: Operation::Replace(r##"    fatal ("usage: %s [-h|-i|-d <target>|-c <target>|-m <target>]"
	   " <name>=<dump> ...", progname);
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/genmodes-merge.cc".into(),
            anchor: Anchor::once("p08c35-dispatch", r##"  if (emit_header || emit_inline || !tables_target.empty ()
      || !core_target.empty ())
    {
      if (emit_header)
	emit_union_header ();
      else if (emit_inline)
	emit_union_inline_header ();
      else if (!core_target.empty ())
	emit_core_tables (core_target);
      else
	emit_target_tables (tables_target);
"##),
            operation: Operation::Replace(r##"  if (emit_header || emit_inline || !tables_target.empty ()
      || !core_target.empty () || !min_target.empty ())
    {
      if (emit_header)
	emit_union_header ();
      else if (emit_inline)
	emit_union_inline_header ();
      else if (!core_target.empty ())
	emit_core_tables (core_target);
      else if (!min_target.empty ())
	emit_min_tables (min_target);
      else
	emit_target_tables (tables_target);
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::once("p08c35-host-min", r##"s-modes-m: build/genmodes$(build_exeext)
	$(RUN_GEN) build/genmodes$(build_exeext) -m $(mt_poly_flag) \
	  > tmp-min-modes.cc
"##),
            operation: Operation::Replace(r##"s-modes-m: build/genmodes$(build_exeext) \
  $(if $(multi_target_tags),$(mt_mode_dumps) \
    build/genmodes-merge$(build_exeext))
	$(if $(multi_target_tags),$(RUN_GEN) \
	  build/genmodes-merge$(build_exeext) -m \
	  $(firstword $(multi_target_tags)) \
	  $(mt_dump_arguments),$(RUN_GEN) \
	  build/genmodes$(build_exeext) -m $(mt_poly_flag)) \
	  > tmp-min-modes.cc
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::once("p08c35-tag-min", r##"$(multi_target_tags:%=mt-%/min-insn-modes.cc): mt-%/min-insn-modes.cc: \
  build/mt-%/genmodes$(build_exeext) mt-poly-coeffs
	$(RUN_GEN) build/mt-$*/genmodes$(build_exeext) -m \
	  $(mt_poly_flag) > tmp-mt-$*-min-modes.cc
"##),
            operation: Operation::Replace(r##"$(multi_target_tags:%=mt-%/min-insn-modes.cc): mt-%/min-insn-modes.cc: \
  $(mt_mode_dumps) build/genmodes-merge$(build_exeext)
	$(RUN_GEN) build/genmodes-merge$(build_exeext) -m $* \
	  $(mt_dump_arguments) > tmp-mt-$*-min-modes.cc
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::once("p08c35-build-context-flags", r##"$(multi_target_tags:%=build/mt-%/min-insn-modes.o): \
"##),
            operation: Operation::Replace(r##"# The union headers carry the superset polynomial coefficient
# count; a target unit's compile predefines the target's own, so
# that target code with fixed-size modes keeps its fixed-size view.
mt_build_context_flags = -I mt-union -DMT_NATIVE_POLY_COEFFS=`sed -n \
    's/^param poly_int_coeffs //p' mt-$*/insn-modes.dump`

$(multi_target_tags:%=build/mt-%/min-insn-modes.o): \
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::all("p08c35-build-includes", r##"	$(COMPILER_FOR_BUILD) -c $(BUILD_COMPILERFLAGS) -I mt-$* \
"##, 23),
            operation: Operation::Replace(r##"	$(COMPILER_FOR_BUILD) -c $(BUILD_COMPILERFLAGS) \
	  $(mt_build_context_flags) -I mt-$* \
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::once("p08c35-build-cppflags", r##"BUILD_CPPFLAGS= -I. -I$(@D) -I$(srcdir) -I$(srcdir)/$(@D) \
"##),
            operation: Operation::Replace(r##"BUILD_CPPFLAGS= $(if $(multi_target_tags),-I mt-union) \
		-I. -I$(@D) -I$(srcdir) -I$(srcdir)/$(@D) \
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::once("p08c35-ctx-prereq", r##"mt_context_prerequisites = mt-%/tm.h mt-%/options.h \
  mt-%/mt-options-pad.h \
  mt-%/insn-constants.h mt-%/insn-modes.h mt-%/insn-modes-inline.h \
"##),
            operation: Operation::Replace(r##"mt_context_prerequisites = mt-%/tm.h mt-%/options.h \
  mt-%/mt-options-pad.h \
  mt-union/insn-modes.h mt-union/insn-modes-inline.h \
  mt-%/insn-constants.h mt-%/insn-modes.h mt-%/insn-modes-inline.h \
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/Makefile.in".into(),
            anchor: Anchor::once("p08c35-coretypes-h", r##"CORETYPES_H = coretypes.h insn-modes.h signop.h wide-int.h wide-int-print.h \
  insn-modes-inline.h $(MACHMODE_H) double-int.h align.h poly-int.h \
  poly-int-types.h
"##),
            operation: Operation::Replace(r##"CORETYPES_H = coretypes.h \
  $(if $(multi_target_tags),mt-union/insn-modes.h \
    mt-union/insn-modes-inline.h) \
  insn-modes.h signop.h wide-int.h wide-int-print.h \
  insn-modes-inline.h $(MACHMODE_H) double-int.h align.h poly-int.h \
  poly-int-types.h
"##.to_string()),
        },
    ];

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("emit_min_tables"),
                "New function, with emit_min_table and the name and \
                 class rows; emit a target's generator-facing min \
                 tables at the union numbering under a new -m flag.",
            ),
            LogEntry::new(
                "gcc/genmodes-merge.cc",
                Some("main"),
                "Accept -m.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-modes-m"),
                "In a multi-target build, generate the host \
                 min-insn-modes.cc from the merge at the union \
                 numbering, with the primary target's values.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/min-insn-modes.cc"),
                "Generate it from the merge, likewise.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("BUILD_CPPFLAGS"),
                "Resolve insn-modes.h to the union headers in every \
                 generator compile of a multi-target build.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_context_prerequisites"),
                "Depend on the union headers.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt_build_context_flags"),
                "New variable: the union headers and the target's own \
                 polynomial coefficient count.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("CORETYPES_H"),
                "Carry the union headers, so their consumers rebuild \
                 with them.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/35-generator-union-modes".into(),
        title: "Number modes in the union throughout the generators"
            .into(),
        body: vec![
            "genemit compresses rtl templates into byte encodings \
             that carry raw mode numbers, and the expander decodes \
             them at run time, so the generators and the compiler \
             proper must agree on the numbering. They did not: the \
             compiler numbers modes in the union of the enabled \
             targets, while each generator ran against the host's \
             or its own target's insn-modes.h and min tables — a \
             secondary's stack adjustment decoded with another \
             target's mode, and only the habit of ending common \
             expanders in C bodies had hidden the same skew in the \
             primary's own encodings. genmodes-merge now emits, \
             under a new -m flag, a target's generator-facing min \
             tables at the union numbering — the union's indexes, \
             the target's own values and link chains — and every \
             generator build resolves insn-modes.h to the union \
             headers: the host's through BUILD_CPPFLAGS and its \
             min-insn-modes.cc regenerated from the merge, each \
             secondary's through its build rules. Symbolically \
             generated code is unaffected; the numbering is what \
             changes hands."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![
            "there should be no space before a left square bracket",
            "dot, space, space, end of comment",
        ],
    }
}

/// Commit 36: the block-move cost macros read the active backend.
/// MOVE_MAX and the RATIO family on the primary read its own cost
/// tables — under a secondary the inliner's size estimates
/// dereferenced them and crashed. All join the captured scalars,
/// with the ratios carrying their speed argument.
fn move_cost_flip_commit() -> CommitPlan {
    let scalars_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c36-scalars-members",
            concat!(
                "  int (*x_arg_pointer_regnum) (void);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  int (*x_arg_pointer_regnum) (void);\n",
                "  int (*x_move_max) (void);\n",
                "  int (*x_move_max_pieces) (void);\n",
                "  int (*x_store_max_pieces) (void);\n",
                "  int (*x_compare_max_pieces) (void);\n",
                "  int (*x_move_ratio) (int);\n",
                "  int (*x_clear_ratio) (int);\n",
                "  int (*x_set_ratio) (int);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_functions = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c36-capture-functions",
            concat!(
                "static int\n",
                "scalar_arg_pointer_regnum (void)\n",
                "{\n",
                "  return ARG_POINTER_REGNUM;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static int\n",
                "scalar_arg_pointer_regnum (void)\n",
                "{\n",
                "  return ARG_POINTER_REGNUM;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_move_max (void)\n",
                "{\n",
                "  return MOVE_MAX;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_move_max_pieces (void)\n",
                "{\n",
                "  return MOVE_MAX_PIECES;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_store_max_pieces (void)\n",
                "{\n",
                "  return STORE_MAX_PIECES;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_compare_max_pieces (void)\n",
                "{\n",
                "  return COMPARE_MAX_PIECES;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_move_ratio (int speed)\n",
                "{\n",
                "  return MOVE_RATIO (speed != 0);\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_clear_ratio (int speed)\n",
                "{\n",
                "  return CLEAR_RATIO (speed != 0);\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_set_ratio (int speed)\n",
                "{\n",
                "  return SET_RATIO (speed != 0);\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c36-capture-initializer",
            "  scalar_arg_pointer_regnum,\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  scalar_arg_pointer_regnum,\n",
                "  scalar_move_max,\n",
                "  scalar_move_max_pieces,\n",
                "  scalar_store_max_pieces,\n",
                "  scalar_compare_max_pieces,\n",
                "  scalar_move_ratio,\n",
                "  scalar_clear_ratio,\n",
                "  scalar_set_ratio,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c36-flips",
            concat!(
                "#undef ARG_POINTER_REGNUM\n",
                "#define ARG_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_arg_pointer_regnum \
                 ())\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef ARG_POINTER_REGNUM\n",
                "#define ARG_POINTER_REGNUM \\\n",
                "  (mt_active_target_scalars->x_arg_pointer_regnum \
                 ())\n",
                "#undef MOVE_MAX\n",
                "#define MOVE_MAX (mt_active_target_scalars->x_move_max \
                 ())\n",
                "#undef MOVE_MAX_PIECES\n",
                "#define MOVE_MAX_PIECES \\\n",
                "  (mt_active_target_scalars->x_move_max_pieces ())\n",
                "#undef STORE_MAX_PIECES\n",
                "#define STORE_MAX_PIECES \\\n",
                "  (mt_active_target_scalars->x_store_max_pieces ())\n",
                "#undef COMPARE_MAX_PIECES\n",
                "#define COMPARE_MAX_PIECES \\\n",
                "  (mt_active_target_scalars->x_compare_max_pieces \
                 ())\n",
                "#undef MOVE_RATIO\n",
                "#define MOVE_RATIO(SPEED) \\\n",
                "  (mt_active_target_scalars->x_move_ratio ((int) \
                 (SPEED)))\n",
                "#undef CLEAR_RATIO\n",
                "#define CLEAR_RATIO(SPEED) \\\n",
                "  (mt_active_target_scalars->x_clear_ratio ((int) \
                 (SPEED)))\n",
                "#undef SET_RATIO\n",
                "#define SET_RATIO(SPEED) \\\n",
                "  (mt_active_target_scalars->x_set_ratio ((int) \
                 (SPEED)))\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalars_members,
            capture_functions,
            capture_initializer,
            flips,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New members for MOVE_MAX, the PIECES bounds and the \
                 RATIO family.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_move_max"),
                "New function; likewise its six siblings.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route them through the active target's scalars in \
                 multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/36-move-cost-scalars".into(),
        title: "Read the block-move cost macros from the active \
                backend"
            .into(),
        body: vec![
            "MOVE_MAX, the MAX_PIECES bounds and the MOVE, CLEAR and \
             SET ratios on the primary read its own tuning cost \
             tables, so under a secondary the inliner's size \
             estimates dereferenced another target's table pointer \
             and crashed. All join the captured per-target scalars, \
             the ratios carrying their speed argument; the flips \
             sit ahead of the defaults that derive the PIECES \
             bounds, keeping the derivations routed as well."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 37: the assembly directive macros read the active backend.
/// TYPE_OPERAND_FMT, GLOBAL_ASM_OP and FUNCTION_BOUNDARY are the
/// primary's in host varasm and tree layout — a secondary's output
/// carried @function for %function, .globl for .global, and no
/// function alignment.
fn asm_directive_scalars_commit() -> CommitPlan {
    let scalars_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c37-scalars-members",
            concat!(
                "  int (*x_set_ratio) (int);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  int (*x_set_ratio) (int);\n",
                "  const char *(*x_type_operand_fmt) (void);\n",
                "  const char *(*x_global_asm_op) (void);\n",
                "  int (*x_function_boundary) (void);\n",
                "  void (*x_asm_output_align) (FILE *, int);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_functions = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c37-capture-functions",
            concat!(
                "static int\n",
                "scalar_set_ratio (int speed)\n",
                "{\n",
                "  return SET_RATIO (speed != 0);\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static int\n",
                "scalar_set_ratio (int speed)\n",
                "{\n",
                "  return SET_RATIO (speed != 0);\n",
                "}\n",
                "\n",
                "static const char *\n",
                "scalar_type_operand_fmt (void)\n",
                "{\n",
                "  return TYPE_OPERAND_FMT;\n",
                "}\n",
                "\n",
                "static const char *\n",
                "scalar_global_asm_op (void)\n",
                "{\n",
                "  return GLOBAL_ASM_OP;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_function_boundary (void)\n",
                "{\n",
                "  return FUNCTION_BOUNDARY;\n",
                "}\n",
                "\n",
                "/* The directive's operand convention is the \
                 target's own: some\n",
                "   ports write a byte count, others the power of \
                 two.  */\n",
                "static void\n",
                "scalar_asm_output_align (FILE *file, int align_log)\n",
                "{\n",
                "  ASM_OUTPUT_ALIGN (file, align_log);\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c37-capture-initializer",
            "  scalar_set_ratio,\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  scalar_set_ratio,\n",
                "  scalar_type_operand_fmt,\n",
                "  scalar_global_asm_op,\n",
                "  scalar_function_boundary,\n",
                "  scalar_asm_output_align,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c37-flips",
            concat!(
                "#undef SET_RATIO\n",
                "#define SET_RATIO(SPEED) \\\n",
                "  (mt_active_target_scalars->x_set_ratio ((int) \
                 (SPEED)))\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef SET_RATIO\n",
                "#define SET_RATIO(SPEED) \\\n",
                "  (mt_active_target_scalars->x_set_ratio ((int) \
                 (SPEED)))\n",
                "#undef TYPE_OPERAND_FMT\n",
                "#define TYPE_OPERAND_FMT \\\n",
                "  (mt_active_target_scalars->x_type_operand_fmt ())\n",
                "#undef GLOBAL_ASM_OP\n",
                "#define GLOBAL_ASM_OP \
                 (mt_active_target_scalars->x_global_asm_op ())\n",
                "#undef FUNCTION_BOUNDARY\n",
                "#define FUNCTION_BOUNDARY \\\n",
                "  (mt_active_target_scalars->x_function_boundary ())\n",
                "#undef ASM_OUTPUT_ALIGN\n",
                "#define ASM_OUTPUT_ALIGN(FILE, LOG) \\\n",
                "  (mt_active_target_scalars->x_asm_output_align \
                 ((FILE), (LOG)))\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalars_members,
            capture_functions,
            capture_initializer,
            flips,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New members for TYPE_OPERAND_FMT, GLOBAL_ASM_OP, \
                 FUNCTION_BOUNDARY and ASM_OUTPUT_ALIGN.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_type_operand_fmt"),
                "New function; likewise its three siblings.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route them through the active target's scalars in \
                 multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/37-asm-directive-scalars".into(),
        title: "Read the assembly directive macros from the active \
                backend"
            .into(),
        body: vec![
            "TYPE_OPERAND_FMT, GLOBAL_ASM_OP and FUNCTION_BOUNDARY \
             are expanded in host varasm and tree layout, so a \
             secondary's assembly carried the primary's spellings — \
             @function for %function, .globl for .global — and its \
             functions lost their alignment, since the primary \
             aligns functions on bytes — and ASM_OUTPUT_ALIGN wrote \
             the primary's operand convention, a byte count where \
             the secondary's assembler reads a power of two. All \
             four join the captured per-target scalars."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 38: the named register class enumerators read the active
/// backend. ALL_REGS and GENERAL_REGS are per-target enumeration
/// values spelled literally in host allocator code — ira-costs
/// filtered every pseudo's cost classes through the primary's
/// ALL_REGS row of the active contents table, an empty row, so every
/// pseudo degraded to memory.
fn class_enumerator_scalars_commit() -> CommitPlan {
    let scalars_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c38-scalars-members",
            concat!(
                "  void (*x_asm_output_align) (FILE *, int);\n",
                "};\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void (*x_asm_output_align) (FILE *, int);\n",
                "  int (*x_all_regs) (void);\n",
                "  int (*x_general_regs) (void);\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let capture_functions = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c38-capture-functions",
            concat!(
                "static void\n",
                "scalar_asm_output_align (FILE *file, int align_log)\n",
                "{\n",
                "  ASM_OUTPUT_ALIGN (file, align_log);\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static void\n",
                "scalar_asm_output_align (FILE *file, int align_log)\n",
                "{\n",
                "  ASM_OUTPUT_ALIGN (file, align_log);\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_all_regs (void)\n",
                "{\n",
                "  return (int) ALL_REGS;\n",
                "}\n",
                "\n",
                "static int\n",
                "scalar_general_regs (void)\n",
                "{\n",
                "  return (int) GENERAL_REGS;\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c38-capture-initializer",
            "  scalar_asm_output_align,\n};\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  scalar_asm_output_align,\n",
                "  scalar_all_regs,\n",
                "  scalar_general_regs,\n",
                "};\n",
            )
            .to_string(),
        ),
    };

    let flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c38-flips",
            concat!(
                "#undef ASM_OUTPUT_ALIGN\n",
                "#define ASM_OUTPUT_ALIGN(FILE, LOG) \\\n",
                "  (mt_active_target_scalars->x_asm_output_align \
                 ((FILE), (LOG)))\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#undef ASM_OUTPUT_ALIGN\n",
                "#define ASM_OUTPUT_ALIGN(FILE, LOG) \\\n",
                "  (mt_active_target_scalars->x_asm_output_align \
                 ((FILE), (LOG)))\n",
                "/* The named class enumerators are per-target \
                 values; the macros\n",
                "   shadow the primary's enumerators in host \
                 code.  */\n",
                "#define ALL_REGS \\\n",
                "  ((enum reg_class) \
                 mt_active_target_scalars->x_all_regs ())\n",
                "#define GENERAL_REGS \\\n",
                "  ((enum reg_class) \
                 mt_active_target_scalars->x_general_regs ())\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalars_members,
            capture_functions,
            capture_initializer,
            flips,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New members for ALL_REGS and GENERAL_REGS.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_all_regs"),
                "New function; likewise scalar_general_regs.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Shadow the two enumerators with the active target's \
                 values in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/38-class-enumerators".into(),
        title: "Read ALL_REGS and GENERAL_REGS from the active \
                backend"
            .into(),
        body: vec![
            "The named register class enumerators are per-target \
             enumeration values, spelled literally throughout the \
             host allocators. Under a secondary, ira-costs filtered \
             every pseudo's candidate classes through the primary's \
             ALL_REGS row of the active target's contents table — \
             an empty row past its class count — so every pseudo \
             lost all its register classes and degraded to memory: \
             correct but heavily spilled code. The two enumerators \
             join the captured scalars, shadowed by macros in \
             multi-target host code exactly as the register count \
             macros already are."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 39: the DWARF register map macros read the active backend.
/// DWARF_FRAME_REGNUM under the primary maps a secondary's register
/// numbers through the primary's debugger map — dwarf2cfi grew a
/// register-save vector to a garbage column and exhausted memory on
/// the first call-carrying function. The captures need cfun and the
/// rtx builders, so they live in the descriptor's context, reached
/// through a registry-installed pointer like the scalars.
fn dwarf_regmap_scalars_commit() -> CommitPlan {
    let edits = vec![
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once("p08c39-guard", r##"#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS)
"##),
            operation: Operation::Replace(r##"#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/register-tables.h".into(),
            anchor: Anchor::once("p08c39-ops-struct", r##"struct mt_register_tables
{
"##),
            operation: Operation::Replace(r##"/* The DWARF and debugger register map entry points, captured in the
   descriptor's context, where cfun and the rtx builders are
   visible.  */

struct mt_dwarf_ops
{
  int (*x_dwarf_frame_registers) (void);
  unsigned int (*x_dwarf_frame_regnum) (int);
  unsigned int (*x_debugger_regno) (int);
  int (*x_dwarf_frame_return_column) (void);
  int (*x_incoming_frame_sp_offset) (void);
  unsigned int (*x_eh_return_data_regno) (int);
  rtx (*x_incoming_return_addr_rtx) (void);
};

struct mt_register_tables
{
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once("p08c39-flips", r##"#define GENERAL_REGS \
  ((enum reg_class) mt_active_target_scalars->x_general_regs ())
"##),
            operation: Operation::Replace(r##"#define GENERAL_REGS \
  ((enum reg_class) mt_active_target_scalars->x_general_regs ())
extern const struct mt_dwarf_ops *mt_active_dwarf_ops;
#undef DWARF_FRAME_REGISTERS
#define DWARF_FRAME_REGISTERS \
  (mt_active_dwarf_ops->x_dwarf_frame_registers ())
#undef DWARF_FRAME_REGNUM
#define DWARF_FRAME_REGNUM(REG) \
  (mt_active_dwarf_ops->x_dwarf_frame_regnum ((int) (REG)))
#undef DEBUGGER_REGNO
#define DEBUGGER_REGNO(REG) \
  (mt_active_dwarf_ops->x_debugger_regno ((int) (REG)))
#undef DWARF_FRAME_RETURN_COLUMN
#define DWARF_FRAME_RETURN_COLUMN \
  (mt_active_dwarf_ops->x_dwarf_frame_return_column ())
#undef INCOMING_FRAME_SP_OFFSET
#define INCOMING_FRAME_SP_OFFSET \
  (mt_active_dwarf_ops->x_incoming_frame_sp_offset ())
#undef EH_RETURN_DATA_REGNO
#define EH_RETURN_DATA_REGNO(N) \
  (mt_active_dwarf_ops->x_eh_return_data_regno ((int) (N)))
#undef INCOMING_RETURN_ADDR_RTX
#define INCOMING_RETURN_ADDR_RTX \
  (mt_active_dwarf_ops->x_incoming_return_addr_rtx ())
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-backend.h".into(),
            anchor: Anchor::once("p08c39-member", r##"  void (*x_init_cumulative_libcall_args) (void *, int, rtx, int);
};
"##),
            operation: Operation::Replace(r##"  void (*x_init_cumulative_libcall_args) (void *, int, rtx, int);

  /* The DWARF and debugger register maps (register-tables.h).  */
  const struct mt_dwarf_ops *dwarf_ops;
};
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-backend-def.cc".into(),
            anchor: Anchor::once("p08c39-thunks", r##"/* C++ gives a const object internal linkage unless it is declared
   extern first; the registry must see this symbol.  */
"##),
            operation: Operation::Replace(r##"/* The DWARF and debugger register maps, captured here where cfun,
   INVALID_REGNUM and the rtx builders are visible.  */

static int
backend_dwarf_frame_registers (void)
{
  return DWARF_FRAME_REGISTERS;
}

static unsigned int
backend_dwarf_frame_regnum (int regno)
{
  return DWARF_FRAME_REGNUM (regno);
}

static unsigned int
backend_debugger_regno (int regno)
{
  return DEBUGGER_REGNO (regno);
}

static int
backend_dwarf_frame_return_column (void)
{
  return DWARF_FRAME_RETURN_COLUMN;
}

static int
backend_incoming_frame_sp_offset (void)
{
  return INCOMING_FRAME_SP_OFFSET;
}

static unsigned int
backend_eh_return_data_regno (int n)
{
  return EH_RETURN_DATA_REGNO (n);
}

static rtx
backend_incoming_return_addr_rtx (void)
{
#ifdef INCOMING_RETURN_ADDR_RTX
  return INCOMING_RETURN_ADDR_RTX;
#else
  return NULL_RTX;
#endif
}

static const struct mt_dwarf_ops backend_dwarf_ops =
{
  backend_dwarf_frame_registers,
  backend_dwarf_frame_regnum,
  backend_debugger_regno,
  backend_dwarf_frame_return_column,
  backend_incoming_frame_sp_offset,
  backend_eh_return_data_regno,
  backend_incoming_return_addr_rtx,
};

/* C++ gives a const object internal linkage unless it is declared
   extern first; the registry must see this symbol.  */
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-backend-def.cc".into(),
            anchor: Anchor::once("p08c39-tinit", r##"  backend_init_cumulative_libcall_args,
};
"##),
            operation: Operation::Replace(r##"  backend_init_cumulative_libcall_args,

  &backend_dwarf_ops,
};
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-registry.cc".into(),
            anchor: Anchor::once("p08c39-boot", r##"static const int mt_scalars_boot
  = (mt_active_target_scalars
     = target_register_tables.x_scalars, 0);
"##),
            operation: Operation::Replace(r##"static const int mt_scalars_boot
  = (mt_active_target_scalars
     = target_register_tables.x_scalars, 0);

const struct mt_dwarf_ops *mt_active_dwarf_ops;
static const int mt_dwarf_ops_boot
  = (mt_active_dwarf_ops = default_target_backend.dwarf_ops, 0);
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/target-registry.cc".into(),
            anchor: Anchor::once("p08c39-install", r##"  mt_active_target_scalars = backend->register_tables->x_scalars;
"##),
            operation: Operation::Replace(r##"  mt_active_target_scalars = backend->register_tables->x_scalars;
  mt_active_dwarf_ops = backend->dwarf_ops;
"##.to_string()),
        },
    ];

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_dwarf_ops"),
                "New type.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member dwarf_ops.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_dwarf_ops"),
                "New table; capture the DWARF register map macros and \
                 INCOMING_RETURN_ADDR_RTX.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_dwarf_ops"),
                "New pointer; boot it to the primary's capture and \
                 install the active backend's.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route the family through the active capture in \
                 multi-target host code; exempt the descriptor's own \
                 compile from every flip, since it captures the \
                 native macros.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/39-dwarf-regmap".into(),
        title: "Read the DWARF register maps from the active backend"
            .into(),
        body: vec![
            "DWARF_FRAME_REGNUM, DEBUGGER_REGNO and their companions \
             translate register numbers through per-target debugger \
             maps, and the primary's expansions in dwarf2cfi and \
             dwarf2out mapped a secondary's numbers to garbage \
             columns: the register-save vector of the first \
             call-carrying function grew to a garbage column and \
             exhausted memory. The family is captured in the \
             descriptor's own context — the maps read cfun and \
             INVALID_REGNUM, and INCOMING_RETURN_ADDR_RTX builds an \
             rtx — and reached through a registry-installed active \
             pointer, exactly as the option scalars are."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 40: ports that have not moved to the function-value hooks
/// return values through the FUNCTION_VALUE macro family, which the
/// host's default hooks expand in the primary's context. Capture the
/// family in the descriptor.
fn function_value_macros_commit() -> CommitPlan {
    let descriptor_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c40-descriptor-fields",
            r##"  const struct mt_dwarf_ops *dwarf_ops;
};
"##,
        ),
        operation: Operation::Replace(
            r##"  const struct mt_dwarf_ops *dwarf_ops;

  /* The FUNCTION_VALUE macro family of a port that has not moved
     to the equivalent hooks; null when the port defines the hooks
     instead.  */
  rtx (*x_function_value) (const_tree, const_tree);
  rtx (*x_libcall_value) (machine_mode, const_rtx);
  bool (*x_function_value_regno_p) (unsigned int);
};
"##.to_string(),
        ),
    };

    let descriptor_thunks = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c40-descriptor-thunks",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* The FUNCTION_VALUE macro family of a port that has not moved
   to the equivalent hooks; the host's default hooks expand the
   macros in the primary's context.  */
#ifdef FUNCTION_VALUE
static rtx
backend_function_value (const_tree valtype, const_tree func)
{
  return FUNCTION_VALUE (valtype, func);
}
#endif

#ifdef LIBCALL_VALUE
static rtx
backend_libcall_value (machine_mode mode,
		       const_rtx fun ATTRIBUTE_UNUSED)
{
  return LIBCALL_VALUE (mode);
}
#endif

#ifdef FUNCTION_VALUE_REGNO_P
static bool
backend_function_value_regno_p (unsigned int regno)
{
  return FUNCTION_VALUE_REGNO_P (regno);
}
#endif

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c40-descriptor-initializer",
            r##"  &backend_dwarf_ops,
};
"##,
        ),
        operation: Operation::Replace(
            r##"  &backend_dwarf_ops,

#ifdef FUNCTION_VALUE
  backend_function_value,
#else
  NULL,
#endif
#ifdef LIBCALL_VALUE
  backend_libcall_value,
#else
  NULL,
#endif
#ifdef FUNCTION_VALUE_REGNO_P
  backend_function_value_regno_p,
#else
  NULL,
#endif
};
"##.to_string(),
        ),
    };

    let targhooks_include = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c40-targhooks-include",
            "#include \"function-abi.h\"\n#include \"attribs.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"function-abi.h\"\n",
                "#include \"attribs.h\"\n",
                "#include \"target-backend.h\"\n",
            )
            .to_string(),
        ),
    };

    let function_value_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c40-function-value-route",
            r##"#ifdef FUNCTION_VALUE
  return FUNCTION_VALUE (ret_type, fn_decl_or_type);
#else
  gcc_unreachable ();
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_function_value != NULL)
    return this_target_backend->x_function_value (ret_type,
						  fn_decl_or_type);
  gcc_unreachable ();
#else
# ifdef FUNCTION_VALUE
  return FUNCTION_VALUE (ret_type, fn_decl_or_type);
# else
  gcc_unreachable ();
# endif
#endif
"##.to_string(),
        ),
    };

    let libcall_value_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c40-libcall-value-route",
            r##"#ifdef LIBCALL_VALUE
  return LIBCALL_VALUE (MACRO_MODE (mode));
#else
  gcc_unreachable ();
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_libcall_value != NULL)
    return this_target_backend->x_libcall_value (mode, fun);
  gcc_unreachable ();
#else
# ifdef LIBCALL_VALUE
  return LIBCALL_VALUE (MACRO_MODE (mode));
# else
  gcc_unreachable ();
# endif
#endif
"##.to_string(),
        ),
    };

    let value_regno_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c40-value-regno-route",
            r##"#ifdef FUNCTION_VALUE_REGNO_P
  return FUNCTION_VALUE_REGNO_P (regno);
#else
  gcc_unreachable ();
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_function_value_regno_p != NULL)
    return this_target_backend->x_function_value_regno_p (regno);
  gcc_unreachable ();
#else
# ifdef FUNCTION_VALUE_REGNO_P
  return FUNCTION_VALUE_REGNO_P (regno);
# else
  gcc_unreachable ();
# endif
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_fields,
            descriptor_thunks,
            descriptor_initializer,
            targhooks_include,
            function_value_route,
            libcall_value_route,
            value_regno_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members x_function_value, x_libcall_value and \
                 x_function_value_regno_p.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_function_value"),
                "New function; capture FUNCTION_VALUE when the port \
                 defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_libcall_value"),
                "New function; capture LIBCALL_VALUE when the port \
                 defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_function_value_regno_p"),
                "New function; capture FUNCTION_VALUE_REGNO_P when \
                 the port defines it.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_function_value"),
                "Read the capture of the active backend in a \
                 multi-target build.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_libcall_value"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_function_value_regno_p"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/40-function-value-macros".into(),
        title: "Capture the FUNCTION_VALUE macro family in the \
                backend descriptor"
            .into(),
        body: vec![
            "A port that has not moved to the function-value hooks \
             returns values through FUNCTION_VALUE, LIBCALL_VALUE \
             and FUNCTION_VALUE_REGNO_P, which the default hooks in \
             targhooks.cc expand in the primary's context: with a \
             hook-based primary the macros are not defined at all \
             there, and m68k reached the gcc_unreachable behind its \
             own macro. Each descriptor captures the three macros in \
             the target's header context when its port defines them, \
             and the default hooks of a multi-target build read the \
             active backend's capture."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 41: instantiate_virtual_regs and the host's default
/// STACK_DYNAMIC_OFFSET expand the frame offset macro family in the
/// primary's context; x86's ACCUMULATE_OUTGOING_ARGS reads its own
/// function data through cfun->machine and crashed under a secondary.
/// Capture the family in the descriptor, reached via a
/// registry-installed active pointer, as the DWARF maps are.
fn frame_offset_ops_commit() -> CommitPlan {
    let ops_struct = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c41-ops-struct",
            r##"  rtx (*x_incoming_return_addr_rtx) (void);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  rtx (*x_incoming_return_addr_rtx) (void);
};

/* The frame offset entry points, captured in the descriptor's
   context: a port's ACCUMULATE_OUTGOING_ARGS may read the function
   being compiled through cfun, and STACK_DYNAMIC_OFFSET builds on
   it.  */

struct mt_frame_offset_ops
{
  int (*x_accumulate_outgoing_args) (void);
  HOST_WIDE_INT (*x_first_parm_offset) (const_tree);
  HOST_WIDE_INT (*x_stack_pointer_offset) (void);

  /* Null unless the port defines the STACK_DYNAMIC_OFFSET macro;
     the host computes its own default from the members above
     otherwise.  */
  void (*x_stack_dynamic_offset) (const_tree, poly_int64 *);
};
"##.to_string(),
        ),
    };

    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c41-descriptor-field",
            r##"  bool (*x_function_value_regno_p) (unsigned int);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  bool (*x_function_value_regno_p) (unsigned int);

  /* The frame offset entry points (register-tables.h).  */
  const struct mt_frame_offset_ops *frame_offset_ops;
};
"##.to_string(),
        ),
    };

    let descriptor_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c41-descriptor-include",
            "#include \"regs.h\"\n#include \"addresses.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"regs.h\"\n",
                "#include \"addresses.h\"\n",
                "/* For optimize_function_for_speed_p and crtl, \
                 which a port's\n",
                "   ACCUMULATE_OUTGOING_ARGS may read.  */\n",
                "#include \"predict.h\"\n",
                "#include \"emit-rtl.h\"\n",
            )
            .to_string(),
        ),
    };

    let descriptor_thunks = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c41-descriptor-thunks",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* The frame offset entry points.  ACCUMULATE_OUTGOING_ARGS and
   STACK_DYNAMIC_OFFSET may read the function being compiled, so the
   family lives here rather than with the register-table scalars.  */

static int
backend_accumulate_outgoing_args (void)
{
  return ACCUMULATE_OUTGOING_ARGS;
}

static HOST_WIDE_INT
backend_first_parm_offset (const_tree fndecl ATTRIBUTE_UNUSED)
{
  return FIRST_PARM_OFFSET (fndecl);
}

static HOST_WIDE_INT
backend_stack_pointer_offset (void)
{
  return STACK_POINTER_OFFSET;
}

#ifdef STACK_DYNAMIC_OFFSET
static void
backend_stack_dynamic_offset (const_tree fndecl ATTRIBUTE_UNUSED,
			      poly_int64 *offset)
{
  *offset = STACK_DYNAMIC_OFFSET (fndecl);
}
#endif

static const struct mt_frame_offset_ops backend_frame_offset_ops =
{
  backend_accumulate_outgoing_args,
  backend_first_parm_offset,
  backend_stack_pointer_offset,
#ifdef STACK_DYNAMIC_OFFSET
  backend_stack_dynamic_offset,
#else
  NULL,
#endif
};

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c41-descriptor-initializer",
            r##"#ifdef FUNCTION_VALUE_REGNO_P
  backend_function_value_regno_p,
#else
  NULL,
#endif
};
"##,
        ),
        operation: Operation::Replace(
            r##"#ifdef FUNCTION_VALUE_REGNO_P
  backend_function_value_regno_p,
#else
  NULL,
#endif

  &backend_frame_offset_ops,
};
"##.to_string(),
        ),
    };

    let registry_boot = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c41-registry-boot",
            r##"const struct mt_dwarf_ops *mt_active_dwarf_ops;
static const int mt_dwarf_ops_boot
  = (mt_active_dwarf_ops = default_target_backend.dwarf_ops, 0);
"##,
        ),
        operation: Operation::Replace(
            r##"const struct mt_dwarf_ops *mt_active_dwarf_ops;
static const int mt_dwarf_ops_boot
  = (mt_active_dwarf_ops = default_target_backend.dwarf_ops, 0);

const struct mt_frame_offset_ops *mt_active_frame_offset_ops;
static const int mt_frame_offset_ops_boot
  = (mt_active_frame_offset_ops
     = default_target_backend.frame_offset_ops, 0);
"##.to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c41-registry-install",
            "  mt_active_dwarf_ops = backend->dwarf_ops;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_active_dwarf_ops = backend->dwarf_ops;\n",
                "  mt_active_frame_offset_ops = \
                 backend->frame_offset_ops;\n",
            )
            .to_string(),
        ),
    };

    let defaults_flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c41-defaults-flips",
            r##"#undef REGNO_OK_FOR_INDEX_P
#define REGNO_OK_FOR_INDEX_P(REGNO) \
  (this_target_backend->x_regno_ok_for_index_p (REGNO))
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#undef REGNO_OK_FOR_INDEX_P
#define REGNO_OK_FOR_INDEX_P(REGNO) \
  (this_target_backend->x_regno_ok_for_index_p (REGNO))
extern const struct mt_frame_offset_ops *mt_active_frame_offset_ops;
#undef ACCUMULATE_OUTGOING_ARGS
#define ACCUMULATE_OUTGOING_ARGS \
  (mt_active_frame_offset_ops->x_accumulate_outgoing_args ())
#undef FIRST_PARM_OFFSET
#define FIRST_PARM_OFFSET(FNDECL) \
  (mt_active_frame_offset_ops->x_first_parm_offset (FNDECL))
#undef STACK_POINTER_OFFSET
#define STACK_POINTER_OFFSET \
  (mt_active_frame_offset_ops->x_stack_pointer_offset ())
#endif
"##.to_string(),
        ),
    };

    let dynamic_offset_route = Edit::Anchored {
        file: "gcc/function.cc".into(),
        anchor: Anchor::once(
            "p08c41-dynamic-offset-route",
            r##"poly_int64
get_stack_dynamic_offset ()
{
  return STACK_DYNAMIC_OFFSET (current_function_decl);
}
"##,
        ),
        operation: Operation::Replace(
            r##"poly_int64
get_stack_dynamic_offset ()
{
#if ENABLE_MULTI_TARGET
  /* A port that defines the macro is captured whole; for the rest
     the default below reads the routed pieces.  */
  if (mt_active_frame_offset_ops->x_stack_dynamic_offset != NULL)
    {
      poly_int64 offset;
      mt_active_frame_offset_ops->x_stack_dynamic_offset
	(current_function_decl, &offset);
      return offset;
    }
#endif
  return STACK_DYNAMIC_OFFSET (current_function_decl);
}
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            ops_struct,
            descriptor_field,
            descriptor_include,
            descriptor_thunks,
            descriptor_initializer,
            registry_boot,
            registry_install,
            defaults_flips,
            dynamic_offset_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_frame_offset_ops"),
                "New type.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member frame_offset_ops.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_frame_offset_ops"),
                "New table; capture ACCUMULATE_OUTGOING_ARGS, \
                 FIRST_PARM_OFFSET, STACK_POINTER_OFFSET and \
                 STACK_DYNAMIC_OFFSET.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_frame_offset_ops"),
                "New pointer; boot it to the primary's capture and \
                 install the active backend's.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route the family through the active capture in \
                 multi-target host code.",
            ),
            LogEntry::new(
                "gcc/function.cc",
                Some("get_stack_dynamic_offset"),
                "Read a whole-macro capture of the active backend \
                 before the host default.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/41-frame-offset-ops".into(),
        title: "Capture the frame offset macros in the backend \
                descriptor"
            .into(),
        body: vec![
            "instantiate_virtual_regs and the host's default \
             STACK_DYNAMIC_OFFSET expand ACCUMULATE_OUTGOING_ARGS, \
             FIRST_PARM_OFFSET and STACK_POINTER_OFFSET in the \
             primary's context: x86's ACCUMULATE_OUTGOING_ARGS reads \
             its own per-function data through cfun->machine, which \
             holds a secondary's structure once one is active, and \
             the first virtual-register instantiation crashed. Each \
             descriptor captures the family in the target's header \
             context and host code reaches it through a \
             registry-installed active pointer, exactly as the DWARF \
             register maps are. A port defining STACK_DYNAMIC_OFFSET \
             itself is captured whole; for the rest \
             get_stack_dynamic_offset computes the host default over \
             the routed pieces."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 42: the mode-switching pass is compiled against the
/// primary's OPTIMIZE_MODE_SWITCHING and entity table, so it ran the
/// primary's entities into the active target's hooks — a crash for a
/// target without mode switching, the wrong entity numbering for one
/// with its own (aarch64's SME state machine). Capture the whole
/// entity surface in the descriptor.
fn mode_switching_capture_commit() -> CommitPlan {
    let ops_struct = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c42-ops-struct",
            r##"  void (*x_stack_dynamic_offset) (const_tree, poly_int64 *);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  void (*x_stack_dynamic_offset) (const_tree, poly_int64 *);
};

/* The mode-switching entity table, captured in the descriptor's
   context.  */

struct mt_mode_switching_ops
{
  int (*x_n_entities) (void);
  int (*x_num_modes) (int);
  int (*x_optimize_p) (int);
};
"##.to_string(),
        ),
    };

    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c42-descriptor-field",
            r##"  /* The frame offset entry points (register-tables.h).  */
  const struct mt_frame_offset_ops *frame_offset_ops;
};
"##,
        ),
        operation: Operation::Replace(
            r##"  /* The frame offset entry points (register-tables.h).  */
  const struct mt_frame_offset_ops *frame_offset_ops;

  /* The mode-switching entity table (register-tables.h); null when
     the port defines no mode switching.  */
  const struct mt_mode_switching_ops *mode_switching_ops;
};
"##.to_string(),
        ),
    };

    let descriptor_thunks = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c42-descriptor-thunks",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* The mode-switching entity table, captured when the port defines
   one; the pass walks the active target's entities.  */
#ifdef OPTIMIZE_MODE_SWITCHING
static const int backend_mode_switching_modes[] =
  NUM_MODES_FOR_MODE_SWITCHING;

static int
backend_mode_switching_n_entities (void)
{
  return ARRAY_SIZE (backend_mode_switching_modes);
}

static int
backend_mode_switching_num_modes (int entity)
{
  return backend_mode_switching_modes[entity];
}

static int
backend_optimize_mode_switching (int entity)
{
  return OPTIMIZE_MODE_SWITCHING (entity) != 0;
}

static const struct mt_mode_switching_ops backend_mode_switching_ops
  = {
      backend_mode_switching_n_entities,
      backend_mode_switching_num_modes,
      backend_optimize_mode_switching,
    };
#endif

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c42-descriptor-initializer",
            r##"
  &backend_frame_offset_ops,
};
"##,
        ),
        operation: Operation::Replace(
            r##"
  &backend_frame_offset_ops,

#ifdef OPTIMIZE_MODE_SWITCHING
  &backend_mode_switching_ops,
#else
  NULL,
#endif
};
"##.to_string(),
        ),
    };

    let registry_boot = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c42-registry-boot",
            r##"const struct mt_frame_offset_ops *mt_active_frame_offset_ops;
static const int mt_frame_offset_ops_boot
  = (mt_active_frame_offset_ops
     = default_target_backend.frame_offset_ops, 0);
"##,
        ),
        operation: Operation::Replace(
            r##"const struct mt_frame_offset_ops *mt_active_frame_offset_ops;
static const int mt_frame_offset_ops_boot
  = (mt_active_frame_offset_ops
     = default_target_backend.frame_offset_ops, 0);

const struct mt_mode_switching_ops *mt_active_mode_switching_ops;
static const int mt_mode_switching_ops_boot
  = (mt_active_mode_switching_ops
     = default_target_backend.mode_switching_ops, 0);
"##.to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c42-registry-install",
            "  mt_active_frame_offset_ops = \
             backend->frame_offset_ops;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_active_frame_offset_ops = \
                 backend->frame_offset_ops;\n",
                "  mt_active_mode_switching_ops = \
                 backend->mode_switching_ops;\n",
            )
            .to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c42-defaults-flip",
            r##"#undef STACK_POINTER_OFFSET
#define STACK_POINTER_OFFSET \
  (mt_active_frame_offset_ops->x_stack_pointer_offset ())
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#undef STACK_POINTER_OFFSET
#define STACK_POINTER_OFFSET \
  (mt_active_frame_offset_ops->x_stack_pointer_offset ())
extern const struct mt_mode_switching_ops *mt_active_mode_switching_ops;
/* Only a primary with mode switching compiles the pass body; the
   pass sizes its tables from the active capture.  */
#ifdef OPTIMIZE_MODE_SWITCHING
#undef OPTIMIZE_MODE_SWITCHING
#define OPTIMIZE_MODE_SWITCHING(ENTITY) \
  (mt_active_mode_switching_ops != NULL \
   && mt_active_mode_switching_ops->x_optimize_p ((int) (ENTITY)) != 0)
#endif
#endif
"##.to_string(),
        ),
    };

    let pass_tables = Edit::Anchored {
        file: "gcc/mode-switching.cc".into(),
        anchor: Anchor::once(
            "p08c42-pass-tables",
            r##"  static const int num_modes[] = NUM_MODES_FOR_MODE_SWITCHING;
#define N_ENTITIES ARRAY_SIZE (num_modes)
  int entity_map[N_ENTITIES] = {};
  struct bb_info *bb_info[N_ENTITIES] = {};
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  /* The active backend's entity table; a target without mode
     switching contributes no entities.  */
  const int n_entities_bound
    = (mt_active_mode_switching_ops != NULL
       ? mt_active_mode_switching_ops->x_n_entities () : 0);
  int *num_modes = XALLOCAVEC (int, n_entities_bound);
  int *entity_map = XALLOCAVEC (int, n_entities_bound);
  struct bb_info **bb_info
    = XALLOCAVEC (struct bb_info *, n_entities_bound);
  for (e = 0; e < n_entities_bound; e++)
    {
      num_modes[e] = mt_active_mode_switching_ops->x_num_modes (e);
      entity_map[e] = 0;
      bb_info[e] = NULL;
    }
#define N_ENTITIES n_entities_bound
#else
  static const int num_modes[] = NUM_MODES_FOR_MODE_SWITCHING;
#define N_ENTITIES ARRAY_SIZE (num_modes)
  int entity_map[N_ENTITIES] = {};
  struct bb_info *bb_info[N_ENTITIES] = {};
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            ops_struct,
            descriptor_field,
            descriptor_thunks,
            descriptor_initializer,
            registry_boot,
            registry_install,
            defaults_flip,
            pass_tables,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_mode_switching_ops"),
                "New type.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member mode_switching_ops.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_mode_switching_ops"),
                "New table; capture OPTIMIZE_MODE_SWITCHING and \
                 NUM_MODES_FOR_MODE_SWITCHING when the port defines \
                 them.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_mode_switching_ops"),
                "New pointer; boot it to the primary's capture and \
                 install the active backend's.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route OPTIMIZE_MODE_SWITCHING through the active \
                 capture in multi-target host code.",
            ),
            LogEntry::new(
                "gcc/mode-switching.cc",
                Some("optimize_mode_switching"),
                "Size the entity tables from the active capture in \
                 a multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/42-mode-switching".into(),
        title: "Route the mode-switching entities through the active \
                backend"
            .into(),
        body: vec![
            "The mode-switching pass is compiled against the \
             primary's OPTIMIZE_MODE_SWITCHING and \
             NUM_MODES_FOR_MODE_SWITCHING, so with a secondary \
             active it walked the primary's entities into the \
             secondary's hooks: a crash for a target without mode \
             switching, and the wrong entity numbering for one with \
             entities of its own, as aarch64's SME state machine \
             has. Each descriptor captures the whole entity surface \
             — count, per-entity mode count and the predicate — when \
             its port defines one, and the pass sizes its tables \
             from the active capture. A target without the capture \
             contributes no entities and the pass takes its existing \
             no-entities exit."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 43: reload — which only an old-reload port such as m68k
/// still runs — keeps its own static image of ELIMINABLE_REGS and
/// calls INITIAL_ELIMINATION_OFFSET directly, both in the primary's
/// context. Route them exactly as lra-eliminations.cc already is.
fn reload_eliminations_commit() -> CommitPlan {
    let includes = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-includes",
            "#include \"function-abi.h\"\n",
        ),
        operation: Operation::Replace(
            r##"#include "function-abi.h"
#include "target-backend.h"
#include "register-tables.h"

#if ENABLE_MULTI_TARGET
/* The offsets must come from the target actually active.  */
#undef INITIAL_ELIMINATION_OFFSET
#define INITIAL_ELIMINATION_OFFSET(FROM, TO, OFFSET) \
  this_target_backend->x_initial_elimination_offset ((FROM), (TO), \
						     &(OFFSET))
#endif
"##.to_string(),
        ),
    };

    let pairs_table = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-pairs-table",
            r##"/* This is an intermediate structure to initialize the table.  It has
   exactly the members provided by ELIMINABLE_REGS.  */
static const struct elim_table_1
{
  const int from;
  const int to;
} reg_eliminate_1[] =

  /* Reload and LRA don't agree on how a multi-register frame pointer
     is represented for elimination.  See avr.h for a use case.  */
#ifdef RELOAD_ELIMINABLE_REGS
  RELOAD_ELIMINABLE_REGS;
#else
  ELIMINABLE_REGS;
#endif

#define NUM_ELIMINABLE_REGS ARRAY_SIZE (reg_eliminate_1)
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
/* The active target's elimination pairs; a static image of
   ELIMINABLE_REGS would initialize before activation and bake the
   primary's register numbers in.  A port with a reload-specific
   RELOAD_ELIMINABLE_REGS would need its own capture; no enabled
   port defines one.  */
#define reg_eliminate_1 \
  (this_target_backend->register_tables->x_eliminable_regs)
#define NUM_ELIMINABLE_REGS \
  ((size_t) this_target_backend->register_tables->x_eliminable_regs_count)
#else
/* This is an intermediate structure to initialize the table.  It has
   exactly the members provided by ELIMINABLE_REGS.  */
static const struct elim_table_1
{
  const int from;
  const int to;
} reg_eliminate_1[] =

  /* Reload and LRA don't agree on how a multi-register frame pointer
     is represented for elimination.  See avr.h for a use case.  */
#ifdef RELOAD_ELIMINABLE_REGS
  RELOAD_ELIMINABLE_REGS;
#else
  ELIMINABLE_REGS;
#endif

#define NUM_ELIMINABLE_REGS ARRAY_SIZE (reg_eliminate_1)
#endif
"##.to_string(),
        ),
    };

    let offsets_declaration = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-offsets-declaration",
            r##"static poly_int64 (*offsets_at)[NUM_ELIMINABLE_REGS];
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
/* The elimination count is a runtime value, so the label table is
   stored flat and OFFSETS_AT recovers the two-dimensional
   indexing.  */
static poly_int64 *offsets_at;
#define OFFSETS_AT(LABEL, INDEX) \
  offsets_at[(LABEL) * NUM_ELIMINABLE_REGS + (INDEX)]
#else
static poly_int64 (*offsets_at)[NUM_ELIMINABLE_REGS];
#define OFFSETS_AT(LABEL, INDEX) offsets_at[(LABEL)][(INDEX)]
#endif
"##.to_string(),
        ),
    };

    let label_store = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-label-store",
            r##"	    offsets_at[CODE_LABEL_NUMBER (x) - first_label_num][i]
"##,
        ),
        operation: Operation::Replace(
            r##"	    OFFSETS_AT (CODE_LABEL_NUMBER (x) - first_label_num, i)
"##.to_string(),
        ),
    };

    let label_compare = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-label-compare",
            r##"	  if (maybe_ne (offsets_at[CODE_LABEL_NUMBER (x) - first_label_num][i],
"##,
        ),
        operation: Operation::Replace(
            r##"	  if (maybe_ne (OFFSETS_AT (CODE_LABEL_NUMBER (x) - first_label_num,
				    i),
"##.to_string(),
        ),
    };

    let label_read = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-label-read",
            r##"		 = offsets_at[label_nr - first_label_num][i];
"##,
        ),
        operation: Operation::Replace(
            r##"		 = OFFSETS_AT (label_nr - first_label_num, i);
"##.to_string(),
        ),
    };

    let pair_cursor = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-pair-cursor",
            r##"  struct elim_table *ep;
  const struct elim_table_1 *ep1;
"##,
        ),
        operation: Operation::Replace(
            r##"  struct elim_table *ep;
#if ENABLE_MULTI_TARGET
  const struct mt_eliminable_pair *ep1;
#else
  const struct elim_table_1 *ep1;
#endif
"##.to_string(),
        ),
    };

    let offsets_allocation = Edit::Anchored {
        file: "gcc/reload1.cc".into(),
        anchor: Anchor::once(
            "p08c43-offsets-allocation",
            r##"  offsets_at = (poly_int64 (*)[NUM_ELIMINABLE_REGS])
    xmalloc (num_labels * NUM_ELIMINABLE_REGS * sizeof (poly_int64));
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  offsets_at = (poly_int64 *)
    xmalloc (num_labels * NUM_ELIMINABLE_REGS * sizeof (poly_int64));
#else
  offsets_at = (poly_int64 (*)[NUM_ELIMINABLE_REGS])
    xmalloc (num_labels * NUM_ELIMINABLE_REGS * sizeof (poly_int64));
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            includes,
            pairs_table,
            offsets_declaration,
            label_store,
            label_compare,
            label_read,
            pair_cursor,
            offsets_allocation,
        ],
        log: vec![
            LogEntry::new(
                "gcc/reload1.cc",
                None,
                "Include target-backend.h and register-tables.h; \
                 read the elimination pairs and offsets of the \
                 active backend in a multi-target build.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                Some("OFFSETS_AT"),
                "New macro; the label offset table is stored flat in \
                 a multi-target build.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                Some("set_label_offsets"),
                "Use it.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                Some("set_offsets_for_label"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                Some("init_elim_table"),
                "Walk the active backend's pairs in a multi-target \
                 build.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                Some("init_eliminable_invariants"),
                "Allocate the label offset table flat in a \
                 multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/43-reload-eliminations".into(),
        title: "Read the elimination pairs from the active backend \
                in reload"
            .into(),
        body: vec![
            "reload, which only a port not yet moved to LRA still \
             runs, keeps its own static image of ELIMINABLE_REGS and \
             expands INITIAL_ELIMINATION_OFFSET directly, both in \
             the primary's context: eliminating m68k's registers \
             called the primary's offset function. The pairs and \
             offsets are read from the active backend exactly as \
             lra-eliminations.cc reads them, and the per-label \
             offset table, whose row width was the compile-time \
             pair count, is stored flat with the indexing recovered \
             by a macro."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 44: df's exit-block scan asks EPILOGUE_USES, expanded in
/// the primary's context; every enabled port defines it as a call
/// into its own code. One callable in the descriptor. EH_USES stays
/// native: no enabled port defines it and its consumers test the
/// macro's existence, which a flip would fabricate.
fn epilogue_uses_capture_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c44-descriptor-field",
            r##"  const struct mt_mode_switching_ops *mode_switching_ops;
};
"##,
        ),
        operation: Operation::Replace(
            r##"  const struct mt_mode_switching_ops *mode_switching_ops;

  /* EPILOGUE_USES.  */
  bool (*x_epilogue_uses) (int);
};
"##.to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c44-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* EPILOGUE_USES, the registers a port's epilogue reads beyond the
   data flow's own knowledge.  */

static bool
backend_epilogue_uses (int regno ATTRIBUTE_UNUSED)
{
  return EPILOGUE_USES (regno);
}

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c44-descriptor-initializer",
            r##"#ifdef OPTIMIZE_MODE_SWITCHING
  &backend_mode_switching_ops,
#else
  NULL,
#endif
};
"##,
        ),
        operation: Operation::Replace(
            r##"#ifdef OPTIMIZE_MODE_SWITCHING
  &backend_mode_switching_ops,
#else
  NULL,
#endif

  backend_epilogue_uses,
};
"##.to_string(),
        ),
    };

    let registry_boot = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c44-registry-boot",
            r##"const struct mt_mode_switching_ops *mt_active_mode_switching_ops;
static const int mt_mode_switching_ops_boot
  = (mt_active_mode_switching_ops
     = default_target_backend.mode_switching_ops, 0);
"##,
        ),
        operation: Operation::Replace(
            r##"const struct mt_mode_switching_ops *mt_active_mode_switching_ops;
static const int mt_mode_switching_ops_boot
  = (mt_active_mode_switching_ops
     = default_target_backend.mode_switching_ops, 0);

bool (*mt_active_epilogue_uses) (int);
static const int mt_epilogue_uses_boot
  = (mt_active_epilogue_uses
     = default_target_backend.x_epilogue_uses, 0);
"##.to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c44-registry-install",
            "  mt_active_mode_switching_ops = \
             backend->mode_switching_ops;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_active_mode_switching_ops = \
                 backend->mode_switching_ops;\n",
                "  mt_active_epilogue_uses = \
                 backend->x_epilogue_uses;\n",
            )
            .to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c44-defaults-flip",
            r##"#ifdef OPTIMIZE_MODE_SWITCHING
#undef OPTIMIZE_MODE_SWITCHING
#define OPTIMIZE_MODE_SWITCHING(ENTITY) \
  (mt_active_mode_switching_ops != NULL \
   && mt_active_mode_switching_ops->x_optimize_p ((int) (ENTITY)) != 0)
#endif
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#ifdef OPTIMIZE_MODE_SWITCHING
#undef OPTIMIZE_MODE_SWITCHING
#define OPTIMIZE_MODE_SWITCHING(ENTITY) \
  (mt_active_mode_switching_ops != NULL \
   && mt_active_mode_switching_ops->x_optimize_p ((int) (ENTITY)) != 0)
#endif
extern bool (*mt_active_epilogue_uses) (int);
#undef EPILOGUE_USES
#define EPILOGUE_USES(REGNO) \
  (mt_active_epilogue_uses ((int) (REGNO)))
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_thunk,
            descriptor_initializer,
            registry_boot,
            registry_install,
            defaults_flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_epilogue_uses.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_epilogue_uses"),
                "New function; capture EPILOGUE_USES.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_epilogue_uses"),
                "New pointer; boot it to the primary's capture and \
                 install the active backend's.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route EPILOGUE_USES through the active capture in \
                 multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/44-epilogue-uses".into(),
        title: "Route EPILOGUE_USES through the active backend"
            .into(),
        body: vec![
            "The data flow's exit-block scan asks EPILOGUE_USES \
             which registers a port's epilogue reads beyond what the \
             instructions show, and the macro expands in the \
             primary's context: every enabled port defines it as a \
             call into its own code, so x86's ran under a secondary \
             and read x86 per-function state. One captured callable, \
             routed through a registry-installed pointer. EH_USES \
             stays native: no enabled port defines it, and its \
             consumers test the macro's existence, which a routed \
             definition would fabricate."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 45: the register-stack conversion pass exists whenever the
/// primary has x87-style stack registers, and its compile-time gate
/// ran it for every active target. A descriptor flag gates it on the
/// active target instead.
fn stack_regs_gate_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c45-descriptor-field",
            r##"  /* EPILOGUE_USES.  */
  bool (*x_epilogue_uses) (int);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  /* EPILOGUE_USES.  */
  bool (*x_epilogue_uses) (int);

  /* Whether the port has x87-style stack registers (STACK_REGS).  */
  bool has_stack_regs;
};
"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c45-descriptor-initializer",
            r##"
  backend_epilogue_uses,
};
"##,
        ),
        operation: Operation::Replace(
            r##"
  backend_epilogue_uses,

#ifdef STACK_REGS
  true,
#else
  false,
#endif
};
"##.to_string(),
        ),
    };

    let pass_include = Edit::Anchored {
        file: "gcc/reg-stack.cc".into(),
        anchor: Anchor::once(
            "p08c45-pass-include",
            "#include \"rtl-iter.h\"\n#include \"function-abi.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"rtl-iter.h\"\n",
                "#include \"function-abi.h\"\n",
                "#include \"target-backend.h\"\n",
            )
            .to_string(),
        ),
    };

    let pass_gate = Edit::Anchored {
        file: "gcc/reg-stack.cc".into(),
        anchor: Anchor::once(
            "p08c45-pass-gate",
            r##"  bool gate (function *) final override
    {
#ifdef STACK_REGS
      return true;
#else
      return false;
#endif
    }
"##,
        ),
        operation: Operation::Replace(
            r##"  bool gate (function *) final override
    {
#ifdef STACK_REGS
#if ENABLE_MULTI_TARGET
      /* The primary compiles the pass in; run it only for a target
	 with stack registers.  */
      return this_target_backend->has_stack_regs;
#else
      return true;
#endif
#else
      return false;
#endif
    }
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_initializer,
            pass_include,
            pass_gate,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member has_stack_regs.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Initialize it from STACK_REGS.",
            ),
            LogEntry::new(
                "gcc/reg-stack.cc",
                Some("pass_stack_regs"),
                "Gate on the active backend in a multi-target \
                 build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/45-stack-regs-gate".into(),
        title: "Gate the register-stack pass on the active backend"
            .into(),
        body: vec![
            "The register-stack conversion pass is compiled in \
             whenever the primary has x87-style stack registers, and \
             its gate answered true for every active target: the \
             pass ran the primary's stack-register numbering over a \
             secondary's registers. A flag in the descriptor records \
             whether the port defines STACK_REGS and the gate reads \
             the active backend's. The host's other STACK_REGS \
             blocks — liveness, scheduling and reload special cases \
             keyed to the primary's stack-register range — remain \
             compiled against the primary and are exercised only in \
             code the pass itself would have produced; they are a \
             known remaining seam for a secondary whose registers \
             fall in that range."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 46: assemble_start_function and assemble_end_function
/// expand the function label and size macros in the primary's
/// context; x86's label output runs its own code. Capture both whole
/// in the descriptor, each in its target's header context.
fn function_label_capture_commit() -> CommitPlan {
    let descriptor_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c46-descriptor-fields",
            r##"  /* Whether the port has x87-style stack registers (STACK_REGS).  */
  bool has_stack_regs;
};
"##,
        ),
        operation: Operation::Replace(
            r##"  /* Whether the port has x87-style stack registers (STACK_REGS).  */
  bool has_stack_regs;

  /* The function label and size output of assemble_start_function
     and assemble_end_function; the label capture folds the
     ASM_DECLARE_FUNCTION_NAME default, the size capture is null
     when the port declares no size.  */
  void (*x_asm_declare_function_name) (FILE *, const char *, tree);
  void (*x_asm_declare_function_size) (FILE *, const char *, tree);
};
"##.to_string(),
        ),
    };

    let descriptor_thunks = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c46-descriptor-thunks",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* The function label and size output, captured with the varasm
   default folded in.  */

static void
backend_asm_declare_function_name (FILE *file,
				   const char *name ATTRIBUTE_UNUSED,
				   tree decl ATTRIBUTE_UNUSED)
{
#ifdef ASM_DECLARE_FUNCTION_NAME
  ASM_DECLARE_FUNCTION_NAME (file, name, decl);
#else
  ASM_OUTPUT_FUNCTION_LABEL (file, name, decl);
#endif
}

#ifdef ASM_DECLARE_FUNCTION_SIZE
static void
backend_asm_declare_function_size (FILE *file,
				   const char *name ATTRIBUTE_UNUSED,
				   tree decl ATTRIBUTE_UNUSED)
{
  ASM_DECLARE_FUNCTION_SIZE (file, name, decl);
}
#endif

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c46-descriptor-initializer",
            r##"#ifdef STACK_REGS
  true,
#else
  false,
#endif
};
"##,
        ),
        operation: Operation::Replace(
            r##"#ifdef STACK_REGS
  true,
#else
  false,
#endif

  backend_asm_declare_function_name,
#ifdef ASM_DECLARE_FUNCTION_SIZE
  backend_asm_declare_function_size,
#else
  NULL,
#endif
};
"##.to_string(),
        ),
    };

    let descriptor_include = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c46-descriptor-include",
            "#include \"predict.h\"\n#include \"emit-rtl.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"predict.h\"\n",
                "#include \"emit-rtl.h\"\n",
                "/* For assemble_name, which the label macros \
                 call.  */\n",
                "#include \"output.h\"\n",
            )
            .to_string(),
        ),
    };

    let varasm_include = Edit::Anchored {
        file: "gcc/varasm.cc".into(),
        anchor: Anchor::once(
            "p08c46-varasm-include",
            "#include \"recog.h\"\n#include \"gimple-expr.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"recog.h\"\n",
                "#include \"gimple-expr.h\"\n",
                "#include \"target-backend.h\"\n",
            )
            .to_string(),
        ),
    };

    let name_route = Edit::Anchored {
        file: "gcc/varasm.cc".into(),
        anchor: Anchor::once(
            "p08c46-name-route",
            r##"#ifdef ASM_DECLARE_FUNCTION_NAME
  ASM_DECLARE_FUNCTION_NAME (asm_out_file, fnname, current_function_decl);
#else
  /* Standard thing is just output label for the function.  */
  ASM_OUTPUT_FUNCTION_LABEL (asm_out_file, fnname, current_function_decl);
#endif /* ASM_DECLARE_FUNCTION_NAME */
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  this_target_backend->x_asm_declare_function_name
    (asm_out_file, fnname, current_function_decl);
#else
# ifdef ASM_DECLARE_FUNCTION_NAME
  ASM_DECLARE_FUNCTION_NAME (asm_out_file, fnname, current_function_decl);
# else
  /* Standard thing is just output label for the function.  */
  ASM_OUTPUT_FUNCTION_LABEL (asm_out_file, fnname, current_function_decl);
# endif /* ASM_DECLARE_FUNCTION_NAME */
#endif
"##.to_string(),
        ),
    };

    let size_route = Edit::Anchored {
        file: "gcc/varasm.cc".into(),
        anchor: Anchor::once(
            "p08c46-size-route",
            r##"#ifdef ASM_DECLARE_FUNCTION_SIZE
  /* We could have switched section in the middle of the function.  */
  if (crtl->has_bb_partition)
    switch_to_section (function_section (decl));
  ASM_DECLARE_FUNCTION_SIZE (asm_out_file, fnname, decl);
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_asm_declare_function_size != NULL)
    {
      /* We could have switched section in the middle of the
	 function.  */
      if (crtl->has_bb_partition)
	switch_to_section (function_section (decl));
      this_target_backend->x_asm_declare_function_size
	(asm_out_file, fnname, decl);
    }
#else
# ifdef ASM_DECLARE_FUNCTION_SIZE
  /* We could have switched section in the middle of the function.  */
  if (crtl->has_bb_partition)
    switch_to_section (function_section (decl));
  ASM_DECLARE_FUNCTION_SIZE (asm_out_file, fnname, decl);
# endif
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_fields,
            descriptor_include,
            descriptor_thunks,
            descriptor_initializer,
            varasm_include,
            name_route,
            size_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members x_asm_declare_function_name and \
                 x_asm_declare_function_size.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_asm_declare_function_name"),
                "New function; capture ASM_DECLARE_FUNCTION_NAME \
                 with the varasm default folded in.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_asm_declare_function_size"),
                "New function; capture ASM_DECLARE_FUNCTION_SIZE \
                 when the port defines it.",
            ),
            LogEntry::new(
                "gcc/varasm.cc",
                Some("assemble_start_function"),
                "Emit the function label through the active \
                 backend's capture in a multi-target build.",
            ),
            LogEntry::new(
                "gcc/varasm.cc",
                Some("assemble_end_function"),
                "Likewise for the size directive.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/46-function-label".into(),
        style_allowances: vec!["dot, space, space, end of comment"],
        title: "Emit the function label through the active backend"
            .into(),
        body: vec![
            "assemble_start_function and assemble_end_function \
             expand ASM_DECLARE_FUNCTION_NAME, its \
             ASM_OUTPUT_FUNCTION_LABEL fallback and \
             ASM_DECLARE_FUNCTION_SIZE in the primary's context, \
             and x86's label output runs its own code against its \
             own per-function state. Each descriptor captures the \
             pair whole in the target's header context, with the \
             host's declare-or-label default folded into the label \
             capture, and varasm calls the active backend's."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
    }
}


/// Commit 47: final's operand output goes through the PRINT_OPERAND
/// macro family for a port that has not moved to the print hooks;
/// the host defaults expand them in the primary's context. Same
/// shape as the FUNCTION_VALUE capture.
fn print_operand_macros_commit() -> CommitPlan {
    let descriptor_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c47-descriptor-fields",
            r##"  void (*x_asm_declare_function_name) (FILE *, const char *, tree);
  void (*x_asm_declare_function_size) (FILE *, const char *, tree);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  void (*x_asm_declare_function_name) (FILE *, const char *, tree);
  void (*x_asm_declare_function_size) (FILE *, const char *, tree);

  /* The PRINT_OPERAND macro family of a port that has not moved to
     the print hooks; null when the port defines the hooks
     instead.  */
  void (*x_print_operand) (FILE *, rtx, int);
  void (*x_print_operand_address) (FILE *, rtx);
  bool (*x_print_operand_punct_valid_p) (unsigned char);
};
"##.to_string(),
        ),
    };

    let descriptor_thunks = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c47-descriptor-thunks",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* The PRINT_OPERAND macro family of a port that has not moved to
   the print hooks.  */

#ifdef PRINT_OPERAND
static void
backend_print_operand (FILE *file, rtx x, int code)
{
  PRINT_OPERAND (file, x, code);
}
#endif

#ifdef PRINT_OPERAND_ADDRESS
static void
backend_print_operand_address (FILE *file, rtx x)
{
  PRINT_OPERAND_ADDRESS (file, x);
}
#endif

#ifdef PRINT_OPERAND_PUNCT_VALID_P
static bool
backend_print_operand_punct_valid_p (unsigned char code)
{
  return PRINT_OPERAND_PUNCT_VALID_P (code);
}
#endif

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c47-descriptor-initializer",
            r##"  backend_asm_declare_function_name,
#ifdef ASM_DECLARE_FUNCTION_SIZE
  backend_asm_declare_function_size,
#else
  NULL,
#endif
};
"##,
        ),
        operation: Operation::Replace(
            r##"  backend_asm_declare_function_name,
#ifdef ASM_DECLARE_FUNCTION_SIZE
  backend_asm_declare_function_size,
#else
  NULL,
#endif

#ifdef PRINT_OPERAND
  backend_print_operand,
#else
  NULL,
#endif
#ifdef PRINT_OPERAND_ADDRESS
  backend_print_operand_address,
#else
  NULL,
#endif
#ifdef PRINT_OPERAND_PUNCT_VALID_P
  backend_print_operand_punct_valid_p,
#else
  NULL,
#endif
};
"##.to_string(),
        ),
    };

    let operand_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c47-operand-route",
            r##"#ifdef PRINT_OPERAND
  PRINT_OPERAND (stream, x, code);
#else
  gcc_unreachable ();
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_print_operand != NULL)
    {
      this_target_backend->x_print_operand (stream, x, code);
      return;
    }
  gcc_unreachable ();
#else
# ifdef PRINT_OPERAND
  PRINT_OPERAND (stream, x, code);
# else
  gcc_unreachable ();
# endif
#endif
"##.to_string(),
        ),
    };

    let address_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c47-address-route",
            r##"#ifdef PRINT_OPERAND_ADDRESS
  PRINT_OPERAND_ADDRESS (stream, x);
#else
  gcc_unreachable ();
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_print_operand_address != NULL)
    {
      this_target_backend->x_print_operand_address (stream, x);
      return;
    }
  gcc_unreachable ();
#else
# ifdef PRINT_OPERAND_ADDRESS
  PRINT_OPERAND_ADDRESS (stream, x);
# else
  gcc_unreachable ();
# endif
#endif
"##.to_string(),
        ),
    };

    let punct_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c47-punct-route",
            r##"#ifdef PRINT_OPERAND_PUNCT_VALID_P
  return PRINT_OPERAND_PUNCT_VALID_P (code);
#else
  return false;
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_print_operand_punct_valid_p != NULL)
    return this_target_backend->x_print_operand_punct_valid_p (code);
  return false;
#else
# ifdef PRINT_OPERAND_PUNCT_VALID_P
  return PRINT_OPERAND_PUNCT_VALID_P (code);
# else
  return false;
# endif
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_fields,
            descriptor_thunks,
            descriptor_initializer,
            operand_route,
            address_route,
            punct_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members x_print_operand, \
                 x_print_operand_address and \
                 x_print_operand_punct_valid_p.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_print_operand"),
                "New function; capture PRINT_OPERAND when the port \
                 defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_print_operand_address"),
                "New function; capture PRINT_OPERAND_ADDRESS when \
                 the port defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_print_operand_punct_valid_p"),
                "New function; capture PRINT_OPERAND_PUNCT_VALID_P \
                 when the port defines it.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_print_operand"),
                "Read the capture of the active backend in a \
                 multi-target build.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_print_operand_address"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_print_operand_punct_valid_p"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/47-print-operand".into(),
        title: "Capture the PRINT_OPERAND macro family in the \
                backend descriptor"
            .into(),
        body: vec![
            "A port that has not moved to the print hooks emits its \
             operands through PRINT_OPERAND, PRINT_OPERAND_ADDRESS \
             and PRINT_OPERAND_PUNCT_VALID_P, which the default \
             hooks in targhooks.cc expand in the primary's context: \
             with a hook-based primary the macros are not defined \
             there at all, and m68k reached the gcc_unreachable \
             behind its own macros while writing its first \
             instruction. The same shape as the FUNCTION_VALUE \
             capture: each descriptor captures the three macros in \
             the target's header context when its port defines \
             them, and the default hooks of a multi-target build \
             read the active backend's capture."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 48: asm_fprintf's %R/%L/%U/%I directives print the
/// assembler prefix strings in the primary's context, so m68k lost
/// its immediate '#' on every constant. Four string scalars, flipped
/// like TYPE_OPERAND_FMT.
fn asm_prefix_scalars_commit() -> CommitPlan {
    let scalar_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c48-scalar-members",
            r##"  int (*x_all_regs) (void);
  int (*x_general_regs) (void);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  int (*x_all_regs) (void);
  int (*x_general_regs) (void);
  const char *(*x_register_prefix) (void);
  const char *(*x_local_label_prefix) (void);
  const char *(*x_user_label_prefix) (void);
  const char *(*x_immediate_prefix) (void);
};
"##.to_string(),
        ),
    };

    let scalar_thunks = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c48-scalar-thunks",
            r##"static const struct mt_target_scalars target_scalars =
"##,
        ),
        operation: Operation::InsertBefore(
            r##"/* The assembler prefix strings; empty when the port defines none,
   matching the hosts that print nothing then.  */

static const char *
scalar_register_prefix (void)
{
#ifdef REGISTER_PREFIX
  return REGISTER_PREFIX;
#else
  return "";
#endif
}

static const char *
scalar_local_label_prefix (void)
{
#ifdef LOCAL_LABEL_PREFIX
  return LOCAL_LABEL_PREFIX;
#else
  return "";
#endif
}

static const char *
scalar_user_label_prefix (void)
{
#ifdef USER_LABEL_PREFIX
  return USER_LABEL_PREFIX;
#else
  return "";
#endif
}

static const char *
scalar_immediate_prefix (void)
{
#ifdef IMMEDIATE_PREFIX
  return IMMEDIATE_PREFIX;
#else
  return "";
#endif
}

"##.to_string(),
        ),
    };

    let scalar_table = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c48-scalar-table",
            r##"  scalar_all_regs,
  scalar_general_regs,
};
"##,
        ),
        operation: Operation::Replace(
            r##"  scalar_all_regs,
  scalar_general_regs,
  scalar_register_prefix,
  scalar_local_label_prefix,
  scalar_user_label_prefix,
  scalar_immediate_prefix,
};
"##.to_string(),
        ),
    };

    let defaults_flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c48-defaults-flips",
            r##"#undef GLOBAL_ASM_OP
#define GLOBAL_ASM_OP (mt_active_target_scalars->x_global_asm_op ())
"##,
        ),
        operation: Operation::Replace(
            r##"#undef GLOBAL_ASM_OP
#define GLOBAL_ASM_OP (mt_active_target_scalars->x_global_asm_op ())
#undef REGISTER_PREFIX
#define REGISTER_PREFIX \
  (mt_active_target_scalars->x_register_prefix ())
#undef LOCAL_LABEL_PREFIX
#define LOCAL_LABEL_PREFIX \
  (mt_active_target_scalars->x_local_label_prefix ())
#undef USER_LABEL_PREFIX
#define USER_LABEL_PREFIX \
  (mt_active_target_scalars->x_user_label_prefix ())
#undef IMMEDIATE_PREFIX
#define IMMEDIATE_PREFIX \
  (mt_active_target_scalars->x_immediate_prefix ())
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalar_members,
            scalar_thunks,
            scalar_table,
            defaults_flips,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New members x_register_prefix, \
                 x_local_label_prefix, x_user_label_prefix and \
                 x_immediate_prefix.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_register_prefix"),
                "New function; capture REGISTER_PREFIX.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_local_label_prefix"),
                "New function; capture LOCAL_LABEL_PREFIX.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_user_label_prefix"),
                "New function; capture USER_LABEL_PREFIX.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_immediate_prefix"),
                "New function; capture IMMEDIATE_PREFIX.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route the four prefixes through the active capture \
                 in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/48-asm-prefixes".into(),
        title: "Read the assembler prefix strings from the active \
                backend"
            .into(),
        body: vec![
            "asm_fprintf's %R, %L, %U and %I directives print \
             REGISTER_PREFIX, LOCAL_LABEL_PREFIX, USER_LABEL_PREFIX \
             and IMMEDIATE_PREFIX in the primary's context, and \
             m68k's operand output — which emits its immediate \
             marker through %I — lost the '#' on every constant, \
             since the primary defines no immediate prefix. Four \
             more string scalars in the register-table capture, \
             flipped in the same block as TYPE_OPERAND_FMT; a port \
             without a prefix answers the empty string, matching a \
             host that prints nothing for an undefined macro."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 49: the endianness macros are per-target values that host
/// code read in the primary's context; invisible while every enabled
/// target was little-endian, wrong for m68k's big-endian doubles.
/// Four more int scalars.
fn endianness_scalars_commit() -> CommitPlan {
    let scalar_members = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c49-scalar-members",
            r##"  const char *(*x_immediate_prefix) (void);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  const char *(*x_immediate_prefix) (void);
  int (*x_bytes_big_endian) (void);
  int (*x_words_big_endian) (void);
  int (*x_float_words_big_endian) (void);
  int (*x_reg_words_big_endian) (void);
};
"##.to_string(),
        ),
    };

    let scalar_thunks = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c49-scalar-thunks",
            r##"static const struct mt_target_scalars target_scalars =
"##,
        ),
        operation: Operation::InsertBefore(
            r##"/* The endianness of the target's memory and register words.  */

static int
scalar_bytes_big_endian (void)
{
  return BYTES_BIG_ENDIAN != 0;
}

static int
scalar_words_big_endian (void)
{
  return WORDS_BIG_ENDIAN != 0;
}

static int
scalar_float_words_big_endian (void)
{
  return FLOAT_WORDS_BIG_ENDIAN != 0;
}

static int
scalar_reg_words_big_endian (void)
{
  return REG_WORDS_BIG_ENDIAN != 0;
}

"##.to_string(),
        ),
    };

    let scalar_table = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c49-scalar-table",
            r##"  scalar_immediate_prefix,
};
"##,
        ),
        operation: Operation::Replace(
            r##"  scalar_immediate_prefix,
  scalar_bytes_big_endian,
  scalar_words_big_endian,
  scalar_float_words_big_endian,
  scalar_reg_words_big_endian,
};
"##.to_string(),
        ),
    };

    let defaults_flips = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c49-defaults-flips",
            r##"#undef IMMEDIATE_PREFIX
#define IMMEDIATE_PREFIX \
  (mt_active_target_scalars->x_immediate_prefix ())
"##,
        ),
        operation: Operation::Replace(
            r##"#undef IMMEDIATE_PREFIX
#define IMMEDIATE_PREFIX \
  (mt_active_target_scalars->x_immediate_prefix ())
#undef BYTES_BIG_ENDIAN
#define BYTES_BIG_ENDIAN \
  (mt_active_target_scalars->x_bytes_big_endian ())
#undef WORDS_BIG_ENDIAN
#define WORDS_BIG_ENDIAN \
  (mt_active_target_scalars->x_words_big_endian ())
#undef FLOAT_WORDS_BIG_ENDIAN
#define FLOAT_WORDS_BIG_ENDIAN \
  (mt_active_target_scalars->x_float_words_big_endian ())
#undef REG_WORDS_BIG_ENDIAN
#define REG_WORDS_BIG_ENDIAN \
  (mt_active_target_scalars->x_reg_words_big_endian ())
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalar_members,
            scalar_thunks,
            scalar_table,
            defaults_flips,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New members x_bytes_big_endian, \
                 x_words_big_endian, x_float_words_big_endian and \
                 x_reg_words_big_endian.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_bytes_big_endian"),
                "New function; capture BYTES_BIG_ENDIAN.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_words_big_endian"),
                "New function; capture WORDS_BIG_ENDIAN.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_float_words_big_endian"),
                "New function; capture FLOAT_WORDS_BIG_ENDIAN.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_reg_words_big_endian"),
                "New function; capture REG_WORDS_BIG_ENDIAN.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route the endianness macros through the active \
                 capture in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/49-endianness".into(),
        title: "Read the endianness macros from the active backend"
            .into(),
        body: vec![
            "BYTES_BIG_ENDIAN, WORDS_BIG_ENDIAN, \
             FLOAT_WORDS_BIG_ENDIAN and REG_WORDS_BIG_ENDIAN are \
             per-target values that host code read in the primary's \
             context — invisible while every enabled target agreed \
             with the primary's little-endian answers, and wrong the \
             moment big-endian m68k emitted a double constant: \
             real_to_target composed the words in the primary's \
             order and the printed image had its halves swapped. \
             Four more int scalars in the register-table capture, \
             flipped alongside the other layout scalars."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 50: the reload class and cost defaults expand another
/// old-port macro family in the primary's context; with a hook-based
/// primary every register move cost 2, so IRA parked m68k's double
/// return value in the data registers. Capture the family.
fn reload_class_macros_commit() -> CommitPlan {
    let descriptor_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c50-descriptor-fields",
            r##"  void (*x_print_operand) (FILE *, rtx, int);
  void (*x_print_operand_address) (FILE *, rtx);
  bool (*x_print_operand_punct_valid_p) (unsigned char);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  void (*x_print_operand) (FILE *, rtx, int);
  void (*x_print_operand_address) (FILE *, rtx);
  bool (*x_print_operand_punct_valid_p) (unsigned char);

  /* The reload class and cost macros of a port that has not moved
     to the corresponding hooks; null when the port defines the
     hooks instead.  */
  int (*x_register_move_cost) (machine_mode, int, int);
  unsigned char (*x_class_max_nregs) (int, machine_mode);
  int (*x_preferred_reload_class) (rtx, int);
  int (*x_secondary_reload_class) (int, int, machine_mode, rtx);
};
"##.to_string(),
        ),
    };

    let descriptor_thunks = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c50-descriptor-thunks",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* The reload class and cost macros of a port that has not moved
   to the corresponding hooks.  */

#ifdef REGISTER_MOVE_COST
static int
backend_register_move_cost (machine_mode mode ATTRIBUTE_UNUSED,
			    int from, int to)
{
  return REGISTER_MOVE_COST (mode, (enum reg_class) from,
			     (enum reg_class) to);
}
#endif

#ifdef CLASS_MAX_NREGS
static unsigned char
backend_class_max_nregs (int rclass, machine_mode mode)
{
  /* The macros predate variable-sized modes.  */
  fixed_size_mode fixed_mode = as_a <fixed_size_mode> (mode);
  return (unsigned char) CLASS_MAX_NREGS ((enum reg_class) rclass,
					  fixed_mode);
}
#endif

#ifdef PREFERRED_RELOAD_CLASS
static int
backend_preferred_reload_class (rtx x, int rclass)
{
  return (int) PREFERRED_RELOAD_CLASS (x, (enum reg_class) rclass);
}
#endif

#if defined SECONDARY_RELOAD_CLASS \
  || defined SECONDARY_INPUT_RELOAD_CLASS \
  || defined SECONDARY_OUTPUT_RELOAD_CLASS
static int
backend_secondary_reload_class (int in_p ATTRIBUTE_UNUSED, int rclass,
				machine_mode mode, rtx x)
{
  enum reg_class result = NO_REGS;
#if defined SECONDARY_INPUT_RELOAD_CLASS
  if (in_p)
    result = SECONDARY_INPUT_RELOAD_CLASS ((enum reg_class) rclass,
					   mode, x);
#elif defined SECONDARY_RELOAD_CLASS
  if (in_p)
    result = SECONDARY_RELOAD_CLASS ((enum reg_class) rclass, mode, x);
#endif
#if defined SECONDARY_OUTPUT_RELOAD_CLASS
  if (!in_p)
    result = SECONDARY_OUTPUT_RELOAD_CLASS ((enum reg_class) rclass,
					    mode, x);
#elif defined SECONDARY_RELOAD_CLASS
  if (!in_p)
    result = SECONDARY_RELOAD_CLASS ((enum reg_class) rclass, mode, x);
#endif
  return (int) result;
}
#endif

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c50-descriptor-initializer",
            r##"#ifdef PRINT_OPERAND_PUNCT_VALID_P
  backend_print_operand_punct_valid_p,
#else
  NULL,
#endif
};
"##,
        ),
        operation: Operation::Replace(
            r##"#ifdef PRINT_OPERAND_PUNCT_VALID_P
  backend_print_operand_punct_valid_p,
#else
  NULL,
#endif

#ifdef REGISTER_MOVE_COST
  backend_register_move_cost,
#else
  NULL,
#endif
#ifdef CLASS_MAX_NREGS
  backend_class_max_nregs,
#else
  NULL,
#endif
#ifdef PREFERRED_RELOAD_CLASS
  backend_preferred_reload_class,
#else
  NULL,
#endif
#if defined SECONDARY_RELOAD_CLASS \
  || defined SECONDARY_INPUT_RELOAD_CLASS \
  || defined SECONDARY_OUTPUT_RELOAD_CLASS
  backend_secondary_reload_class,
#else
  NULL,
#endif
};
"##.to_string(),
        ),
    };

    let move_cost_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c50-move-cost-route",
            r##"#ifndef REGISTER_MOVE_COST
  return 2;
#else
  return REGISTER_MOVE_COST (MACRO_MODE (mode),
			     (enum reg_class) from, (enum reg_class) to);
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_register_move_cost != NULL)
    return this_target_backend->x_register_move_cost (mode, (int) from,
						      (int) to);
  return 2;
#else
# ifndef REGISTER_MOVE_COST
  return 2;
# else
  return REGISTER_MOVE_COST (MACRO_MODE (mode),
			     (enum reg_class) from, (enum reg_class) to);
# endif
#endif
"##.to_string(),
        ),
    };

    let nregs_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c50-nregs-route",
            r##"#ifdef CLASS_MAX_NREGS
  return (unsigned char) CLASS_MAX_NREGS ((enum reg_class) rclass,
					  MACRO_MODE (mode));
#else
  /* Targets with variable-sized modes must provide their own definition
     of this hook.  */
  unsigned int size = GET_MODE_SIZE (mode).to_constant ();
  return (size + UNITS_PER_WORD - 1) / UNITS_PER_WORD;
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_class_max_nregs != NULL)
    return this_target_backend->x_class_max_nregs ((int) rclass, mode);
  unsigned int size = GET_MODE_SIZE (mode).to_constant ();
  return (size + UNITS_PER_WORD - 1) / UNITS_PER_WORD;
#else
# ifdef CLASS_MAX_NREGS
  return (unsigned char) CLASS_MAX_NREGS ((enum reg_class) rclass,
					  MACRO_MODE (mode));
# else
  /* Targets with variable-sized modes must provide their own definition
     of this hook.  */
  unsigned int size = GET_MODE_SIZE (mode).to_constant ();
  return (size + UNITS_PER_WORD - 1) / UNITS_PER_WORD;
# endif
#endif
"##.to_string(),
        ),
    };

    let preferred_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c50-preferred-route",
            r##"#ifdef PREFERRED_RELOAD_CLASS
  return (reg_class_t) PREFERRED_RELOAD_CLASS (x, (enum reg_class) rclass);
#else
  return rclass;
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_preferred_reload_class != NULL)
    return (reg_class_t)
      this_target_backend->x_preferred_reload_class (x, (int) rclass);
  return rclass;
#else
# ifdef PREFERRED_RELOAD_CLASS
  return (reg_class_t) PREFERRED_RELOAD_CLASS (x, (enum reg_class) rclass);
# else
  return rclass;
# endif
#endif
"##.to_string(),
        ),
    };

    let secondary_route = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p08c50-secondary-route",
            r##"#ifdef SECONDARY_INPUT_RELOAD_CLASS
  if (in_p)
    rclass = SECONDARY_INPUT_RELOAD_CLASS (reload_class,
					   MACRO_MODE (reload_mode), x);
#endif
#ifdef SECONDARY_OUTPUT_RELOAD_CLASS
  if (! in_p)
    rclass = SECONDARY_OUTPUT_RELOAD_CLASS (reload_class,
					    MACRO_MODE (reload_mode), x);
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  if (this_target_backend->x_secondary_reload_class != NULL)
    rclass = (enum reg_class)
      this_target_backend->x_secondary_reload_class (in_p,
						     (int) reload_class,
						     reload_mode, x);
#else
# ifdef SECONDARY_INPUT_RELOAD_CLASS
  if (in_p)
    rclass = SECONDARY_INPUT_RELOAD_CLASS (reload_class,
					   MACRO_MODE (reload_mode), x);
# endif
# ifdef SECONDARY_OUTPUT_RELOAD_CLASS
  if (! in_p)
    rclass = SECONDARY_OUTPUT_RELOAD_CLASS (reload_class,
					    MACRO_MODE (reload_mode), x);
# endif
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_fields,
            descriptor_thunks,
            descriptor_initializer,
            move_cost_route,
            nregs_route,
            preferred_route,
            secondary_route,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members x_register_move_cost, \
                 x_class_max_nregs, x_preferred_reload_class and \
                 x_secondary_reload_class.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_register_move_cost"),
                "New function; capture REGISTER_MOVE_COST when the \
                 port defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_class_max_nregs"),
                "New function; capture CLASS_MAX_NREGS when the \
                 port defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_preferred_reload_class"),
                "New function; capture PREFERRED_RELOAD_CLASS when \
                 the port defines it.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_secondary_reload_class"),
                "New function; capture the secondary reload class \
                 macros when the port defines any.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_register_move_cost"),
                "Read the capture of the active backend in a \
                 multi-target build.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_class_max_nregs"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_preferred_reload_class"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_secondary_reload"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/50-reload-class-macros".into(),
        title: "Capture the reload class and cost macros in the \
                backend descriptor"
            .into(),
        body: vec![
            "REGISTER_MOVE_COST, CLASS_MAX_NREGS, \
             PREFERRED_RELOAD_CLASS and the secondary reload class \
             macros are the register-allocation surface of a port \
             that has not moved to the corresponding hooks, and the \
             defaults in targhooks.cc expand them in the primary's \
             context: with a hook-based primary every register move \
             cost a flat 2, so IRA saw no reason to keep m68k's \
             double return value out of the data registers and \
             bounced it through them on every return. The captures \
             follow the FUNCTION_VALUE shape; class numbers cross \
             the boundary as integers, and the CLASS_MAX_NREGS \
             capture converts to a fixed-size mode before expanding \
             a macro that predates variable-sized ones."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 51: the clobber-completion companions of the generated
/// recognizer were never routed, and rtl-ssa's explicitly qualified
/// ::recog bypassed the converted surface: fwprop recognized a
/// secondary's insns with the primary's tables at -O2.
fn add_clobbers_routing_commit() -> CommitPlan {
    let descriptor_members = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c51-descriptor-members",
            r##"  rtx_insn *(*split_insns) (rtx, rtx_insn *);
  rtx_insn *(*peephole2_insns) (rtx, rtx_insn *, int *);
"##,
        ),
        operation: Operation::Replace(
            r##"  rtx_insn *(*split_insns) (rtx, rtx_insn *);
  rtx_insn *(*peephole2_insns) (rtx, rtx_insn *, int *);
  void (*add_clobbers) (rtx, int);
  bool (*added_clobbers_hard_reg_p) (int);
"##.to_string(),
        ),
    };

    let descriptor_externs = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c51-descriptor-externs",
            r##"extern rtx_insn *MT_RENAMED (split_insns) (rtx, rtx_insn *);
extern rtx_insn *MT_RENAMED (peephole2_insns) (rtx, rtx_insn *, int *);
"##,
        ),
        operation: Operation::Replace(
            r##"extern rtx_insn *MT_RENAMED (split_insns) (rtx, rtx_insn *);
extern rtx_insn *MT_RENAMED (peephole2_insns) (rtx, rtx_insn *, int *);
extern void MT_RENAMED (add_clobbers) (rtx, int);
extern bool MT_RENAMED (added_clobbers_hard_reg_p) (int);
"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c51-descriptor-initializer",
            r##"  MT_RENAMED (split_insns),
  MT_RENAMED (peephole2_insns),
"##,
        ),
        operation: Operation::Replace(
            r##"  MT_RENAMED (split_insns),
  MT_RENAMED (peephole2_insns),
  MT_RENAMED (add_clobbers),
  MT_RENAMED (added_clobbers_hard_reg_p),
"##.to_string(),
        ),
    };

    let recog_wrappers = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p08c51-recog-wrappers",
            r##"inline rtx_insn *
target_backend_peephole2_insns (rtx pattern, rtx_insn *insn,
				int *pmatch_len)
{
#if ENABLE_MULTI_TARGET
  return this_target_backend->peephole2_insns (pattern, insn, pmatch_len);
#else
  return peephole2_insns (pattern, insn, pmatch_len);
#endif
}
"##,
        ),
        operation: Operation::Replace(
            r##"inline rtx_insn *
target_backend_peephole2_insns (rtx pattern, rtx_insn *insn,
				int *pmatch_len)
{
#if ENABLE_MULTI_TARGET
  return this_target_backend->peephole2_insns (pattern, insn, pmatch_len);
#else
  return peephole2_insns (pattern, insn, pmatch_len);
#endif
}

inline void
target_backend_add_clobbers (rtx pattern, int icode)
{
#if ENABLE_MULTI_TARGET
  this_target_backend->add_clobbers (pattern, icode);
#else
  add_clobbers (pattern, icode);
#endif
}

inline bool
target_backend_added_clobbers_hard_reg_p (int icode)
{
#if ENABLE_MULTI_TARGET
  return this_target_backend->added_clobbers_hard_reg_p (icode);
#else
  return added_clobbers_hard_reg_p (icode);
#endif
}
"##.to_string(),
        ),
    };

    let ssa_recog_site = Edit::Anchored {
        file: "gcc/rtl-ssa/changes.cc".into(),
        anchor: Anchor::once(
            "p08c51-ssa-recog-site",
            "      icode = ::recog (pat, rtl, &num_clobbers);\n",
        ),
        operation: Operation::Replace(
            "      icode = target_backend_recog (pat, rtl, \
             &num_clobbers);\n"
                .to_string(),
        ),
    };

    let ssa_clobbers_site = Edit::Anchored {
        file: "gcc/rtl-ssa/changes.cc".into(),
        anchor: Anchor::once(
            "p08c51-ssa-clobbers-site",
            "      add_clobbers (newpat, icode);\n",
        ),
        operation: Operation::Replace(
            "      target_backend_add_clobbers (newpat, icode);\n"
                .to_string(),
        ),
    };

    let recog_sites = Edit::Anchored {
        file: "gcc/recog.cc".into(),
        anchor: Anchor::once(
            "p08c51-recog-sites",
            r##"      if (added_clobbers_hard_reg_p (icode))
	return true;

      newpat = gen_rtx_PARALLEL (VOIDmode, rtvec_alloc (num_clobbers + 1));
      XVECEXP (newpat, 0, 0) = pat;
      add_clobbers (newpat, icode);
"##,
        ),
        operation: Operation::Replace(
            r##"      if (target_backend_added_clobbers_hard_reg_p (icode))
	return true;

      newpat = gen_rtx_PARALLEL (VOIDmode, rtvec_alloc (num_clobbers + 1));
      XVECEXP (newpat, 0, 0) = pat;
      target_backend_add_clobbers (newpat, icode);
"##.to_string(),
        ),
    };

    let combine_site = Edit::Anchored {
        file: "gcc/combine.cc".into(),
        anchor: Anchor::once(
            "p08c51-combine-site",
            "      add_clobbers (newpat, insn_code_number);\n",
        ),
        operation: Operation::Replace(
            "      target_backend_add_clobbers (newpat, \
             insn_code_number);\n"
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_members,
            descriptor_externs,
            descriptor_initializer,
            recog_wrappers,
            ssa_recog_site,
            ssa_clobbers_site,
            recog_sites,
            combine_site,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New members add_clobbers and \
                 added_clobbers_hard_reg_p.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                None,
                "Declare and install the renamed pair.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                Some("target_backend_add_clobbers"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                Some("target_backend_added_clobbers_hard_reg_p"),
                "New function.",
            ),
            LogEntry::new(
                "gcc/recog.cc",
                Some("insn_invalid_p"),
                "Complete clobbers through the active backend.",
            ),
            LogEntry::new(
                "gcc/rtl-ssa/changes.cc",
                Some("recog_level2"),
                "Recognize and complete clobbers through the active \
                 backend.",
            ),
            LogEntry::new(
                "gcc/combine.cc",
                Some("recog_for_combine_1"),
                "Complete clobbers through the active backend.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/51-add-clobbers".into(),
        title: "Route the clobber-completion entry points through \
                the active backend"
            .into(),
        body: vec![
            "recog's companions add_clobbers and \
             added_clobbers_hard_reg_p are generated per target but \
             were never routed, and rtl-ssa's explicitly qualified \
             ::recog call bypassed the converted recognizer surface \
             entirely: at -O2, forward propagation recognized a \
             secondary's instructions with the primary's recognizer \
             and walked the mismatched code number into the \
             extractor. The pair joins the descriptor's generated \
             entry points, and the four host call sites go through \
             the backend wrappers."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 52: the primary's port passes are woven into the pass
/// manager at build time and their gates ran — reading the primary's
/// options — whatever target was active. The pass-instances
/// generator marks target-inserted instances and the gate skips
/// them, unevaluated, for any other backend.
fn target_pass_gating_commit() -> CommitPlan {
    let awk_record = Edit::Anchored {
        file: "gcc/gen-pass-instances.awk".into(),
        anchor: Anchor::once(
            "p08c52-awk-record",
            r##"  arg3 = args[3];
  sub(/^[ \t]*/, "", arg3);
  new_line = prefix "NEXT_PASS (" arg3;
"##,
        ),
        operation: Operation::Replace(
            r##"  arg3 = args[3];
  sub(/^[ \t]*/, "", arg3);
  inserted_name = arg3;
  sub(/[ \t]*,.*$/, "", inserted_name);
  if (!(inserted_name in target_inserted_names))
    {
      target_inserted_names[inserted_name] = 1;
      target_inserted_order[++target_inserted_count] = inserted_name;
    }
  new_line = prefix "NEXT_PASS (" arg3;
"##.to_string(),
        ),
    };

    let awk_emit = Edit::Anchored {
        file: "gcc/gen-pass-instances.awk".into(),
        anchor: Anchor::once(
            "p08c52-awk-emit",
            r##"  # print out the #undefs
  print "#undef INSERT_PASSES_AFTER"
"##,
        ),
        operation: Operation::Replace(
            r##"  # Mark the instances the target's own passes.def inserted; a
  # multi-target compiler must not run them for another backend.
  for (i = 1; i <= target_inserted_count; i++)
    {
      name = target_inserted_order[i];
      for (j = 1; j <= pass_final_counts[name]; j++)
	printf "TARGET_INSERTED_PASS (%s, %d)\n", name, j;
    }
  # print out the #undefs
  print "#undef INSERT_PASSES_AFTER"
  print "#undef TARGET_INSERTED_PASS"
"##.to_string(),
        ),
    };

    let pass_field = Edit::Anchored {
        file: "gcc/tree-pass.h".into(),
        anchor: Anchor::once(
            "p08c52-pass-field",
            r##"protected:
  gcc::context *m_ctxt;
};
"##,
        ),
        operation: Operation::Replace(
            r##"protected:
  gcc::context *m_ctxt;

#if ENABLE_MULTI_TARGET
public:
  /* Whether the primary's own passes.def inserted this instance;
     it must not run for another active backend.  */
  bool mt_target_inserted = false;
#endif
};
"##.to_string(),
        ),
    };

    let zero_context = Edit::Anchored {
        file: "gcc/passes.cc".into(),
        anchor: Anchor::once(
            "p08c52-zero-context",
            r##"#define NEXT_PASS_WITH_ARGS(PASS, NUM, ...) NEXT_PASS (PASS, NUM)
#define TERMINATE_PASS_LIST(PASS)
#include "pass-instances.def"
"##,
        ),
        operation: Operation::Replace(
            r##"#define NEXT_PASS_WITH_ARGS(PASS, NUM, ...) NEXT_PASS (PASS, NUM)
#define TERMINATE_PASS_LIST(PASS)
#define TARGET_INSERTED_PASS(PASS, NUM)
#include "pass-instances.def"
"##.to_string(),
        ),
    };

    let build_context = Edit::Anchored {
        file: "gcc/passes.cc".into(),
        anchor: Anchor::once(
            "p08c52-build-context",
            r##"	  i++;						\
	}						\
    } while (0)

#include "pass-instances.def"
"##,
        ),
        operation: Operation::Replace(
            r##"	  i++;						\
	}						\
    } while (0)

#if ENABLE_MULTI_TARGET
#define TARGET_INSERTED_PASS(PASS, NUM) \
  m_ ## PASS ## _ ## NUM->mt_target_inserted = true;
#else
#define TARGET_INSERTED_PASS(PASS, NUM)
#endif

#include "pass-instances.def"
"##.to_string(),
        ),
    };

    let manager_context = Edit::Anchored {
        file: "gcc/pass_manager.h".into(),
        anchor: Anchor::once(
            "p08c52-manager-context",
            concat!(
                "#define NEXT_PASS_WITH_ARGS(PASS, NUM, ...) \
                 NEXT_PASS (PASS, NUM)\n",
                "#define TERMINATE_PASS_LIST(PASS)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#define NEXT_PASS_WITH_ARGS(PASS, NUM, ...) \
                 NEXT_PASS (PASS, NUM)\n",
                "#define TERMINATE_PASS_LIST(PASS)\n",
                "#define TARGET_INSERTED_PASS(PASS, NUM)\n",
            )
            .to_string(),
        ),
    };

    let passes_include = Edit::Anchored {
        file: "gcc/passes.cc".into(),
        anchor: Anchor::once(
            "p08c52-passes-include",
            "#include \"stringpool.h\"\n#include \"attribs.h\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"stringpool.h\"\n",
                "#include \"attribs.h\"\n",
                "#include \"target-backend.h\"\n",
            )
            .to_string(),
        ),
    };

    let gate_check = Edit::Anchored {
        file: "gcc/passes.cc".into(),
        anchor: Anchor::once(
            "p08c52-gate-check",
            r##"  gate_status = pass->gate (cfun);
  gate_status = override_gate_status (pass, current_function_decl, gate_status);
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  /* A pass the primary's port inserted must not run — nor evaluate
     its gate, which reads the primary's options — for another
     active backend.  */
  if (pass->mt_target_inserted
      && this_target_backend != &default_target_backend)
    gate_status = false;
  else
    gate_status = pass->gate (cfun);
#else
  gate_status = pass->gate (cfun);
#endif
  gate_status = override_gate_status (pass, current_function_decl, gate_status);
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            awk_record,
            awk_emit,
            pass_field,
            zero_context,
            build_context,
            manager_context,
            passes_include,
            gate_check,
        ],
        log: vec![
            LogEntry::new(
                "gcc/gen-pass-instances.awk",
                Some("insert_remove_pass"),
                "Record the pass names the target's passes.def \
                 inserts.",
            ),
            LogEntry::new(
                "gcc/gen-pass-instances.awk",
                Some("END"),
                "Emit a TARGET_INSERTED_PASS marker per inserted \
                 instance.",
            ),
            LogEntry::new(
                "gcc/tree-pass.h",
                Some("opt_pass"),
                "New member mt_target_inserted in a multi-target \
                 build.",
            ),
            LogEntry::new(
                "gcc/pass_manager.h",
                Some("pass_manager"),
                "Ignore the markers in the member declarations.",
            ),
            LogEntry::new(
                "gcc/passes.cc",
                Some("pass_manager::pass_manager"),
                "Flag the marked instances in a multi-target build.",
            ),
            LogEntry::new(
                "gcc/passes.cc",
                Some("execute_one_pass"),
                "Skip a target-inserted pass, gate unevaluated, when \
                 another backend is active.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/52-target-pass-gating".into(),
        title: "Gate the primary's inserted passes on the active \
                backend"
            .into(),
        body: vec![
            "The primary's port passes — x86's stv, x86_cse, \
             vzeroupper and companions — are woven into the pass \
             manager at build time, and their gates, which read the \
             primary's own options, ran for whatever target was \
             active: m68k at -O2 walked straight into x86_cse. The \
             pass-instances generator now emits a marker for every \
             instance a target passes.def inserted, the pass \
             manager flags those instances, and execute_one_pass \
             skips them — without evaluating their gates — when the \
             active backend is not the primary. A secondary's own \
             port passes are not woven at all in a multi-target \
             build; running them is a known limitation recorded for \
             the optimization work."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 53: a tune-less port's insn_default_latency is a plain
/// generated function, and the descriptor stored a null where the
/// scheduler expected the tune-selected pointer shape: aarch64
/// crashed computing its first -O2 insn cost. A static pointer gives
/// the plain function the selected shape.
fn latency_pointer_shape_commit() -> CommitPlan {
    let descriptor_pointer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c53-descriptor-pointer",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* Without a tune attribute the generated insn_default_latency is
   a plain function; a static pointer gives it the shape of the
   tune-selected variant, so the scheduler's routed call has one
   form.  */
#if defined (INSN_SCHEDULING) && !defined (HAVE_INIT_SCHED_ATTRS)
static int (*backend_insn_default_latency) (rtx_insn *)
  = insn_default_latency;
#endif

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c53-descriptor-initializer",
            r##"# else
    /* Without a tune attribute, init_sched_attrs is a stub macro and
       insn_default_latency a plain function; the activation phase
       supplies the wrapper.  */
    NULL,
    NULL,
# endif
"##,
        ),
        operation: Operation::Replace(
            r##"# else
    /* Without a tune attribute, init_sched_attrs is a stub macro and
       insn_default_latency a plain function; the static pointer
       above gives it the tune-selected shape.  */
    NULL,
    &backend_insn_default_latency,
# endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![descriptor_pointer, descriptor_initializer],
        log: vec![
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_insn_default_latency"),
                "New variable; give a tune-less port's plain \
                 insn_default_latency the tune-selected pointer \
                 shape.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/53-latency-shape".into(),
        title: "Capture a tune-less port's insn_default_latency"
            .into(),
        body: vec![
            "genattr gives insn_default_latency two shapes: with a \
             tune attribute it is a function pointer variable that \
             init_sched_attrs selects, and the descriptor captures \
             the variable's address; without one it is a plain \
             generated function, and the descriptor stored a null \
             the scheduler dereferenced computing its first \
             instruction cost at -O2. A static pointer initialized \
             to the plain function gives both shapes the same form \
             at the capture, and the null case is gone."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 54: MAX_SUPPORTED_STACK_ALIGNMENT is chosen by an #ifdef
/// on whether the port defines MAX_STACK_ALIGNMENT, so host code
/// compiled the primary's branch and clamped a secondary's argument
/// boundary with the wrong limit: m68k parameters lost half their
/// alignment and every -O2 frame layout shifted. Capture the chosen
/// value per target.
fn max_supported_alignment_commit() -> CommitPlan {
    let scalar_member = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c54-scalar-member",
            r##"  int (*x_reg_words_big_endian) (void);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  int (*x_reg_words_big_endian) (void);
  unsigned int (*x_max_supported_stack_alignment) (void);
};
"##.to_string(),
        ),
    };

    let scalar_thunk = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c54-scalar-thunk",
            r##"static const struct mt_target_scalars target_scalars =
"##,
        ),
        operation: Operation::InsertBefore(
            r##"/* Whether the port defines MAX_STACK_ALIGNMENT selects between
   two defaults.h definitions; the capture evaluates the choice in
   the target's own context.  */
static unsigned int
scalar_max_supported_stack_alignment (void)
{
  return MAX_SUPPORTED_STACK_ALIGNMENT;
}

"##.to_string(),
        ),
    };

    let scalar_table = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c54-scalar-table",
            r##"  scalar_reg_words_big_endian,
};
"##,
        ),
        operation: Operation::Replace(
            r##"  scalar_reg_words_big_endian,
  scalar_max_supported_stack_alignment,
};
"##.to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c54-defaults-flip",
            r##"#ifdef MAX_STACK_ALIGNMENT
#define MAX_SUPPORTED_STACK_ALIGNMENT MAX_STACK_ALIGNMENT
#else
#define MAX_STACK_ALIGNMENT STACK_BOUNDARY
#define MAX_SUPPORTED_STACK_ALIGNMENT PREFERRED_STACK_BOUNDARY
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#ifdef MAX_STACK_ALIGNMENT
#define MAX_SUPPORTED_STACK_ALIGNMENT MAX_STACK_ALIGNMENT
#else
#define MAX_STACK_ALIGNMENT STACK_BOUNDARY
#define MAX_SUPPORTED_STACK_ALIGNMENT PREFERRED_STACK_BOUNDARY
#endif

/* The definition above chose a branch by whether the primary
   defines MAX_STACK_ALIGNMENT; the active target's capture made
   its own choice.  This flip must follow the definition, which
   would otherwise redefine over it.  */
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
#undef MAX_SUPPORTED_STACK_ALIGNMENT
#define MAX_SUPPORTED_STACK_ALIGNMENT \
  (mt_active_target_scalars->x_max_supported_stack_alignment ())
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalar_member,
            scalar_thunk,
            scalar_table,
            defaults_flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New member x_max_supported_stack_alignment.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_max_supported_stack_alignment"),
                "New function; capture \
                 MAX_SUPPORTED_STACK_ALIGNMENT.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route it through the active capture in \
                 multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/54-max-supported-alignment".into(),
        title: "Read MAX_SUPPORTED_STACK_ALIGNMENT from the active \
                backend"
            .into(),
        body: vec![
            "Whether a port defines MAX_STACK_ALIGNMENT selects \
             between two definitions of \
             MAX_SUPPORTED_STACK_ALIGNMENT, and host code compiled \
             the branch the primary's headers choose: with a \
             stack-realigning primary the macro became the flipped \
             MAX_STACK_ALIGNMENT, whose fallback for a port without \
             one is STACK_BOUNDARY, and locate_and_pad_parm clamped \
             m68k's 32-bit argument boundary to its 16-bit stack \
             boundary — halving every parameter's recorded \
             alignment and shifting each -O2 frame layout. The \
             capture evaluates the #ifdef choice in the target's \
             own context, where a port without MAX_STACK_ALIGNMENT \
             answers its preferred stack boundary, as a \
             single-target compiler does."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 55: CONSTANT_ADDRESS_P decides whether a call may use the
/// symbol directly, and host code asked the primary: m68k's -O2
/// calls lost their address-register form. One captured callable.
fn constant_address_capture_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c55-descriptor-field",
            r##"  int (*x_secondary_reload_class) (int, int, machine_mode, rtx);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  int (*x_secondary_reload_class) (int, int, machine_mode, rtx);

  /* CONSTANT_ADDRESS_P.  */
  bool (*x_constant_address_p) (rtx);
};
"##.to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c55-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* CONSTANT_ADDRESS_P, the target's judgement of a constant as a
   directly usable address.  */

static bool
backend_constant_address_p (rtx x)
{
  return CONSTANT_ADDRESS_P (x);
}

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c55-descriptor-initializer",
            r##"#if defined SECONDARY_RELOAD_CLASS \
  || defined SECONDARY_INPUT_RELOAD_CLASS \
  || defined SECONDARY_OUTPUT_RELOAD_CLASS
  backend_secondary_reload_class,
#else
  NULL,
#endif
};
"##,
        ),
        operation: Operation::Replace(
            r##"#if defined SECONDARY_RELOAD_CLASS \
  || defined SECONDARY_INPUT_RELOAD_CLASS \
  || defined SECONDARY_OUTPUT_RELOAD_CLASS
  backend_secondary_reload_class,
#else
  NULL,
#endif

  backend_constant_address_p,
};
"##.to_string(),
        ),
    };

    let registry_boot = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c55-registry-boot",
            r##"bool (*mt_active_epilogue_uses) (int);
static const int mt_epilogue_uses_boot
  = (mt_active_epilogue_uses
     = default_target_backend.x_epilogue_uses, 0);
"##,
        ),
        operation: Operation::Replace(
            r##"bool (*mt_active_epilogue_uses) (int);
static const int mt_epilogue_uses_boot
  = (mt_active_epilogue_uses
     = default_target_backend.x_epilogue_uses, 0);

bool (*mt_active_constant_address_p) (rtx);
static const int mt_constant_address_boot
  = (mt_active_constant_address_p
     = default_target_backend.x_constant_address_p, 0);
"##.to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c55-registry-install",
            "  mt_active_epilogue_uses = \
             backend->x_epilogue_uses;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_active_epilogue_uses = \
                 backend->x_epilogue_uses;\n",
                "  mt_active_constant_address_p = \
                 backend->x_constant_address_p;\n",
            )
            .to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c55-defaults-flip",
            r##"extern bool (*mt_active_epilogue_uses) (int);
#undef EPILOGUE_USES
#define EPILOGUE_USES(REGNO) \
  (mt_active_epilogue_uses ((int) (REGNO)))
"##,
        ),
        operation: Operation::Replace(
            r##"extern bool (*mt_active_epilogue_uses) (int);
#undef EPILOGUE_USES
#define EPILOGUE_USES(REGNO) \
  (mt_active_epilogue_uses ((int) (REGNO)))
extern bool (*mt_active_constant_address_p) (rtx);
#undef CONSTANT_ADDRESS_P
#define CONSTANT_ADDRESS_P(X) \
  (mt_active_constant_address_p (X))
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_thunk,
            descriptor_initializer,
            registry_boot,
            registry_install,
            defaults_flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_constant_address_p.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_constant_address_p"),
                "New function; capture CONSTANT_ADDRESS_P.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_constant_address_p"),
                "New pointer; boot it to the primary's capture and \
                 install the active backend's.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route CONSTANT_ADDRESS_P through the active \
                 capture in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/55-constant-address".into(),
        title: "Route CONSTANT_ADDRESS_P through the active backend"
            .into(),
        body: vec![
            "CONSTANT_ADDRESS_P is the target's judgement of \
             whether a constant can stand as an address — \
             prepare_call_address uses it to decide between calling \
             a symbol directly and loading it into a register — and \
             host code asked the primary: m68k, whose macro defers \
             to its own legitimate-constant test, lost the \
             address-register form of its -O2 calls. One captured \
             callable, routed through a registry-installed pointer; \
             a port without the macro captures the defaults.h \
             fallback."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 56: NO_FUNCTION_CSE is the primary's answer in host code,
/// so a call's address was never hoisted into a register for a
/// target that wants it: the last m68k -O2 body difference.
fn function_cse_scalar_commit() -> CommitPlan {
    let scalar_member = Edit::Anchored {
        file: "gcc/register-tables.h".into(),
        anchor: Anchor::once(
            "p08c56-scalar-member",
            r##"  unsigned int (*x_max_supported_stack_alignment) (void);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  unsigned int (*x_max_supported_stack_alignment) (void);
  int (*x_no_function_cse) (void);
};
"##.to_string(),
        ),
    };

    let scalar_thunk = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c56-scalar-thunk",
            r##"static const struct mt_target_scalars target_scalars =
"##,
        ),
        operation: Operation::InsertBefore(
            r##"static int
scalar_no_function_cse (void)
{
  return NO_FUNCTION_CSE != 0;
}

"##.to_string(),
        ),
    };

    let scalar_table = Edit::Anchored {
        file: "gcc/target-register-tables.cc".into(),
        anchor: Anchor::once(
            "p08c56-scalar-table",
            r##"  scalar_max_supported_stack_alignment,
};
"##,
        ),
        operation: Operation::Replace(
            r##"  scalar_max_supported_stack_alignment,
  scalar_no_function_cse,
};
"##.to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c56-defaults-flip",
            r##"extern bool (*mt_active_constant_address_p) (rtx);
#undef CONSTANT_ADDRESS_P
#define CONSTANT_ADDRESS_P(X) \
  (mt_active_constant_address_p (X))
"##,
        ),
        operation: Operation::Replace(
            r##"extern bool (*mt_active_constant_address_p) (rtx);
#undef CONSTANT_ADDRESS_P
#define CONSTANT_ADDRESS_P(X) \
  (mt_active_constant_address_p (X))
#undef NO_FUNCTION_CSE
#define NO_FUNCTION_CSE \
  (mt_active_target_scalars->x_no_function_cse () != 0)
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            scalar_member,
            scalar_thunk,
            scalar_table,
            defaults_flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/register-tables.h",
                Some("mt_target_scalars"),
                "New member x_no_function_cse.",
            ),
            LogEntry::new(
                "gcc/target-register-tables.cc",
                Some("scalar_no_function_cse"),
                "New function; capture NO_FUNCTION_CSE.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route it through the active capture in \
                 multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/56-function-cse".into(),
        title: "Read NO_FUNCTION_CSE from the active backend".into(),
        body: vec![
            "Whether a call's address is worth hoisting into a \
             register is the target's judgement — \
             prepare_call_address forces the address into a pseudo \
             when the port allows function CSE and optimization is \
             on — and host code answered with the primary's \
             NO_FUNCTION_CSE: for x86 a direct call is always \
             preferred, so m68k, whose calls through an address \
             register can be cheaper, never got the hoisted form \
             and its optimized recursion diverged from a \
             single-target compiler. One more scalar in the \
             register-table capture."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 57: the flipped integer scalars are runtime calls, so the
/// front end can no longer see them as non-negative constants and
/// -Wsign-compare fires at hundreds of unchanged comparison sites.
/// A mask restores the visible value range.
fn sign_compare_masks_commit() -> CommitPlan {
    let edits = vec![
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-first-pseudo-register",
                r##"#define FIRST_PSEUDO_REGISTER mt_first_pseudo_register
"##,
            ),
            operation: Operation::Replace(r##"#define FIRST_PSEUDO_REGISTER ((int) (mt_first_pseudo_register & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-n-reg-classes",
                r##"#define N_REG_CLASSES mt_n_reg_classes
"##,
            ),
            operation: Operation::Replace(r##"#define N_REG_CLASSES ((int) (mt_n_reg_classes & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-char-type-size",
                r##"#define CHAR_TYPE_SIZE (mt_active_target_scalars->x_char_type_size ())
"##,
            ),
            operation: Operation::Replace(r##"#define CHAR_TYPE_SIZE \
  ((int) (mt_active_target_scalars->x_char_type_size () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-short-type-size",
                r##"#define SHORT_TYPE_SIZE (mt_active_target_scalars->x_short_type_size ())
"##,
            ),
            operation: Operation::Replace(r##"#define SHORT_TYPE_SIZE \
  ((int) (mt_active_target_scalars->x_short_type_size () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-int-type-size",
                r##"#define INT_TYPE_SIZE (mt_active_target_scalars->x_int_type_size ())
"##,
            ),
            operation: Operation::Replace(r##"#define INT_TYPE_SIZE \
  ((int) (mt_active_target_scalars->x_int_type_size () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-long-type-size",
                r##"#define LONG_TYPE_SIZE (mt_active_target_scalars->x_long_type_size ())
"##,
            ),
            operation: Operation::Replace(r##"#define LONG_TYPE_SIZE \
  ((int) (mt_active_target_scalars->x_long_type_size () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-long-long-type-size",
                r##"#define LONG_LONG_TYPE_SIZE (mt_active_target_scalars->x_long_long_type_size ())
"##,
            ),
            operation: Operation::Replace(r##"#define LONG_LONG_TYPE_SIZE \
  ((int) (mt_active_target_scalars->x_long_long_type_size () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-units-per-word",
                r##"#define UNITS_PER_WORD (mt_active_target_scalars->x_units_per_word ())
"##,
            ),
            operation: Operation::Replace(r##"#define UNITS_PER_WORD \
  ((int) (mt_active_target_scalars->x_units_per_word () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-bits-per-word",
                r##"#define BITS_PER_WORD (mt_active_target_scalars->x_bits_per_word ())
"##,
            ),
            operation: Operation::Replace(r##"#define BITS_PER_WORD \
  ((int) (mt_active_target_scalars->x_bits_per_word () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-pointer-size",
                r##"#define POINTER_SIZE (mt_active_target_scalars->x_pointer_size ())
"##,
            ),
            operation: Operation::Replace(r##"#define POINTER_SIZE \
  ((int) (mt_active_target_scalars->x_pointer_size () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-stack-boundary",
                r##"#define STACK_BOUNDARY (mt_active_target_scalars->x_stack_boundary ())
"##,
            ),
            operation: Operation::Replace(r##"#define STACK_BOUNDARY \
  ((int) (mt_active_target_scalars->x_stack_boundary () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-preferred-stack-boundary",
                r##"#define PREFERRED_STACK_BOUNDARY \
  (mt_active_target_scalars->x_preferred_stack_boundary ())
"##,
            ),
            operation: Operation::Replace(r##"#define PREFERRED_STACK_BOUNDARY \
  ((int) (mt_active_target_scalars->x_preferred_stack_boundary () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-biggest-alignment",
                r##"#define BIGGEST_ALIGNMENT (mt_active_target_scalars->x_biggest_alignment ())
"##,
            ),
            operation: Operation::Replace(r##"#define BIGGEST_ALIGNMENT \
  ((int) (mt_active_target_scalars->x_biggest_alignment () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-move-max",
                r##"#define MOVE_MAX (mt_active_target_scalars->x_move_max ())
"##,
            ),
            operation: Operation::Replace(r##"#define MOVE_MAX ((int) (mt_active_target_scalars->x_move_max () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-move-max-pieces",
                r##"#define MOVE_MAX_PIECES \
  (mt_active_target_scalars->x_move_max_pieces ())
"##,
            ),
            operation: Operation::Replace(r##"#define MOVE_MAX_PIECES \
  ((int) (mt_active_target_scalars->x_move_max_pieces () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-store-max-pieces",
                r##"#define STORE_MAX_PIECES \
  (mt_active_target_scalars->x_store_max_pieces ())
"##,
            ),
            operation: Operation::Replace(r##"#define STORE_MAX_PIECES \
  ((int) (mt_active_target_scalars->x_store_max_pieces () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-compare-max-pieces",
                r##"#define COMPARE_MAX_PIECES \
  (mt_active_target_scalars->x_compare_max_pieces ())
"##,
            ),
            operation: Operation::Replace(r##"#define COMPARE_MAX_PIECES \
  ((int) (mt_active_target_scalars->x_compare_max_pieces () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-function-boundary",
                r##"#define FUNCTION_BOUNDARY \
  (mt_active_target_scalars->x_function_boundary ())
"##,
            ),
            operation: Operation::Replace(r##"#define FUNCTION_BOUNDARY \
  ((int) (mt_active_target_scalars->x_function_boundary () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c57-dwarf-frame-registers",
                r##"#define DWARF_FRAME_REGISTERS \
  (mt_active_dwarf_ops->x_dwarf_frame_registers ())
"##,
            ),
            operation: Operation::Replace(r##"#define DWARF_FRAME_REGISTERS \
  ((int) (mt_active_dwarf_ops->x_dwarf_frame_registers () & 0xffff))
"##.to_string()),
        },
    ];

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Mask the flipped integer scalars so the comparison \
                 warnings see a non-negative range.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/57-sign-compare-masks".into(),
        title: "Keep the flipped scalars visibly non-negative for \
                -Wsign-compare"
            .into(),
        body: vec![
            "A port's integer parameters are non-negative constants \
             and the front end suppresses -Wsign-compare for them; \
             flipped to runtime calls they lost that visible range, \
             and hundreds of unchanged comparisons across the \
             compiler started warning ahead of the -Werror \
             bootstrap. Masking each flipped value to its \
             plainly-sufficient sixteen bits restores a provably \
             non-negative operand in either comparison direction, \
             at no semantic cost: every masked parameter is a \
             register count, a type size or an alignment, orders \
             of magnitude below the mask. MAX_STACK_ALIGNMENT alone \
             stays uncast: x86 captures MAX_OFILE_ALIGNMENT there, \
             1 << 31, past any int mask, so it keeps the port \
             definition's unsigned type — its comparison partners \
             are themselves masked or explicitly widened."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 58: second -Wsign-compare pass — the pointer register
/// number scalars and the derived rtl.h predicates over them.
fn sign_compare_masks_two_commit() -> CommitPlan {
    let edits = vec![
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c58-stack-pointer-regnum",
                r##"#define STACK_POINTER_REGNUM \
  (mt_active_target_scalars->x_stack_pointer_regnum ())
"##,
            ),
            operation: Operation::Replace(r##"#define STACK_POINTER_REGNUM \
  ((int) (mt_active_target_scalars->x_stack_pointer_regnum () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c58-frame-pointer-regnum",
                r##"#define FRAME_POINTER_REGNUM \
  (mt_active_target_scalars->x_frame_pointer_regnum ())
"##,
            ),
            operation: Operation::Replace(r##"#define FRAME_POINTER_REGNUM \
  ((int) (mt_active_target_scalars->x_frame_pointer_regnum () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c58-hard-frame-pointer-regnum",
                r##"#define HARD_FRAME_POINTER_REGNUM \
  (mt_active_target_scalars->x_hard_frame_pointer_regnum ())
"##,
            ),
            operation: Operation::Replace(r##"#define HARD_FRAME_POINTER_REGNUM \
  ((int) (mt_active_target_scalars->x_hard_frame_pointer_regnum () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c58-arg-pointer-regnum",
                r##"#define ARG_POINTER_REGNUM \
  (mt_active_target_scalars->x_arg_pointer_regnum ())
"##,
            ),
            operation: Operation::Replace(r##"#define ARG_POINTER_REGNUM \
  ((int) (mt_active_target_scalars->x_arg_pointer_regnum () & 0xffff))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c58-dwarf-frame-return-column",
                r##"#define DWARF_FRAME_RETURN_COLUMN \
  (mt_active_dwarf_ops->x_dwarf_frame_return_column ())
"##,
            ),
            operation: Operation::Replace(r##"#define DWARF_FRAME_RETURN_COLUMN \
  ((int) (mt_active_dwarf_ops->x_dwarf_frame_return_column () & 0xffff))
"##.to_string()),
        },
    ];

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Mask the flipped register number scalars likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/58-sign-compare-regnums".into(),
        title: "Mask the flipped register numbers for -Wsign-compare"
            .into(),
        body: vec![
            "The second pass of the warning sweep: the pointer \
             register number scalars, and through them the rtl.h \
             predicates they compose, are compared against unsigned \
             register numbers throughout the compiler. The same \
             sixteen-bit mask restores the visibly non-negative \
             operand."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 59: third -Wsign-compare pass — derived macros whose
/// arithmetic hides the masked operands' range, and the handful of
/// comparison sites that subtract from a flipped scalar.
fn sign_compare_sites_commit() -> CommitPlan {
    let edits = vec![
        Edit::Anchored {
            file: "gcc/rtl.h".into(),
            anchor: Anchor::once(
                "p08c59-rtlh-virtual-remask",
                r##"#define LAST_VIRTUAL_REGISTER		((FIRST_VIRTUAL_REGISTER) + 5)
"##,
            ),
            operation: Operation::Replace(r##"#define LAST_VIRTUAL_REGISTER		((FIRST_VIRTUAL_REGISTER) + 5)

#if ENABLE_MULTI_TARGET
/* The virtual register numbers build on the flipped register count
   by addition, which hides its non-negative range from
   -Wsign-compare; mask each derived number as the scalars are.  */
#undef VIRTUAL_STACK_VARS_REGNUM
#define VIRTUAL_STACK_VARS_REGNUM \
  ((int) (((FIRST_VIRTUAL_REGISTER) + 1) & 0xffff))
#undef VIRTUAL_STACK_DYNAMIC_REGNUM
#define VIRTUAL_STACK_DYNAMIC_REGNUM \
  ((int) (((FIRST_VIRTUAL_REGISTER) + 2) & 0xffff))
#undef VIRTUAL_OUTGOING_ARGS_REGNUM
#define VIRTUAL_OUTGOING_ARGS_REGNUM \
  ((int) (((FIRST_VIRTUAL_REGISTER) + 3) & 0xffff))
#undef VIRTUAL_CFA_REGNUM
#define VIRTUAL_CFA_REGNUM ((int) (((FIRST_VIRTUAL_REGISTER) + 4) & 0xffff))
#undef LAST_VIRTUAL_REGISTER
#define LAST_VIRTUAL_REGISTER ((int) (((FIRST_VIRTUAL_REGISTER) + 5) & 0xffff))
#undef VIRTUAL_PREFERRED_STACK_BOUNDARY_REGNUM
#define VIRTUAL_PREFERRED_STACK_BOUNDARY_REGNUM \
  ((int) (((FIRST_VIRTUAL_REGISTER) + 5) & 0xffff))
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c59-dwarf2-addr-size",
                r##"#ifndef DWARF2_ADDR_SIZE
#define DWARF2_ADDR_SIZE ((POINTER_SIZE + BITS_PER_UNIT - 1) / BITS_PER_UNIT)
#endif
"##,
            ),
            operation: Operation::Replace(r##"#ifndef DWARF2_ADDR_SIZE
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
/* The division hides the flipped operand's range from
   -Wsign-compare; mask the result as the scalars are.  */
#define DWARF2_ADDR_SIZE \
  ((int) ((((POINTER_SIZE + BITS_PER_UNIT - 1) / BITS_PER_UNIT)) & 0xffff))
#else
#define DWARF2_ADDR_SIZE ((POINTER_SIZE + BITS_PER_UNIT - 1) / BITS_PER_UNIT)
#endif
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/defaults.h".into(),
            anchor: Anchor::once(
                "p08c59-pointer-size-units",
                r##"#ifndef POINTER_SIZE_UNITS
#define POINTER_SIZE_UNITS ((POINTER_SIZE + BITS_PER_UNIT - 1) / BITS_PER_UNIT)
#endif
"##,
            ),
            operation: Operation::Replace(r##"#ifndef POINTER_SIZE_UNITS
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
/* The division hides the flipped operand's range from
   -Wsign-compare; mask the result as the scalars are.  */
#define POINTER_SIZE_UNITS \
  ((int) ((((POINTER_SIZE + BITS_PER_UNIT - 1) / BITS_PER_UNIT)) & 0xffff))
#else
#define POINTER_SIZE_UNITS ((POINTER_SIZE + BITS_PER_UNIT - 1) / BITS_PER_UNIT)
#endif
#endif
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/optabs.cc".into(),
            anchor: Anchor::once(
                "p08c59-optabs-superword",
                r##"      else if (shift_mask == BITS_PER_WORD - 1)
"##,
            ),
            operation: Operation::Replace(r##"      else if (shift_mask == (unsigned HOST_WIDE_INT) (BITS_PER_WORD - 1))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/optabs.cc".into(),
            anchor: Anchor::once(
                "p08c59-optabs-variable",
                r##"  if (!CONSTANT_P (op1) && shift_mask == BITS_PER_WORD - 1)
"##,
            ),
            operation: Operation::Replace(r##"  if (!CONSTANT_P (op1)
      && shift_mask == (unsigned HOST_WIDE_INT) (BITS_PER_WORD - 1))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/optabs.cc".into(),
            anchor: Anchor::once(
                "p08c59-optabs-doubleword",
                r##"	  || (shift_mask == BITS_PER_WORD - 1
	      && double_shift_mask == BITS_PER_WORD * 2 - 1))
"##,
            ),
            operation: Operation::Replace(r##"	  || (shift_mask == (unsigned HOST_WIDE_INT) (BITS_PER_WORD - 1)
	      && (double_shift_mask
		  == (unsigned HOST_WIDE_INT) (BITS_PER_WORD * 2 - 1))))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/c-family/c-warn.cc".into(),
            anchor: Anchor::once(
                "p08c59-cwarn-int",
                r##"      if (rhs_uhwi < (INT_TYPE_SIZE - 1))
"##,
            ),
            operation: Operation::Replace(r##"      if (rhs_uhwi < (unsigned HOST_WIDE_INT) (INT_TYPE_SIZE - 1))
"##.to_string()),
        },
        Edit::Anchored {
            file: "gcc/c-family/c-warn.cc".into(),
            anchor: Anchor::once(
                "p08c59-cwarn-longlong",
                r##"      else if (rhs_uhwi < (LONG_LONG_TYPE_SIZE - 1))
"##,
            ),
            operation: Operation::Replace(r##"      else if (rhs_uhwi < (unsigned HOST_WIDE_INT) (LONG_LONG_TYPE_SIZE - 1))
"##.to_string()),
        },
    ];

    let selftest_dest = Edit::Anchored {
        file: "gcc/read-rtl-function.cc".into(),
        anchor: Anchor::once(
            "p08c59-selftest-dest",
            r##"  ASSERT_EQ ((LAST_VIRTUAL_REGISTER + 1) + 2, REGNO (insn_1_dest));
"##,
        ),
        operation: Operation::Replace(
            r##"  ASSERT_EQ ((unsigned) ((LAST_VIRTUAL_REGISTER + 1) + 2),
	     REGNO (insn_1_dest));
"##.to_string(),
        ),
    };
    let selftest_src = Edit::Anchored {
        file: "gcc/read-rtl-function.cc".into(),
        anchor: Anchor::once(
            "p08c59-selftest-src",
            r##"  ASSERT_EQ (LAST_VIRTUAL_REGISTER + 1, REGNO (reg));
"##,
        ),
        operation: Operation::Replace(
            r##"  ASSERT_EQ ((unsigned) (LAST_VIRTUAL_REGISTER + 1), REGNO (reg));
"##.to_string(),
        ),
    };
    let mut edits = edits;
    edits.push(selftest_dest);
    edits.push(selftest_src);

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/rtl.h",
                None,
                "Mask the derived virtual register numbers in a \
                 multi-target build.",
            ),
            LogEntry::new(
                "gcc/read-rtl-function.cc",
                Some("test_loading_dump_fragment_1"),
                "Compare the expected register numbers unsigned.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Mask DWARF2_ADDR_SIZE and POINTER_SIZE_UNITS \
                 likewise.",
            ),
            LogEntry::new(
                "gcc/optabs.cc",
                Some("expand_subword_shift"),
                "Compare the shift mask unsigned.",
            ),
            LogEntry::new(
                "gcc/optabs.cc",
                Some("expand_doubleword_shift"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/optabs.cc",
                Some("expand_binop"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/c-family/c-warn.cc",
                Some("check_for_xor_used_as_pow"),
                "Compare the exponent bound unsigned.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/59-sign-compare-sites".into(),
        title: "Finish the -Wsign-compare sweep of the flipped \
                scalars"
            .into(),
        body: vec![
            "The last pass: the virtual register numbers, \
             DWARF2_ADDR_SIZE and POINTER_SIZE_UNITS derive from \
             flipped scalars by arithmetic that hides the masked \
             range, so they are re-masked where they are defined; \
             and the few comparisons that subtract from a flipped \
             scalar before comparing against an unsigned operand \
             cast the bound instead, which is a no-op for a \
             single-target compiler whose bound is a constant."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 60: the .ctors/.dtors output defaults are compiled only
/// when the primary defines the section directives, but a
/// secondary's port code references them on its (unreached)
/// fallback paths and the lto1 link of a bootstrap failed. Compile
/// them whenever the build is multi-target.
fn ctor_section_defaults_commit() -> CommitPlan {
    let dtor_guard = Edit::Anchored {
        file: "gcc/varasm.cc".into(),
        anchor: Anchor::once(
            "p08c60-dtor-guard",
            r##"#ifdef DTORS_SECTION_ASM_OP
void
default_dtor_section_asm_out_destructor (rtx symbol,
"##,
        ),
        operation: Operation::Replace(
            r##"#if defined (DTORS_SECTION_ASM_OP) || ENABLE_MULTI_TARGET
void
default_dtor_section_asm_out_destructor (rtx symbol,
"##.to_string(),
        ),
    };

    let ctor_guard = Edit::Anchored {
        file: "gcc/varasm.cc".into(),
        anchor: Anchor::once(
            "p08c60-ctor-guard",
            r##"#ifdef CTORS_SECTION_ASM_OP
void
default_ctor_section_asm_out_constructor (rtx symbol,
"##,
        ),
        operation: Operation::Replace(
            r##"/* In a multi-target compiler a port may reference these on paths
   its own configuration never reaches; the sections stay null when
   the primary defines no directive.  */
#if defined (CTORS_SECTION_ASM_OP) || ENABLE_MULTI_TARGET
void
default_ctor_section_asm_out_constructor (rtx symbol,
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![dtor_guard, ctor_guard],
        log: vec![
            LogEntry::new(
                "gcc/varasm.cc",
                Some("default_ctor_section_asm_out_constructor"),
                "Compile in a multi-target build regardless of the \
                 primary's section directives.",
            ),
            LogEntry::new(
                "gcc/varasm.cc",
                Some("default_dtor_section_asm_out_destructor"),
                "Likewise.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/60-ctor-section-defaults".into(),
        title: "Compile the .ctors output defaults in a multi-target \
                build"
            .into(),
        body: vec![
            "default_ctor_section_asm_out_constructor and its \
             destructor twin are compiled only when the primary \
             defines the .ctors and .dtors directives, but a \
             secondary's port code may reference them on fallback \
             paths its own configuration never reaches at runtime, \
             and an unoptimized stage keeps the references: the \
             lto1 link of a multi-target bootstrap failed against \
             aarch64's constructor fallback. The definitions are \
             compiled whenever the build is multi-target; the \
             unnamed sections they use stay null when the primary \
             defines no directive, on paths only a port that uses \
             them would take."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 61: hard_reg_set_iter_set bakes the surrounding surface's
/// FIRST_PSEUDO_REGISTER into its body, and an unoptimized build
/// emits every surface's copy out of line as one mergeable symbol:
/// the linker folded the whole compiler onto m68k's 25-register
/// bound and the stage1 register-class setup died. Native surfaces
/// keep a private copy.
fn iterator_comdat_commit() -> CommitPlan {
    let iter_linkage = Edit::Anchored {
        file: "gcc/hard-reg-set.h".into(),
        anchor: Anchor::once(
            "p08c61-iter-linkage",
            r##"inline bool
hard_reg_set_iter_set (hard_reg_set_iterator *iter, unsigned *regno)
"##,
        ),
        operation: Operation::Replace(
            r##"/* In a multi-target compiler this body bakes in the surrounding
   surface's FIRST_PSEUDO_REGISTER, and an unoptimized build emits
   it out of line as a mergeable symbol: each native surface keeps a
   private copy, or the linker folds every context onto one
   arbitrary choice.  */
#if ENABLE_MULTI_TARGET \
    && (defined (IN_TARGET_CODE) || defined (MT_NATIVE_TARGET_SURFACE) \
	|| defined (MT_NATIVE_REGISTER_CONSTANTS))
static inline bool
#else
inline bool
#endif
hard_reg_set_iter_set (hard_reg_set_iterator *iter, unsigned *regno)
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![iter_linkage],
        log: vec![
            LogEntry::new(
                "gcc/hard-reg-set.h",
                Some("hard_reg_set_iter_set"),
                "Give each native surface a private copy in a \
                 multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/61-iterator-comdat".into(),
        title: "Keep the register-set iterator private to each \
                surface"
            .into(),
        body: vec![
            "hard_reg_set_iter_set ends its walk at \
             FIRST_PSEUDO_REGISTER, so its body differs by \
             compilation surface: routed through the active backend \
             in host code, a native constant inside a target's own \
             objects. An optimized build inlines every copy and the \
             difference stays local, but an unoptimized stage emits \
             each copy out of line under one mergeable symbol and \
             the linker keeps whichever it meets first: the stage1 \
             compiler of a bootstrap walked every register set with \
             m68k's twenty-five-register bound, and the first \
             register-class setup failed its consistency check. A \
             native surface's copy is now static, so only the \
             routed host copy is ever shared."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}


/// Commit 62: the argument-cursor handle's checking magic is the
/// address of targetm.calls, which is a renamed per-target table
/// inside a secondary's own objects: the same unoptimized-build
/// symbol folding as the register-set iterator handed the whole
/// compiler one surface's magic. Use one shared anchor instead.
fn cumulative_magic_commit() -> CommitPlan {
    let magic = Edit::Anchored {
        file: "gcc/target.h".into(),
        anchor: Anchor::once(
            "p08c62-magic",
            r##"#ifndef CUMULATIVE_ARGS_MAGIC
#define CUMULATIVE_ARGS_MAGIC ((void *) &targetm.calls)
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#ifndef CUMULATIVE_ARGS_MAGIC
#if ENABLE_MULTI_TARGET
/* Every compilation surface must agree on the handle's magic, and
   targetm is a renamed per-target table inside a secondary's own
   objects; anchor the magic to the one registry every surface
   shares.  */
extern const struct target_backend *const target_backend_registry[];
#define CUMULATIVE_ARGS_MAGIC \
  (const_cast <void *> ((const void *) &target_backend_registry))
#else
#define CUMULATIVE_ARGS_MAGIC ((void *) &targetm.calls)
#endif
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![magic],
        log: vec![
            LogEntry::new(
                "gcc/target.h",
                None,
                "Anchor CUMULATIVE_ARGS_MAGIC to the backend \
                 registry in a multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/62-cursor-magic".into(),
        title: "Share one argument-cursor magic across every surface"
            .into(),
        body: vec![
            "The checking magic of cumulative_args_t is the address \
             of targetm.calls, and targetm names a renamed \
             per-target table inside a secondary's own objects, so \
             the handle helpers' bodies differ by compilation \
             surface. An unoptimized build emits them out of line \
             under one mergeable symbol each — the same folding \
             that broke the register-set iterator — and whichever \
             copy the linker keeps rejects every other surface's \
             handles. The magic is anchored to the backend \
             registry, the one object every surface shares, keeping \
             the stale-handle check while making the helpers \
             identical everywhere."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 63: unify the operand_alternative bitfield layout across
/// compilation surfaces. The register_filters and dependent_filters
/// widths follow NUM_REGISTER_FILTERS, which differs per target
/// (aarch64 defines four SME filters, x86 and m68k none), so the
/// surfaces laid the structure's second word out differently while
/// the -O0 COMDAT folding kept one arbitrary copy of the inline
/// readers — the fourth instance of the class, this time carrying a
/// layout skew no privatization can fix because host passes hand the
/// records to helpers a target's own objects also instantiate. The
/// superset maxima size the fields identically everywhere.
fn register_filter_layout_commit() -> CommitPlan {
    let maxima_values = Edit::Anchored {
        file: "gcc/genmt-maxima.cc".into(),
        anchor: Anchor::once(
            "p08c63-maxima-values",
            r##"  printf ("cumulative_args_size %d\n",
	  (int) sizeof (CUMULATIVE_ARGS));
"##,
        ),
        operation: Operation::Replace(
            r##"  printf ("cumulative_args_size %d\n",
	  (int) sizeof (CUMULATIVE_ARGS));
  printf ("num_register_filters %d\n", NUM_REGISTER_FILTERS);
  printf ("num_dependent_filters %d\n", NUM_DEPENDENT_FILTERS);
"##
            .to_string(),
        ),
    };

    let maxima_merge = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p08c63-maxima-merge",
            "\t\tprintf \"#define MT_MAX_CUMULATIVE_ARGS_SIZE %d\\n\", \\\n\t\t  mt_max[\"cumulative_args_size\"]; \\\n",
        ),
        operation: Operation::Replace(
            concat!(
                "\t\tprintf \"#define MT_MAX_CUMULATIVE_ARGS_SIZE %d\\n\", \\\n",
                "\t\t  mt_max[\"cumulative_args_size\"]; \\\n",
                "\t\tprintf \"#define MT_MAX_REGISTER_FILTERS %d\\n\", \\\n",
                "\t\t  mt_max[\"num_register_filters\"]; \\\n",
                "\t\tprintf \"#define MT_MAX_DEPENDENT_FILTERS %d\\n\", \\\n",
                "\t\t  mt_max[\"num_dependent_filters\"]; \\\n",
            )
            .to_string(),
        ),
    };

    let register_filters_width = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p08c63-register-filters-width",
            r##"     to test whether REGNO is a valid start register for the operand.  */
  unsigned int register_filters : MAX (NUM_REGISTER_FILTERS, 1);
"##,
        ),
        operation: Operation::Replace(
            r##"     to test whether REGNO is a valid start register for the operand.
     Every compilation surface of a multi-target build must lay this
     structure out identically — host passes hand these records to
     inline helpers that a target's own objects also instantiate —
     so the filter widths take the superset maxima there.  */
#if ENABLE_MULTI_TARGET
  unsigned int register_filters : MAX (MT_MAX_REGISTER_FILTERS, 1);
#else
  unsigned int register_filters : MAX (NUM_REGISTER_FILTERS, 1);
#endif
"##
            .to_string(),
        ),
    };

    let dependent_filters_width = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p08c63-dependent-filters-width",
            r##"  unsigned int dependent_filters : MAX (NUM_DEPENDENT_FILTERS, 1);
"##,
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET
  unsigned int dependent_filters : MAX (MT_MAX_DEPENDENT_FILTERS, 1);
#else
  unsigned int dependent_filters : MAX (NUM_DEPENDENT_FILTERS, 1);
#endif
"##
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            maxima_values,
            maxima_merge,
            register_filters_width,
            dependent_filters_width,
        ],
        log: vec![
            LogEntry::new(
                "gcc/genmt-maxima.cc",
                Some("main"),
                "Print the register and dependent filter counts.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                None,
                "Merge MT_MAX_REGISTER_FILTERS and \
                 MT_MAX_DEPENDENT_FILTERS into mt-maxima.h.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                Some("operand_alternative"),
                "Size the filter bitfields by the superset maxima \
                 in a multi-target build.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/63-filter-layout".into(),
        title: "Lay operand_alternative out identically on every \
                surface"
            .into(),
        body: vec![
            "The widths of the register_filters and \
             dependent_filters bitfields follow the target's filter \
             counts, and aarch64 defines four SME register filters \
             where x86 and m68k define none, so the compilation \
             surfaces disagreed on the bit positions of everything \
             behind the fields in the structure's second word. The \
             inline readers are the same mergeable symbols the \
             register-set iterator fell to: an unoptimized build \
             keeps whichever surface's copy the linker meets first, \
             and a copy from a target's objects then reads the \
             host-written earlyclobber and memory_ok bits as a \
             nonzero filter mask, which ira-lives asserts against \
             on a zero-filter host. Privatizing the helpers cannot \
             fix a layout skew — host passes hand the records to \
             helpers a target's objects also instantiate — so the \
             field widths take the superset maxima, making every \
             surface's layout and every folded copy identical. The \
             single-target structure is untouched."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 64: keep the runtime target flip out of target-library
/// builds. libgcc's crtstuff and libgcov compile tm.h with
/// USED_FOR_TARGET defined (via tconfig.h); the flip blocks pulled
/// register-tables.h — whose declarations need the compiler's own
/// HOST_WIDE_INT — into those translation units and routed target
/// macros through compiler-internal runtime objects no target
/// library links. Every defaults.h flip guard takes the canonical
/// USED_FOR_TARGET exclusion; target libraries keep the primary's
/// raw constants, exactly as a single-target build compiles them.
fn target_library_guard_commit() -> CommitPlan {
    let maxima_guard = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c64-maxima-guard",
            r##"#ifndef MAX_HARD_REGISTERS
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE)
"##,
        ),
        operation: Operation::Replace(
            r##"#ifndef MAX_HARD_REGISTERS
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (USED_FOR_TARGET)
"##
            .to_string(),
        ),
    };

    let flip_guard = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c64-flip-guard",
            r##"   MT_NATIVE_REGISTER_CONSTANTS.  */
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
"##,
        ),
        operation: Operation::Replace(
            r##"   MT_NATIVE_REGISTER_CONSTANTS.  Target libraries compile
   tm.h too, under USED_FOR_TARGET; they keep the raw
   constants.  */
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE) \
  && !defined (USED_FOR_TARGET)
"##
            .to_string(),
        ),
    };

    let dwarf_address_guard = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c64-dwarf-address-guard",
            r##"#ifndef DWARF2_ADDR_SIZE
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
"##,
        ),
        operation: Operation::Replace(
            r##"#ifndef DWARF2_ADDR_SIZE
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE) \
  && !defined (USED_FOR_TARGET)
"##
            .to_string(),
        ),
    };

    let pointer_units_guard = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c64-pointer-units-guard",
            r##"#ifndef POINTER_SIZE_UNITS
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
"##,
        ),
        operation: Operation::Replace(
            r##"#ifndef POINTER_SIZE_UNITS
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE) \
  && !defined (USED_FOR_TARGET)
"##
            .to_string(),
        ),
    };

    let stack_alignment_guard = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c64-stack-alignment-guard",
            r##"   would otherwise redefine over it.  */
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE)
"##,
        ),
        operation: Operation::Replace(
            r##"   would otherwise redefine over it.  */
#if ENABLE_MULTI_TARGET && !defined (GENERATOR_FILE) \
  && !defined (IN_TARGET_CODE) \
  && !defined (MT_NATIVE_REGISTER_CONSTANTS) \
  && !defined (MT_NATIVE_TARGET_SURFACE) \
  && !defined (USED_FOR_TARGET)
"##
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            maxima_guard,
            flip_guard,
            dwarf_address_guard,
            pointer_units_guard,
            stack_alignment_guard,
        ],
        log: vec![
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Exclude USED_FOR_TARGET consumers from the \
                 multi-target flips.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/64-target-library-guard".into(),
        title: "Keep the runtime target flip out of target-library \
                builds"
            .into(),
        body: vec![
            "Target libraries compile tm.h with USED_FOR_TARGET \
             defined through tconfig.h, and the multi-target flip \
             blocks pulled register-tables.h — whose declarations \
             need the compiler's own HOST_WIDE_INT — into crtstuff \
             and libgcov while routing target macros through \
             runtime objects only the compiler links. Every flip \
             guard takes the canonical USED_FOR_TARGET exclusion, \
             so a target library sees the primary's raw constants, \
             exactly as a single-target build compiles it."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 65: PIC_OFFSET_TABLE_REGNUM is the fifth pointer register
/// number, and host code asked the primary: init_emit_regs built
/// pic_offset_table_rtx from x86's macro, so an m68k -fPIC compile
/// took register 3 — %d3 — as its GOT base instead of %a5, and final
/// could not recognize the loads built on it. One captured callable,
/// like CONSTANT_ADDRESS_P; the port macros read runtime state
/// (flag_pic, the reload progress, x86's pseudo-PIC predicate), so
/// the capture re-evaluates on every read.
fn pic_offset_table_capture_commit() -> CommitPlan {
    let descriptor_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p08c65-descriptor-field",
            r##"  /* CONSTANT_ADDRESS_P.  */
  bool (*x_constant_address_p) (rtx);
};
"##,
        ),
        operation: Operation::Replace(
            r##"  /* CONSTANT_ADDRESS_P.  */
  bool (*x_constant_address_p) (rtx);

  /* PIC_OFFSET_TABLE_REGNUM.  */
  unsigned int (*x_pic_offset_table_regnum) (void);
};
"##.to_string(),
        ),
    };

    let descriptor_thunk = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c65-descriptor-thunk",
            concat!(
                "/* C++ gives a const object internal linkage unless \
                 it is declared\n",
                "   extern first; the registry must see this \
                 symbol.  */\n",
            ),
        ),
        operation: Operation::InsertBefore(
            r##"/* PIC_OFFSET_TABLE_REGNUM, the register that holds the PIC base.
   A port may define it in terms of runtime state (m68k reads
   flag_pic and the reload progress, x86 asks its pseudo-PIC
   predicate), so the capture re-evaluates the macro on every
   read.  */

static unsigned int
backend_pic_offset_table_regnum (void)
{
  return PIC_OFFSET_TABLE_REGNUM;
}

"##.to_string(),
        ),
    };

    let descriptor_initializer = Edit::Anchored {
        file: "gcc/target-backend-def.cc".into(),
        anchor: Anchor::once(
            "p08c65-descriptor-initializer",
            r##"  backend_constant_address_p,
};
"##,
        ),
        operation: Operation::Replace(
            r##"  backend_constant_address_p,
  backend_pic_offset_table_regnum,
};
"##.to_string(),
        ),
    };

    let registry_boot = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c65-registry-boot",
            r##"bool (*mt_active_constant_address_p) (rtx);
static const int mt_constant_address_boot
  = (mt_active_constant_address_p
     = default_target_backend.x_constant_address_p, 0);
"##,
        ),
        operation: Operation::Replace(
            r##"bool (*mt_active_constant_address_p) (rtx);
static const int mt_constant_address_boot
  = (mt_active_constant_address_p
     = default_target_backend.x_constant_address_p, 0);

unsigned int (*mt_active_pic_offset_table_regnum) (void);
static const int mt_pic_offset_table_boot
  = (mt_active_pic_offset_table_regnum
     = default_target_backend.x_pic_offset_table_regnum, 0);
"##.to_string(),
        ),
    };

    let registry_install = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p08c65-registry-install",
            "  mt_active_constant_address_p = \
             backend->x_constant_address_p;\n",
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_active_constant_address_p = \
                 backend->x_constant_address_p;\n",
                "  mt_active_pic_offset_table_regnum\n",
                "    = backend->x_pic_offset_table_regnum;\n",
            )
            .to_string(),
        ),
    };

    let defaults_flip = Edit::Anchored {
        file: "gcc/defaults.h".into(),
        anchor: Anchor::once(
            "p08c65-defaults-flip",
            r##"#undef NO_FUNCTION_CSE
#define NO_FUNCTION_CSE \
  (mt_active_target_scalars->x_no_function_cse () != 0)
#endif
"##,
        ),
        operation: Operation::Replace(
            r##"#undef NO_FUNCTION_CSE
#define NO_FUNCTION_CSE \
  (mt_active_target_scalars->x_no_function_cse () != 0)
extern unsigned int (*mt_active_pic_offset_table_regnum) (void);
#undef PIC_OFFSET_TABLE_REGNUM
#define PIC_OFFSET_TABLE_REGNUM \
  (mt_active_pic_offset_table_regnum ())
#endif
"##.to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            descriptor_field,
            descriptor_thunk,
            descriptor_initializer,
            registry_boot,
            registry_install,
            defaults_flip,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "New member x_pic_offset_table_regnum.",
            ),
            LogEntry::new(
                "gcc/target-backend-def.cc",
                Some("backend_pic_offset_table_regnum"),
                "New function; capture PIC_OFFSET_TABLE_REGNUM.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_pic_offset_table_regnum"),
                "New pointer; boot it to the primary's capture and \
                 install the active backend's.",
            ),
            LogEntry::new(
                "gcc/defaults.h",
                None,
                "Route PIC_OFFSET_TABLE_REGNUM through the active \
                 capture in multi-target host code.",
            ),
        ],
    };

    CommitPlan {
        slug: "p08-activate/65-pic-offset-table".into(),
        title: "Read PIC_OFFSET_TABLE_REGNUM from the active backend"
            .into(),
        body: vec![
            "PIC_OFFSET_TABLE_REGNUM is the fifth pointer register \
             number, and host code asked the primary: \
             init_emit_regs built pic_offset_table_rtx from x86's \
             macro, so an m68k -fPIC compile took register 3 — %d3, \
             the number x86 gives %ebx — as its GOT base instead of \
             %a5, and final could not recognize the loads built on \
             it. The macro cannot join the captured scalars of the \
             register-tables unit, which reads the target macros \
             without rtl.h, because every port defines it in terms \
             of runtime RTL state: m68k reads flag_pic and the \
             reload progress, x86 asks its pseudo-PIC predicate. It \
             becomes a captured callable of the backend descriptor \
             instead, like CONSTANT_ADDRESS_P before it, routed \
             through a registry-installed pointer that re-evaluates \
             the port's macro on every read."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
