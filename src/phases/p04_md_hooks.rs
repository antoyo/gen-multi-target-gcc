//! Phase p04-md-hooks: retire raw HAVE_*/gen_*/CODE_FOR_* pattern
//! references in core.
//!
//! Core objects reach md pattern knowledge through the HAVE_* macros of
//! insn-flags.h, which tm.h includes into every host translation unit.
//! The multi-target core tm.h will not carry insn-flags.h, so each such
//! reference either becomes an optab query (the optab tables encode the
//! same pattern-existence-and-condition fact and already route through
//! the backend descriptor) or the pattern joins target-insns.def and the
//! reference becomes targetm.have_* / targetm.gen_*.
//!
//! Deliberately deferred sites, each because a faithful conversion needs
//! machinery from a later phase:
//! - HAVE_conditional_move, HAVE_peephole, HAVE_peephole2: genconfig
//!   summary flags with no per-pattern equivalent; they join the
//!   descriptor as generated booleans with the p07 build machinery.
//! - default_have_speculation_safe_value and gen_blockage: genflags'
//!   HAVE_* distinguishes "pattern absent" from "condition false", and
//!   targetm.have_* cannot; the blockage fallback in emit-rtl.cc would
//!   additionally collide with the generated gen_blockage symbol.
//! - mode_has_fma in c-cppbuiltin.cc: mentions KFmode under #ifdef, a
//!   per-target mode name, which needs the p05 superset mode enum.
//! - cpp_atomic_builtins in c-cppbuiltin.cc: the predefines register from
//!   lang_hooks.init, which runs before lang_dependent_init_target calls
//!   init_optabs, so the optab tables are still empty there (verified:
//!   converting it silently dropped __GCC_HAVE_SYNC_COMPARE_AND_SWAP_*).
//!   The raw HAVE_ conditions are the only correct source at that point
//!   in a single-target build; multi-target activation initializes the
//!   active target's optabs before front-end init, so this converts with
//!   the p08 activation work.
//! - The HAVE_cpymem*/HAVE_setmem* unions in defaults.h shape the
//!   MOVE_RATIO default inside the per-target macro context; they go
//!   through the p05 macro shims with MOVE_RATIO itself.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct MdHooks;

impl Phase for MdHooks {
    fn id(&self) -> &'static str {
        "p04-md-hooks"
    }

    fn title(&self) -> &'static str {
        "Retire raw pattern references in core"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            compare_and_swap_queries_commit(),
            nop_target_insn_commit(),
            special_attribute_flags_commit(),
        ])
    }
}

/// Commit 3: the HAVE_ATTR_* flags of the special attributes (length,
/// enabled, preferred_for_size, preferred_for_speed). genattr emits them
/// as constant 0/1 macros meant to be tested with `if', and final.cc and
/// recog.cc do exactly that, so they route like the entry points: bool
/// descriptor fields behind macro redefinitions in insn-attr-ops.h, with
/// zero use-site churn. The two exceptions are recog.cc's pass gates,
/// which test HAVE_ATTR_length in #if — a descriptor-reading macro
/// evaluates as 0 there, silently disabling the pass in multi-target
/// builds — so those convert to runtime tests first (the constant folds
/// identically in single-target builds). STACK_REGS stays a preprocessor
/// test in the same gates: it is a type-shaping tm.h macro that belongs
/// to the p05 superset work. dwarf2out.cc's `#ifdef HAVE_ATTR_length'
/// stays untouched: it deliberately probes whether some header dragged
/// insn-attr.h in, and converting it would enable a branch that is dead
/// on targets where the header never arrives.
fn special_attribute_flags_commit() -> CommitPlan {
    let add_flags = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once("p04c3-backend-h-flags", "struct insn_attr_ops\n{\n"),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p04-backend-h-attr-flags.h")
                .to_string(),
        ),
    };

    let extend_comment = Edit::Anchored {
        file: "gcc/insn-attr-ops.h".into(),
        anchor: Anchor::once(
            "p04c3-attr-ops-comment",
            "   definitions are simply dropped here.  */\n",
        ),
        operation: Operation::Replace(
            concat!(
                "   definitions are simply dropped here.  The constant\n",
                "   HAVE_ATTR_* flags of the special attributes are likewise\n",
                "   captured by the descriptor.  */\n",
            )
            .to_string(),
        ),
    };
    let add_undefines = Edit::Anchored {
        file: "gcc/insn-attr-ops.h".into(),
        anchor: Anchor::once("p04c3-attr-ops-undefs", "#undef insn_default_length\n"),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p04-attr-ops-flag-undefs.h")
                .to_string(),
        ),
    };
    let add_defines = Edit::Anchored {
        file: "gcc/insn-attr-ops.h".into(),
        anchor: Anchor::once(
            "p04c3-attr-ops-defines",
            concat!(
                "#define insn_default_length \\\n",
                "  (this_target_backend->attr_ops.x_insn_default_length)\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p04-attr-ops-flag-defines.h")
                .to_string(),
        ),
    };

    let convert_split_before_regstack = Edit::Anchored {
        file: "gcc/recog.cc".into(),
        anchor: Anchor::once(
            "p04c3-recog-split-before-regstack",
            concat!(
                "#if HAVE_ATTR_length && defined (STACK_REGS)\n",
                "  /* If flow2 creates new instructions which need splitting\n",
                "     and scheduling after reload is not done, they might not be\n",
                "     split until final which doesn't allow splitting\n",
                "     if HAVE_ATTR_length.  Selective scheduling can result in\n",
                "     further instructions that need splitting.  */\n",
                "#ifdef INSN_SCHEDULING\n",
                "  return !enable_split_before_sched2 () || flag_selective_scheduling2;\n",
                "#else\n",
                "  return !enable_split_before_sched2 ();\n",
                "#endif\n",
                "#else\n",
                "  return false;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifdef STACK_REGS\n",
                "  if (!HAVE_ATTR_length)\n",
                "    return false;\n",
                "  /* If flow2 creates new instructions which need splitting\n",
                "     and scheduling after reload is not done, they might not be\n",
                "     split until final which doesn't allow splitting\n",
                "     if HAVE_ATTR_length.  Selective scheduling can result in\n",
                "     further instructions that need splitting.  */\n",
                "#ifdef INSN_SCHEDULING\n",
                "  return !enable_split_before_sched2 () || flag_selective_scheduling2;\n",
                "#else\n",
                "  return !enable_split_before_sched2 ();\n",
                "#endif\n",
                "#else\n",
                "  return false;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };
    let convert_split_for_shorten_branches = Edit::Anchored {
        file: "gcc/recog.cc".into(),
        anchor: Anchor::once(
            "p04c3-recog-split-for-shorten",
            concat!(
                "#if HAVE_ATTR_length && !defined (STACK_REGS)\n",
                "      return true;\n",
                "#else\n",
                "      return false;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifdef STACK_REGS\n",
                "      return false;\n",
                "#else\n",
                "      return HAVE_ATTR_length;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let initialize_flags = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p04c3-registry-init",
            "  {\n    insn_default_length,\n",
        ),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p04-registry-init-attr-flags.cc")
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            add_flags,
            extend_comment,
            add_undefines,
            add_defines,
            convert_split_before_regstack,
            convert_split_for_shorten_branches,
            initialize_flags,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("insn_attr_ops"),
                "Add the have_attr_length, have_attr_enabled, \
                 have_attr_preferred_for_size and \
                 have_attr_preferred_for_speed flags.",
            ),
            LogEntry::new(
                "gcc/insn-attr-ops.h",
                None,
                "Route the HAVE_ATTR_* flags of the special attributes \
                 through the descriptor.",
            ),
            LogEntry::new(
                "gcc/recog.cc",
                Some("pass_split_before_regstack::gate"),
                "Test HAVE_ATTR_length at run time.",
            ),
            LogEntry::new(
                "gcc/recog.cc",
                Some("pass_split_for_shorten_branches::gate"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize the special attribute flags.",
            ),
        ],
    };

    CommitPlan {
        slug: "p04-md-hooks/03-special-attribute-flags".into(),
        title: "Route the special insn attribute flags through the descriptor"
            .into(),
        body: vec![
            "HAVE_ATTR_length, HAVE_ATTR_enabled and the two \
             HAVE_ATTR_preferred_for_* macros are genattr's constant 0/1 \
             flags for the special attributes, meant to be tested with \
             `if' rather than `#ifdef'; final.cc and recog.cc consume \
             them at run time. They become bool fields of the \
             descriptor's insn_attr_ops block, routed by insn-attr-ops.h \
             macro redefinitions with no change at the use sites. The \
             exception is recog.cc's two pass gates, which tested \
             HAVE_ATTR_length in #if: a descriptor-reading macro \
             evaluates as 0 in a preprocessor condition, which would \
             silently disable pass_split_for_shorten_branches in \
             multi-target builds, so the gates convert to runtime tests \
             first — in single-target builds the constant folds to \
             exactly the old behavior for every combination of \
             HAVE_ATTR_length and STACK_REGS. STACK_REGS itself stays a \
             preprocessor condition there. dwarf2out.cc's `#ifdef \
             HAVE_ATTR_length' is deliberately untouched: it probes \
             whether some header happened to bring insn-attr.h in, and a \
             conversion would enable a branch that today is dead on \
             targets where the header never arrives.",
        ]
        .into_iter()
        .map(str::to_string)
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 2: `nop' joins target-insns.def and the three raw core calls of
/// gen_nop convert to targetm.gen_nop. The pattern is universal — md.texi
/// says it "should always be defined", and core already references
/// gen_nop unconditionally, so a port without it would not link today.
/// targetm.gen_nop returns the made insn (insnify wraps the bare
/// pattern), which both emit_insn_after_noloc and the make_insn_raw site
/// accept directly. This is the last raw generator call in core whose
/// pattern can join target-insns.def faithfully; the scan's remaining
/// sites are listed in the module deferral notes plus gen_movxf in
/// reg-stack.cc (compiled only under STACK_REGS, an x87-specific core
/// context that the superset-header phase has to sort out).
fn nop_target_insn_commit() -> CommitPlan {
    let add_pattern = Edit::Anchored {
        file: "gcc/target-insns.def".into(),
        anchor: Anchor::once(
            "p04c2-target-insns-def",
            "DEF_TARGET_INSN (nonlocal_goto_receiver, (void))\n",
        ),
        operation: Operation::InsertAfter("DEF_TARGET_INSN (nop, (void))\n".to_string()),
    };

    let convert_unique_locus = Edit::Anchored {
        file: "gcc/cfgrtl.cc".into(),
        anchor: Anchor::once(
            "p04c2-cfgrtl-unique-locus",
            "  BB_END (a) = emit_insn_after_noloc (gen_nop (), BB_END (a), a);\n",
        ),
        operation: Operation::Replace(
            "  BB_END (a) = emit_insn_after_noloc (targetm.gen_nop (), BB_END (a), a);\n"
                .to_string(),
        ),
    };
    let convert_reorder_chain = Edit::Anchored {
        file: "gcc/cfgrtl.cc".into(),
        anchor: Anchor::once(
            "p04c2-cfgrtl-reorder-chain",
            concat!(
                "\t\tBB_END (nb) = emit_insn_after_noloc (gen_nop (), BB_END (nb),\n",
                "\t\t\t\t\t\t\t nb);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t\tBB_END (nb) = emit_insn_after_noloc (targetm.gen_nop (),\n",
                "\t\t\t\t\t\t     BB_END (nb), nb);\n",
            )
            .to_string(),
        ),
    };
    let convert_patchable_entry = Edit::Anchored {
        file: "gcc/targhooks.cc".into(),
        anchor: Anchor::once(
            "p04c2-targhooks-patchable",
            "  rtx_insn *my_nop = make_insn_raw (gen_nop ());\n",
        ),
        operation: Operation::Replace(
            "  rtx_insn *my_nop = targetm.gen_nop ();\n".to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            add_pattern,
            convert_unique_locus,
            convert_reorder_chain,
            convert_patchable_entry,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-insns.def",
                Some("nop"),
                "New targetm instruction pattern.",
            ),
            LogEntry::new(
                "gcc/cfgrtl.cc",
                Some("emit_nop_for_unique_locus_between"),
                "Use targetm.gen_nop.",
            ),
            LogEntry::new("gcc/cfgrtl.cc", Some("fixup_reorder_chain"), "Likewise."),
            LogEntry::new(
                "gcc/targhooks.cc",
                Some("default_print_patchable_function_entry"),
                "Use targetm.gen_nop instead of wrapping gen_nop by hand.",
            ),
        ],
    };

    CommitPlan {
        slug: "p04-md-hooks/02-nop-target-insn".into(),
        title: "Add nop to target-insns.def".into(),
        body: vec![
            "The three remaining raw gen_nop calls in core convert to \
             targetm.gen_nop. nop is universal — md.texi says the pattern \
             \"should always be defined\", and core references gen_nop \
             unconditionally, so a port lacking it would not link today — \
             which makes targetm.have_nop trivially true everywhere and \
             the conversion faithful. targetm.gen_nop returns the made \
             insn rather than the bare pattern: emit_insn_after_noloc \
             accepts a pre-made insn, and \
             default_print_patchable_function_entry wanted exactly that \
             insn, so its make_insn_raw wrapper drops out. With this, \
             core's remaining references to generated pattern symbols are \
             the documented deferrals (blockage, speculation_barrier, the \
             genconfig summary flags, and the STACK_REGS-only gen_movxf \
             in reg-stack.cc).",
        ]
        .into_iter()
        .map(str::to_string)
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec!["insn-target-def.h", "target-hooks-def.h"],
        style_allowances: vec![],
    }
}

/// Commit 1: the compare-and-swap presence test in tree_profiling, which
/// tests HAVE_{sync,atomic}_compare_and_swap{si,di} with #ifndef
/// fallbacks. can_compare_and_swap_p (mode, false) computes exactly the
/// same value (init_all_optabs evaluates the same pattern conditions
/// that genflags bakes into HAVE_*, and an absent pattern yields
/// CODE_FOR_nothing), the tables are live long before any IPA pass runs
/// (init_optabs is called from lang_dependent_init_target during
/// compiler startup), and the query routes through the backend
/// descriptor. The same idiom in cpp_atomic_builtins must NOT convert:
/// see the deferral note above.
fn compare_and_swap_queries_commit() -> CommitPlan {
    // optabs-query.h expects enum insn_code to be in scope (its first
    // include is the generated insn-opinit.h, which uses it undeclared),
    // so insn-codes.h must accompany it in these rtl-free files.
    let profile_include = Edit::Anchored {
        file: "gcc/tree-profile.cc".into(),
        anchor: Anchor::once("p04c1-profile-include", "#include \"target.h\"\n"),
        operation: Operation::InsertAfter(
            "#include \"insn-codes.h\"\n#include \"optabs-query.h\"\n".to_string(),
        ),
    };
    let profile_drop_fallbacks = Edit::Anchored {
        file: "gcc/tree-profile.cc".into(),
        anchor: Anchor::once(
            "p04c1-profile-fallbacks",
            "#ifndef HAVE_sync_compare_and_swapsi\n\
             #define HAVE_sync_compare_and_swapsi 0\n\
             #endif\n\
             #ifndef HAVE_atomic_compare_and_swapsi\n\
             #define HAVE_atomic_compare_and_swapsi 0\n\
             #endif\n\
             \n\
             #ifndef HAVE_sync_compare_and_swapdi\n\
             #define HAVE_sync_compare_and_swapdi 0\n\
             #endif\n\
             #ifndef HAVE_atomic_compare_and_swapdi\n\
             #define HAVE_atomic_compare_and_swapdi 0\n\
             #endif\n\
             \n",
        ),
        operation: Operation::Delete,
    };
    let profile_query = Edit::Anchored {
        file: "gcc/tree-profile.cc".into(),
        anchor: Anchor::once(
            "p04c1-profile-query",
            concat!(
                "  bool have_atomic_4\n",
                "    = HAVE_sync_compare_and_swapsi || HAVE_atomic_compare_and_swapsi;\n",
                "  bool have_atomic_8\n",
                "    = HAVE_sync_compare_and_swapdi || HAVE_atomic_compare_and_swapdi;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  bool have_atomic_4 = can_compare_and_swap_p (SImode, false);\n",
                "  bool have_atomic_8 = can_compare_and_swap_p (DImode, false);\n",
            )
            .to_string(),
        ),
    };

    let edits = vec![profile_include, profile_drop_fallbacks, profile_query];

    let transform = Transform {
        edits,
        log: vec![
            LogEntry::new(
                "gcc/tree-profile.cc",
                None,
                "Include insn-codes.h and optabs-query.h; drop the \
                 compare-and-swap fallback defines.",
            ),
            LogEntry::new(
                "gcc/tree-profile.cc",
                Some("tree_profiling"),
                "Use can_compare_and_swap_p.",
            ),
        ],
    };

    CommitPlan {
        slug: "p04-md-hooks/01-compare-and-swap-queries".into(),
        title: "Query the optabs for compare-and-swap presence in tree-profile"
            .into(),
        body: vec![
            "tree_profiling tests whether the target has a compare-and-swap \
             pattern for the gcov counter modes through the raw \
             HAVE_{sync,atomic}_compare_and_swap{si,di} macros of \
             insn-flags.h, with #ifndef fallbacks for ports lacking the \
             patterns. can_compare_and_swap_p (mode, false) computes \
             exactly the same value — init_all_optabs evaluates the same \
             pattern conditions that genflags bakes into HAVE_*, an absent \
             pattern yields CODE_FOR_nothing, and the tables are \
             initialized from lang_dependent_init_target long before any \
             IPA pass runs — and the optab tables route through the \
             backend descriptor, so the site becomes multi-target-correct \
             with no new mechanism. The identical idiom in \
             cpp_atomic_builtins deliberately stays raw: the predefines \
             register from lang_hooks.init, before init_optabs, where the \
             optab tables are still empty."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
