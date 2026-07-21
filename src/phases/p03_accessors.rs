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
            insn_attr_entry_points_commit(),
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
             Single-target builds inline the accessors to the direct calls. The descriptor fields carry an x_ prefix, like the insn_attr_ops \
             fields: insn-opinit.h renames these names in multi-target \
             builds and reaches many consumers through optabs.h."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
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
            "#ifndef GENERATOR_FILE\n",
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
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 4: the insn attribute and DFA scheduler entry points that
/// insn-attr.h declares. They route as object-like macros over an
/// insn_attr_ops block of the descriptor (the insn_data pattern, not the
/// accessor pattern): insn-attr.h itself defines several of the names as
/// stub macros when an attribute is missing, and final.cc passes
/// insn_default_length / insn_min_length around as function pointer
/// values, both of which macros handle and call-shaped accessors do not.
/// The macros live in a new insn-attr-ops.h that the core consumers
/// include in place of insn-attr.h, so their visibility is opt-in per
/// file (the analyzer's unrelated state_transition never sees them).
fn insn_attr_entry_points_commit() -> CommitPlan {
    let new_routing_header = Edit::NewFile {
        path: "gcc/insn-attr-ops.h".into(),
        contents: include_str!("../../templates/gcc/insn-attr-ops.h").to_string(),
    };

    let add_struct = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03c4-backend-h-struct",
            "/* Everything the compiler needs in order to address one built-in\n",
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p03-backend-h-attr-ops-struct.h")
                .to_string(),
        ),
    };
    let add_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03c4-backend-h-field",
            "  enum insn_code (*x_raw_optab_handler) (unsigned);\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-backend-h-attr-ops-field.h")
                .to_string(),
        ),
    };

    let include_attr = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03c4-registry-include", "#include \"recog.h\"\n"),
        operation: Operation::InsertAfter("#include \"insn-attr.h\"\n".to_string()),
    };
    let initialize_fields = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03c4-registry-init", "  raw_optab_handler\n};\n"),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p03-registry-init-attr-ops.cc")
                .to_string(),
        ),
    };

    let mut edits = vec![
        new_routing_header,
        add_struct,
        add_field,
        include_attr,
        initialize_fields,
    ];

    // The consumers swap their insn-attr.h include for the routing header;
    // no use site changes spelling.
    for (id, file) in [
        ("p03c4-include-final", "gcc/final.cc"),
        ("p03c4-include-reorg", "gcc/reorg.cc"),
        ("p03c4-include-recog", "gcc/recog.cc"),
        ("p03c4-include-haifa", "gcc/haifa-sched.cc"),
        ("p03c4-include-sched-rgn", "gcc/sched-rgn.cc"),
        ("p03c4-include-modulo", "gcc/modulo-sched.cc"),
        ("p03c4-include-sel-sched", "gcc/sel-sched.cc"),
        ("p03c4-include-sel-sched-ir", "gcc/sel-sched-ir.cc"),
    ] {
        edits.push(Edit::Anchored {
            file: file.into(),
            anchor: Anchor::once(id, "#include \"insn-attr.h\"\n"),
            operation: Operation::Replace("#include \"insn-attr-ops.h\"\n".to_string()),
        });
    }
    edits.push(Edit::Anchored {
        file: "gcc/cfgexpand.cc".into(),
        anchor: Anchor::once(
            "p03c4-include-cfgexpand",
            "#include \"insn-attr.h\" /* For INSN_SCHEDULING.  */\n",
        ),
        operation: Operation::Replace(
            "#include \"insn-attr-ops.h\" /* For INSN_SCHEDULING.  */\n".to_string(),
        ),
    });
    edits.push(Edit::Anchored {
        file: "gcc/run-rtl-passes.cc".into(),
        anchor: Anchor::once(
            "p03c4-include-run-rtl-passes",
            "#include \"insn-attr.h\" /* for init_sched_attrs.  */\n",
        ),
        operation: Operation::Replace(
            "#include \"insn-attr-ops.h\" /* for init_sched_attrs.  */\n".to_string(),
        ),
    });

    let mark_sched_attrs = Edit::Anchored {
        file: "gcc/genattr.cc".into(),
        anchor: Anchor::once(
            "p03c4-genattr-marker",
            concat!(
                "\t  printf (\"extern void init_sched_attrs ",
                "(void);\\n\\n\");\n",
            ),
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\t  printf (\"#define HAVE_INIT_SCHED_ATTRS ",
                "1\\n\\n\");\n",
            )
            .to_string(),
        ),
    };

    edits.push(mark_sched_attrs);

    let add_bool_attr_wrappers = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p03c4-registry-wrappers",
            concat!(
                "/* The descriptor of the configured target.  Its hook ",
                "vector is the\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/snippets/p03-attr-bool-wrappers.cc"
            )
            .to_string(),
        ),
    };
    edits.push(add_bool_attr_wrappers);

    let swap_note = "Include insn-attr-ops.h in place of insn-attr.h.";
    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("insn_attr_ops"),
                "New.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the attr_ops field.",
            ),
            LogEntry::new("gcc/insn-attr-ops.h", None, "New file."),
            LogEntry::new(
                "gcc/genattr.cc",
                Some("main"),
                "Define HAVE_INIT_SCHED_ATTRS alongside the \
                 init_sched_attrs declaration.",
            ),
            LogEntry::new("gcc/cfgexpand.cc", None, swap_note),
            LogEntry::new("gcc/final.cc", None, swap_note),
            LogEntry::new("gcc/haifa-sched.cc", None, swap_note),
            LogEntry::new("gcc/modulo-sched.cc", None, swap_note),
            LogEntry::new("gcc/recog.cc", None, swap_note),
            LogEntry::new("gcc/reorg.cc", None, swap_note),
            LogEntry::new("gcc/run-rtl-passes.cc", None, swap_note),
            LogEntry::new("gcc/sched-rgn.cc", None, swap_note),
            LogEntry::new("gcc/sel-sched.cc", None, swap_note),
            LogEntry::new("gcc/sel-sched-ir.cc", None, swap_note),
            LogEntry::new("gcc/target-registry.cc", None, "Include insn-attr.h."),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("get_attr_enabled_int"),
                "New wrapper; likewise get_attr_preferred_for_size_int \
                 and get_attr_preferred_for_speed_int.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize the insn attribute entry points.",
            ),
        ],
    };

    CommitPlan {
        slug: "p03-accessors/04-insn-attr-entry-points".into(),
        title: "Route the generated insn attribute entry points through the descriptor"
            .into(),
        body: vec![
            "The entry points that insn-attr.h declares — insn lengths, the \
             enabled and preferred_for_* attributes, delay slot descriptions \
             and the DFA pipeline hazard recognizer — become an \
             insn_attr_ops block inside the backend descriptor. The routing \
             follows the insn_data pattern rather than the accessor pattern: \
             insn-attr.h itself defines several of these names as stub \
             macros when the target lacks the corresponding attribute, and \
             final.cc passes insn_default_length and insn_min_length around \
             as function pointer values, so a new insn-attr-ops.h redefines \
             the names as object-like macros over the descriptor and the \
             core consumers include it in place of insn-attr.h, leaving \
             every use site unchanged. The descriptor fields carry an x_ \
             prefix, as in target-globals: translation units that include \
             both insn-attr.h and the descriptor — the generated \
             insn-output.cc through recog.h, on a target whose insn-attr.h \
             defines the stub macros — would otherwise see the field names \
             rewritten by those very macros. The macros are opt-in per file, and \
             none of the names has another meaning among the includers (the \
             analyzer's state_transition never sees this header). The DFA \
             block of the descriptor is null for targets without insn \
             reservations, whose scheduler consumers compile away under \
             INSN_SCHEDULING. Targets with reservations but no tune \
             attribute expose init_sched_attrs as a stub macro and \
             insn_default_latency as a plain function, so those two \
             descriptor entries exist only under the new \
             HAVE_INIT_SCHED_ATTRS marker genattr emits, with the \
             activation phase supplying the wrapper for the rest; and \
             the enabled and preferred_for_* entries exist only under \
             their HAVE_ATTR_ constants — the stubs take a plain rtx, \
             and core tests the flags before calling, while the live \
             entries go through int-returning wrappers, because the \
             attributes return target-specific enum types on some \
             ports. \
             Single-target builds define no macros and are \
             unchanged.".to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec!["insn-attr.h"],
        style_allowances: vec![],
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
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
