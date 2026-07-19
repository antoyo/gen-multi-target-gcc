//! Phase p03-accessors: route core consumers of generated tables through
//! the backend descriptor.
//!
//! Commit 1 covers insn_data: the descriptor gains an insn_data field, and
//! recog.h redefines the identifier for core translation units of
//! multi-target builds so every existing use addresses the active target's
//! table — with zero churn at the use sites and zero cost when disabled
//! (the macro is only defined under ENABLE_MULTI_TARGET). Target code
//! (IN_TARGET_CODE) and the generated definition itself keep the underlying
//! array in scope.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Accessors;

impl Phase for Accessors {
    fn id(&self) -> &'static str {
        "p03-accessors"
    }

    fn title(&self) -> &'static str {
        "Core consumers through the backend descriptor"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            insn_data_commit(),
            recognizer_entry_points_commit(),
            optab_entry_points_commit(),
        ])
    }
}

/// Commit 2: the generated recognizer entry points — recog, insn_extract,
/// split_insns and peephole2_insns — become descriptor function pointers,
/// reached through target_backend_* inline accessors with the few core call
/// sites converted explicitly. An object-like macro is not usable here:
/// `recog` is an overloaded C++ name (rtl-ssa declares its own), and
/// `peephole` is not even emitted for ports without define_peephole
/// patterns, so it stays direct until the HAVE_*-gate phase.
fn recognizer_entry_points_commit() -> CommitPlan {
    let add_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03c2-backend-h-fields",
            "  const struct insn_data_d *insn_data;\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-backend-h-recog-fields.h")
                .to_string(),
        ),
    };

    let add_accessors = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p03c2-recog-h-accessors",
            "extern rtx_insn *peephole2_insns (rtx, rtx_insn *, int *);\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-recog-accessors.h").to_string(),
        ),
    };

    // Explicit call-site conversions in core (ports keep direct calls).
    let mut edits = vec![add_fields, add_accessors];
    let mut convert = |id: &'static str, file: &str, needle: &str, count: usize| {
        let replacement = needle.replacen("recog (", "target_backend_recog (", 1);
        let replacement = if replacement == needle {
            needle
                .replacen("insn_extract (", "target_backend_insn_extract (", 1)
                .replacen("split_insns (", "target_backend_split_insns (", 1)
                .replacen("peephole2_insns (", "target_backend_peephole2_insns (", 1)
        } else {
            replacement
        };
        let anchor = if count == 1 {
            Anchor::once(id, needle)
        } else {
            Anchor::all(id, needle, count)
        };
        edits.push(Edit::Anchored {
            file: file.into(),
            anchor,
            operation: Operation::Replace(replacement),
        });
    };

    convert(
        "p03c2-recog-memoized",
        "gcc/recog.h",
        "    INSN_CODE (insn) = recog (PATTERN (insn), insn, 0);\n",
        1,
    );
    convert(
        "p03c2-recog-cc",
        "gcc/recog.cc",
        "  int icode = recog (pat, insn,\n",
        1,
    );
    convert(
        "p03c2-lra-eliminations",
        "gcc/lra-eliminations.cc",
        "      int icode = recog (PATTERN (insn), insn, 0);\n",
        1,
    );
    convert(
        "p03c2-reload1",
        "gcc/reload1.cc",
        "\t  int new_icode = recog (PATTERN (insn), insn, 0);\n",
        1,
    );
    convert(
        "p03c2-gcse-568",
        "gcc/gcse.cc",
        "\tif (recog (PATTERN (insn), insn, NULL) >= 0)\n",
        1,
    );
    convert(
        "p03c2-gcse-934",
        "gcc/gcse.cc",
        "  icode = recog (PATTERN (test_insn), test_insn, &num_clobbers);\n",
        1,
    );
    convert(
        "p03c2-expr-pair",
        "gcc/expr.cc",
        "\t    if (recog (pat, insn, &num_clobbers) >= 0)\n",
        4,
    );
    convert(
        "p03c2-combine-pair",
        "gcc/combine.cc",
        "  insn_code_number = recog (pat, insn, &num_clobbers_to_add);\n",
        2,
    );
    convert(
        "p03c2-lra-extract-pair",
        "gcc/lra.cc",
        "      insn_extract (insn);\n",
        2,
    );
    convert(
        "p03c2-recog-cc-extract",
        "gcc/recog.cc",
        "      insn_extract (insn);\n",
        1,
    );
    convert(
        "p03c2-emit-rtl-split",
        "gcc/emit-rtl.cc",
        "  seq = split_insns (pat, trial);\n",
        1,
    );
    convert(
        "p03c2-combine-split",
        "gcc/combine.cc",
        "  ret = split_insns (pattern, insn);\n",
        1,
    );

    // Renaming pushes this line past 80 columns; rewrap it.
    edits.push(Edit::Anchored {
        file: "gcc/expr.cc".into(),
        anchor: Anchor::once(
            "p03c2-expr-4639",
            "\t  if (! lra_in_progress || recog (PATTERN (ret), ret, 0) >= 0)\n",
        ),
        operation: Operation::Replace(
            "\t  if (! lra_in_progress\n\
             \t      || target_backend_recog (PATTERN (ret), ret, 0) >= 0)\n"
                .to_string(),
        ),
    });

    // Likewise rewrapped, aligning under the opening parenthesis.
    edits.push(Edit::Anchored {
        file: "gcc/recog.cc".into(),
        anchor: Anchor::once(
            "p03c2-recog-cc-peephole2",
            "\t  attempt = peephole2_insns (PATTERN (head), head, &match_len);\n",
        ),
        operation: Operation::Replace(
            "\t  attempt = target_backend_peephole2_insns (PATTERN (head), head,\n\
             \t\t\t\t\t\t     &match_len);\n"
                .to_string(),
        ),
    });

    let initialize_fields = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p03c2-registry-init",
            "  &targetm,\n  insn_data\n};\n",
        ),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p03-registry-init-recog.cc").to_string(),
        ),
    };
    edits.push(initialize_fields);

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the recog, insn_extract, split_insns and peephole2_insns \
                 fields.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                Some("target_backend_recog"),
                "New inline accessor; likewise target_backend_insn_extract, \
                 target_backend_split_insns and target_backend_peephole2_insns.",
            ),
            LogEntry::new(
                "gcc/recog.h",
                Some("recog_memoized"),
                "Call target_backend_recog.",
            ),
            LogEntry::new(
                "gcc/recog.cc",
                Some("insn_invalid_p"),
                "Call target_backend_recog.",
            ),
            LogEntry::new(
                "gcc/recog.cc",
                Some("extract_insn"),
                "Call target_backend_insn_extract.",
            ),
            LogEntry::new(
                "gcc/recog.cc",
                Some("peephole2_optimize"),
                "Call target_backend_peephole2_insns.",
            ),
            LogEntry::new(
                "gcc/combine.cc",
                Some("recog_for_combine_1"),
                "Call target_backend_recog.",
            ),
            LogEntry::new(
                "gcc/combine.cc",
                Some("combine_split_insns"),
                "Call target_backend_split_insns.",
            ),
            LogEntry::new(
                "gcc/emit-rtl.cc",
                Some("try_split"),
                "Call target_backend_split_insns.",
            ),
            LogEntry::new(
                "gcc/expr.cc",
                Some("init_expr_target"),
                "Call target_backend_recog.",
            ),
            LogEntry::new("gcc/expr.cc", Some("emit_move_insn_1"), "Likewise."),
            LogEntry::new(
                "gcc/gcse.cc",
                Some("compute_can_copy"),
                "Call target_backend_recog.",
            ),
            LogEntry::new(
                "gcc/gcse.cc",
                Some("can_assign_to_reg_without_clobbers_p"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/lra.cc",
                Some("lra_set_insn_recog_data"),
                "Call target_backend_insn_extract.",
            ),
            LogEntry::new(
                "gcc/lra.cc",
                Some("lra_update_insn_recog_data"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/lra-eliminations.cc",
                Some("process_insn_for_elimination"),
                "Call target_backend_recog.",
            ),
            LogEntry::new(
                "gcc/reload1.cc",
                Some("eliminate_regs_in_insn"),
                "Call target_backend_recog.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize the recognizer fields.",
            ),
        ],
    };

    CommitPlan {
        slug: "p03-accessors/02-recognizer-entry-points".into(),
        title: "Route the generated recognizer entry points through the descriptor"
            .into(),
        body: vec![
            "recog, insn_extract, split_insns and peephole2_insns become \
             function-pointer fields of the backend descriptor, called \
             through target_backend_* inline accessors; the core call sites \
             convert explicitly (ports keep calling the generated functions \
             directly). An object-like macro in the insn_data style is not \
             usable here: recog is an overloaded C++ name (rtl-ssa declares \
             its own recog), and identifier rewriting would corrupt those \
             declarations. peephole stays direct for now: ports without \
             define_peephole patterns do not emit it, so it can only join \
             the descriptor together with the HAVE_*-gate rework. \
             Single-target builds inline the accessors to the direct calls."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}


/// Commit 3: the generated optab entry points. init_all_optabs and
/// raw_optab_handler become descriptor fields behind target_backend_*
/// accessors in optabs-query.h (the hot optab_handler/convert_optab_handler
/// inlines route through them). swap_optab_enable is deferred: its `optab`
/// parameter is the per-target generated enum, which the descriptor can
/// only carry once the superset headers land.
fn optab_entry_points_commit() -> CommitPlan {
    let include_codes = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03c3-backend-h-include",
            "#define GCC_TARGET_BACKEND_H\n",
        ),
        operation: Operation::InsertAfter("\n#include \"insn-codes.h\"\n".to_string()),
    };
    let forward_declare = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once("p03c3-backend-h-forward", "struct insn_data_d;\n"),
        operation: Operation::InsertAfter("struct target_optabs;\n".to_string()),
    };
    let add_fields = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03c3-backend-h-fields",
            "  rtx_insn *(*peephole2_insns) (rtx, rtx_insn *, int *);\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-backend-h-optab-fields.h")
                .to_string(),
        ),
    };

    let add_accessors = Edit::Anchored {
        file: "gcc/optabs-query.h".into(),
        anchor: Anchor::once("p03c3-query-h-accessors", "#include \"target.h\"\n"),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-optab-accessors.h").to_string(),
        ),
    };
    let route_handlers = Edit::Anchored {
        file: "gcc/optabs-query.h".into(),
        anchor: Anchor::all(
            "p03c3-query-h-handlers",
            "  return raw_optab_handler (scode);\n",
            2,
        ),
        operation: Operation::Replace(
            "  return target_backend_raw_optab_handler (scode);\n".to_string(),
        ),
    };
    let route_init_libfuncs = Edit::Anchored {
        file: "gcc/optabs-libfuncs.cc".into(),
        anchor: Anchor::once(
            "p03c3-libfuncs-init",
            "  init_all_optabs (this_fn_optabs);\n",
        ),
        operation: Operation::Replace(
            "  target_backend_init_all_optabs (this_fn_optabs);\n".to_string(),
        ),
    };
    let route_init_tree = Edit::Anchored {
        file: "gcc/optabs-tree.cc".into(),
        anchor: Anchor::once(
            "p03c3-tree-init",
            "  init_all_optabs (tmp_optabs);\n",
        ),
        operation: Operation::Replace(
            "  target_backend_init_all_optabs (tmp_optabs);\n".to_string(),
        ),
    };

    let include_optabs = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03c3-registry-include", "#include \"recog.h\"\n"),
        operation: Operation::InsertAfter(
            "#include \"memmodel.h\"\n#include \"optabs.h\"\n".to_string(),
        ),
    };
    let initialize_fields = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p03c3-registry-init",
            "  peephole2_insns\n};\n",
        ),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p03-registry-init-optabs.cc")
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            include_codes,
            forward_declare,
            add_fields,
            route_handlers,
            add_accessors,
            route_init_libfuncs,
            route_init_tree,
            include_optabs,
            initialize_fields,
        ],
        log: vec![
            LogEntry::new("gcc/target-backend.h", None, "Include insn-codes.h."),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_optabs"),
                "Forward-declare.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the init_all_optabs and raw_optab_handler fields.",
            ),
            LogEntry::new("gcc/optabs-query.h", None, "Include target-backend.h."),
            LogEntry::new(
                "gcc/optabs-query.h",
                Some("target_backend_raw_optab_handler"),
                "New inline accessor; likewise target_backend_init_all_optabs.",
            ),
            LogEntry::new(
                "gcc/optabs-query.h",
                Some("optab_handler"),
                "Call target_backend_raw_optab_handler.",
            ),
            LogEntry::new(
                "gcc/optabs-query.h",
                Some("convert_optab_handler"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/optabs-libfuncs.cc",
                Some("init_optabs"),
                "Call target_backend_init_all_optabs.",
            ),
            LogEntry::new(
                "gcc/optabs-tree.cc",
                Some("init_tree_optimization_optabs"),
                "Likewise.",
            ),
            LogEntry::new("gcc/target-registry.cc", None, "Include memmodel.h and optabs.h."),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize the optab fields.",
            ),
        ],
    };

    CommitPlan {
        slug: "p03-accessors/03-optab-entry-points".into(),
        title: "Route the generated optab entry points through the descriptor".into(),
        body: vec![
            "init_all_optabs and raw_optab_handler become descriptor fields \
             reached through target_backend_* inline accessors in \
             optabs-query.h; the optab_handler and convert_optab_handler \
             inlines route through them, so every optab query addresses the \
             active target's generated tables. The generated \
             raw_optab_handler keeps consulting this_fn_optabs internally — \
             per-function optab enablement is orthogonal to which target's \
             tables are live. swap_optab_enable stays direct for now: its \
             optab parameter is the per-target generated enum, which the \
             descriptor can only carry once the superset headers land. \
             Single-target builds inline the accessors to direct calls."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}

fn insn_data_commit() -> CommitPlan {
    // Forward declaration next to the existing one.
    let forward_declare = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once("p03-backend-h-forward", "struct gcc_target;\n"),
        operation: Operation::InsertAfter("struct insn_data_d;\n".to_string()),
    };

    // The descriptor field, after the hook vector.
    let add_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03-backend-h-field",
            "  /* The backend's target hook vector.  */\n  struct gcc_target *target_vector;\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-backend-h-insn-data.h").to_string(),
        ),
    };

    // recog.h: make the descriptor types visible, then route core uses.
    let include_backend = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once("p03-recog-h-include", "#define GCC_RECOG_H\n"),
        operation: Operation::InsertAfter("\n#include \"target-backend.h\"\n".to_string()),
    };
    let route_core_uses = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p03-recog-h-extern",
            "extern const struct insn_data_d insn_data[];\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-recog-h-insn-data-macro.h")
                .to_string(),
        ),
    };

    // The registry captures the underlying table into the descriptor.
    let add_includes = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p03-registry-includes",
            "#include \"coretypes.h\"\n#include \"target.h\"\n",
        ),
        operation: Operation::Replace(
            "#include \"coretypes.h\"\n\
             #include \"backend.h\"\n\
             #include \"rtl.h\"\n\
             #include \"insn-config.h\"\n\
             #include \"recog.h\"\n\
             #include \"target.h\"\n"
                .to_string(),
        ),
    };
    let undefine = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03-registry-undef", "#include \"target-registry.h\"\n"),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-registry-undef.cc").to_string(),
        ),
    };
    let initialize_field = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03-registry-init", "  &targetm\n};\n"),
        operation: Operation::Replace("  &targetm,\n  insn_data\n};\n".to_string()),
    };

    let transform = Transform {
        edits: vec![
            forward_declare,
            add_field,
            include_backend,
            route_core_uses,
            add_includes,
            undefine,
            initialize_field,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("insn_data_d"),
                "Forward-declare.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the insn_data field.",
            ),
            LogEntry::new("gcc/recog.h", None, "Include target-backend.h."),
            LogEntry::new(
                "gcc/recog.h",
                Some("insn_data"),
                "In multi-target builds, route core references through \
                 this_target_backend.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                None,
                "Include backend.h, rtl.h, insn-config.h and recog.h.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("insn_data"),
                "Undefine: the registry captures the underlying table.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize the insn_data field.",
            ),
        ],
    };

    CommitPlan {
        slug: "p03-accessors/01-insn-data".into(),
        title: "Route core insn_data references through the backend descriptor".into(),
        body: vec![
            "In multi-target builds, core translation units see insn_data as \
             this_target_backend->insn_data, so every existing use addresses \
             the active target's generated table without any change at the \
             use sites. Target code (IN_TARGET_CODE, including the generated \
             insn-output.cc that defines the array) and the registry keep the \
             underlying symbol in scope. Single-target builds are unchanged: \
             the macro is only defined under ENABLE_MULTI_TARGET."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}
