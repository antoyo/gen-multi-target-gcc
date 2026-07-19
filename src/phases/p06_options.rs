//! Phase p06-options: the options machinery, done before p05 at the
//! user's request (it is independent of the superset headers and stays
//! on mechanically verifiable ground).
//!
//! The multi-target design keeps one option list per target: the common
//! and language options (block A, identical order for every target)
//! followed by the target's own options (block B). Common OPT_* enum
//! values thereby stay build-wide constants, but the concatenated table
//! is no longer sorted by name as a whole, which find_opt's binary
//! search relies on. The fix chosen in the plan is a generated
//! permutation: the table indexes in name-sorted order, consulted only
//! in multi-target builds.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Options;

impl Phase for Options {
    fn id(&self) -> &'static str {
        "p06-options"
    }

    fn title(&self) -> &'static str {
        "Options machinery"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![option_name_order_commit()])
    }
}

/// Commit 1: the name-order permutation. optc-gen.awk learns to emit
/// cl_option_name_order (only when the Makefile passes the multi-target
/// flag, so single-target output is byte-identical), and find_opt maps
/// name-sorted positions to table indexes through OPTION_AT_RANK, which
/// is the identity in single-target builds. The option table's
/// back_chain field already holds table indexes, so only the binary
/// search itself, its handoff, and the abbreviation scan track sorted
/// positions. In today's self-mode build the emitted permutation is the
/// identity (the single-target list is fully sorted), which keeps the
/// live code path testable before p07 splits the blocks.
fn option_name_order_commit() -> CommitPlan {
    let makefile_variable = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p06c1-makefile-variable",
            "extra_opt_files=@extra_opt_files@\n",
        ),
        operation: Operation::InsertAfter(
            "multi_target_triples=@multi_target_triples@\n".to_string(),
        ),
    };
    let makefile_recipe = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p06c1-makefile-recipe",
            concat!(
                "\t       -f $(srcdir)/optc-gen.awk \\\n",
                "\t       -v header_name=\"config.h system.h coretypes.h options.h tm.h\" ",
                "< $< > $@\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t       -f $(srcdir)/optc-gen.awk \\\n",
                "\t       -v header_name=\"config.h system.h coretypes.h options.h tm.h\" \\\n",
                "\t       -v multi_target=\"$(multi_target_triples)\" < $< > $@\n",
            )
            .to_string(),
        ),
    };

    let generator_emission = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p06c1-optc-gen-tail",
            "print \"  { NULL, (unsigned short) -1 }\\n};\\n#endif\"\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p06-optc-gen-name-order.awk")
                .to_string(),
        ),
    };

    let declare_order = Edit::Anchored {
        file: "gcc/opts.h".into(),
        anchor: Anchor::once(
            "p06c1-opts-h",
            "extern const unsigned int cl_options_count;\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p06-opts-h-name-order.h").to_string(),
        ),
    };
    let rank_macro = Edit::Anchored {
        file: "gcc/opts-common.cc".into(),
        anchor: Anchor::once(
            "p06c1-rank-macro",
            "#include \"opts-jobserver.h\"\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p06-opts-common-rank-macro.cc")
                .to_string(),
        ),
    };

    let map_binary_search = Edit::Anchored {
        file: "gcc/opts-common.cc".into(),
        anchor: Anchor::once(
            "p06c1-find-opt-bsearch",
            concat!(
                "      md = (mn + mx) / 2;\n",
                "      opt_len = cl_options[md].opt_len;\n",
                "      comp = strncmp (input, cl_options[md].opt_text + 1, opt_len);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      md = (mn + mx) / 2;\n",
                "      opt_len = cl_options[OPTION_AT_RANK (md)].opt_len;\n",
                "      comp = strncmp (input, cl_options[OPTION_AT_RANK (md)].opt_text + 1,\n",
                "\t\t      opt_len);\n",
            )
            .to_string(),
        ),
    };
    let map_handoff = Edit::Anchored {
        file: "gcc/opts-common.cc".into(),
        anchor: Anchor::once("p06c1-find-opt-handoff", "  mn_orig = mn;\n"),
        operation: Operation::Replace(
            concat!(
                "  mn_orig = mn;\n",
                "  /* MN is a name-sorted position so far; the back chain walked\n",
                "     below holds table indexes.  MN_ORIG stays a position for the\n",
                "     abbreviation scan.  */\n",
                "  mn = OPTION_AT_RANK (mn);\n",
            )
            .to_string(),
        ),
    };
    let map_abbreviation_scan = Edit::Anchored {
        file: "gcc/opts-common.cc".into(),
        anchor: Anchor::once(
            "p06c1-find-opt-abbreviation",
            concat!(
                "      size_t mnc = mn_orig + 1;\n",
                "      size_t cmp_len = strlen (input);\n",
                "      while (mnc < cl_options_count\n",
                "\t     && strncmp (input, cl_options[mnc].opt_text + 1, cmp_len) == 0)\n",
                "\t{\n",
                "\t  /* Option matching this abbreviation.  OK if it is the first\n",
                "\t     match and that does not take a joined argument, or the\n",
                "\t     second match, taking a joined argument and with only '='\n",
                "\t     added to the first match; otherwise considered\n",
                "\t     ambiguous.  */\n",
                "\t  if (mnc == mn_orig + 1\n",
                "\t      && !(cl_options[mnc].flags & CL_JOINED))\n",
                "\t    match_wrong_lang = mnc;\n",
                "\t  else if (mnc == mn_orig + 2\n",
                "\t\t   && match_wrong_lang == mn_orig + 1\n",
                "\t\t   && (cl_options[mnc].flags & CL_JOINED)\n",
                "\t\t   && (cl_options[mnc].opt_len\n",
                "\t\t       == cl_options[mn_orig + 1].opt_len + 1)\n",
                "\t\t   && strncmp (cl_options[mnc].opt_text + 1,\n",
                "\t\t\t       cl_options[mn_orig + 1].opt_text + 1,\n",
                "\t\t\t       cl_options[mn_orig + 1].opt_len) == 0)\n",
                "\t    ; /* OK, as long as there are no more matches.  */\n",
                "\t  else\n",
                "\t    return OPT_SPECIAL_unknown;\n",
                "\t  mnc++;\n",
                "\t}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      size_t mnc = mn_orig + 1;\n",
                "      size_t cmp_len = strlen (input);\n",
                "      while (mnc < cl_options_count\n",
                "\t     && strncmp (input,\n",
                "\t\t\t cl_options[OPTION_AT_RANK (mnc)].opt_text + 1,\n",
                "\t\t\t cmp_len) == 0)\n",
                "\t{\n",
                "\t  const struct cl_option *candidate\n",
                "\t    = &cl_options[OPTION_AT_RANK (mnc)];\n",
                "\t  const struct cl_option *first_candidate\n",
                "\t    = &cl_options[OPTION_AT_RANK (mn_orig + 1)];\n",
                "\t  /* Option matching this abbreviation.  OK if it is the first\n",
                "\t     match and that does not take a joined argument, or the\n",
                "\t     second match, taking a joined argument and with only '='\n",
                "\t     added to the first match; otherwise considered\n",
                "\t     ambiguous.  */\n",
                "\t  if (mnc == mn_orig + 1\n",
                "\t      && !(candidate->flags & CL_JOINED))\n",
                "\t    match_wrong_lang = OPTION_AT_RANK (mnc);\n",
                "\t  else if (mnc == mn_orig + 2\n",
                "\t\t   && match_wrong_lang == OPTION_AT_RANK (mn_orig + 1)\n",
                "\t\t   && (candidate->flags & CL_JOINED)\n",
                "\t\t   && (candidate->opt_len == first_candidate->opt_len + 1)\n",
                "\t\t   && strncmp (candidate->opt_text + 1,\n",
                "\t\t\t       first_candidate->opt_text + 1,\n",
                "\t\t\t       first_candidate->opt_len) == 0)\n",
                "\t    ; /* OK, as long as there are no more matches.  */\n",
                "\t  else\n",
                "\t    return OPT_SPECIAL_unknown;\n",
                "\t  mnc++;\n",
                "\t}\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            makefile_variable,
            makefile_recipe,
            generator_emission,
            declare_order,
            rank_macro,
            map_binary_search,
            map_handoff,
            map_abbreviation_scan,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("multi_target_triples"),
                "New substituted variable.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("options.cc"),
                "Pass -v multi_target to the generator.",
            ),
            LogEntry::new(
                "gcc/optc-gen.awk",
                None,
                "Emit cl_option_name_order for multi-target builds.",
            ),
            LogEntry::new("gcc/opts.h", Some("cl_option_name_order"), "Declare."),
            LogEntry::new("gcc/opts-common.cc", Some("OPTION_AT_RANK"), "New macro."),
            LogEntry::new(
                "gcc/opts-common.cc",
                Some("find_opt"),
                "Track name-sorted positions through it.",
            ),
        ],
    };

    CommitPlan {
        slug: "p06-options/01-option-name-order".into(),
        title: "Route find_opt's binary search through a name-order table".into(),
        body: vec![
            "A multi-target build keeps one option list per target: the \
             common and language options in an order identical for every \
             target, followed by the target's own options. Common OPT_* \
             values thereby stay build-wide constants, but the \
             concatenated table is no longer sorted by name as a whole, \
             which find_opt's binary search relies on. optc-gen.awk \
             therefore learns to emit cl_option_name_order — the table \
             indexes in name-sorted order — and find_opt maps sorted \
             positions to table indexes through it. The table's \
             back_chain field already holds table indexes, so only the \
             search itself, its handoff, and the abbreviation scan \
             change; OPTION_AT_RANK is the identity in single-target \
             builds and the generator emits nothing there, keeping \
             options.cc byte-identical. In a multi-target build of a \
             single target the emitted permutation is the identity, \
             exercising the live path before the blocks split."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
    }
}
