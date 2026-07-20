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
        Ok(vec![
            option_name_order_commit(),
            target_option_block_commit(),
            block_boundary_commit(),
        ])
    }
}

/// Commit 3: record the block boundary and group the option state by
/// block. The gathered list gains a BeginTargetOptions marker record
/// between the two blocks; opt-read.awk records the boundary from it;
/// opth-gen.awk and optc-gen.awk emit the struct gcc_options members —
/// and the positionally matching global_options_init initializers — in
/// two block passes, so every member of the common block sits at an
/// offset independent of the target; and options.h defines
/// N_COMMON_OPTS. Without the marker the split indexes default to the
/// whole range, the second pass is empty, and the output is
/// byte-identical, which is the single-target case.
fn block_boundary_commit() -> CommitPlan {
    let emit_marker = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p06c3-makefile-marker",
            concat!(
                "\t    $(patsubst %, %.urls, $(lang_opt_files)) > tmp-optionlist; \\\n",
                "\t  $(AWK) -f $(srcdir)/opt-gather.awk $(extra_opt_files) \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t    $(patsubst %, %.urls, $(lang_opt_files)) > tmp-optionlist; \\\n",
                "\t  echo \"BeginTargetOptions\" >> tmp-optionlist; \\\n",
                "\t  $(AWK) -f $(srcdir)/opt-gather.awk $(extra_opt_files) \\\n",
            )
            .to_string(),
        ),
    };

    let initialize_flag = Edit::Anchored {
        file: "gcc/opt-read.awk".into(),
        anchor: Anchor::once("p06c3-read-begin", "\tn_enums = 0\n"),
        operation: Operation::InsertAfter("\thave_target_block = 0\n".to_string()),
    };
    let read_marker = Edit::Anchored {
        file: "gcc/opt-read.awk".into(),
        anchor: Anchor::once(
            "p06c3-read-marker",
            concat!(
                "\t\telse {\n",
                "\t\t\tname = opt_args(\"Mask\", $1)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t\telse if ($1 == \"BeginTargetOptions\") {\n",
                "\t\t\t# A multi-target build gathers the target's .opt\n",
                "\t\t\t# files as their own block; every record below\n",
                "\t\t\t# comes from them.\n",
                "\t\t\tn_first_target_var = n_extra_vars\n",
                "\t\t\tn_first_target_opt = n_opts\n",
                "\t\t\thave_target_block = 1\n",
                "\t\t}\n",
                "\t\telse {\n",
                "\t\t\tname = opt_args(\"Mask\", $1)\n",
            )
            .to_string(),
        ),
    };

    let group_struct_members = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p06c3-opth-members",
            include_str!("../../templates/gcc/snippets/p06-opth-gen-members-needle.awk"),
        ),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p06-opth-gen-block-groups.awk")
                .to_string(),
        ),
    };
    let group_initializers = Edit::Anchored {
        file: "gcc/optc-gen.awk".into(),
        anchor: Anchor::once(
            "p06c3-optc-initializers",
            include_str!("../../templates/gcc/snippets/p06-optc-gen-init-needle.awk"),
        ),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p06-optc-gen-block-groups.awk")
                .to_string(),
        ),
    };

    let capture_common_count = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p06c3-opth-enum-capture",
            concat!(
                "enum_value = 0\n",
                "for (i = 0; i < n_opts; i++) {\n",
                "\t# Combine the flags of identical switches.  Switches\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "enum_value = 0\n",
                "n_common_opts = \"\"\n",
                "for (i = 0; i < n_opts; i++) {\n",
                "\tif (have_target_block && n_common_opts == \"\" \\\n",
                "\t    && i >= n_first_target_opt)\n",
                "\t\tn_common_opts = enum_value\n",
                "\t# Combine the flags of identical switches.  Switches\n",
            )
            .to_string(),
        ),
    };
    let define_common_count = Edit::Anchored {
        file: "gcc/opth-gen.awk".into(),
        anchor: Anchor::once(
            "p06c3-opth-enum-tail",
            concat!(
                "print \"  OPT_SPECIAL_input_file\"\n",
                "print \"};\"\n",
                "print \"\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "print \"  OPT_SPECIAL_input_file\"\n",
                "print \"};\"\n",
                "print \"\"\n",
                "if (have_target_block) {\n",
                "\tif (n_common_opts == \"\")\n",
                "\t\tn_common_opts = enum_value\n",
                "\tprint \"/* Options from this index on belong to the \" \\\n",
                "\t      \"target block.  */\"\n",
                "\tprint \"#define N_COMMON_OPTS \" n_common_opts\n",
                "\tprint \"\"\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            emit_marker,
            initialize_flag,
            read_marker,
            group_struct_members,
            group_initializers,
            capture_common_count,
            define_common_count,
        ],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                Some("s-options"),
                "Emit the BeginTargetOptions marker between the two gather \
                 runs.",
            ),
            LogEntry::new(
                "gcc/opt-read.awk",
                None,
                "Record the target block boundary from the marker.",
            ),
            LogEntry::new(
                "gcc/opth-gen.awk",
                None,
                "Group the struct gcc_options members by option block; \
                 define N_COMMON_OPTS for multi-target builds.",
            ),
            LogEntry::new(
                "gcc/optc-gen.awk",
                None,
                "Group the global_options_init initializers to match.",
            ),
        ],
    };

    CommitPlan {
        slug: "p06-options/03-block-boundary".into(),
        title: "Group the option state by block and record the boundary".into(),
        body: vec![
            "The multi-target gathered option list gains a \
             BeginTargetOptions marker record between the common block \
             and the target block, and the generators start using the \
             boundary: opth-gen.awk emits the struct gcc_options members \
             in two block passes, so every member of the common block \
             sits at an offset independent of the target — the invariant \
             the per-target option tables will rely on — and optc-gen.awk \
             emits the positionally matching global_options_init \
             initializers in the same two passes, kept in sync by \
             construction. options.h additionally defines N_COMMON_OPTS, \
             the number of option table rows in the common block. \
             Without the marker the split indexes default to the whole \
             range, the second pass is empty, and the generated output \
             is byte-identical: single-target builds are unchanged."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
    }
}

/// Commit 2: the block split itself. In multi-target builds the
/// optionlist is gathered in two runs — the common and language files,
/// then the target's files — so the option rows, enum values and tables
/// follow the block order: common OPT_* enum values become independent
/// of the target, and find_opt runs through a now nontrivial
/// cl_option_name_order. No generator changes: commit 1's permutation
/// absorbs the ordering, URL records ride in the same gather stage as
/// their .opt files (they merge by sort adjacency), and the per-class
/// --help listings keep their order because each block is sorted and no
/// help class spans the blocks. Cross-block duplicate option names
/// would defeat the adjacent-duplicate merge; the prototype targets
/// have none (checked: only the Enum/EnumValue/Variable directive
/// keywords appear on both sides, and directives are order-independent
/// records, not options).
///
/// What this commit does NOT deliver (verified in the self-mode build):
/// a block-clean struct gcc_options. opth-gen.awk emits Variable-record
/// members ahead of all option variables, so a target's Variable
/// members still land inside the common member run. Grouping the
/// struct by block needs the generator to know the boundary — that is
/// the next commit, which introduces the marker record.
fn target_option_block_commit() -> CommitPlan {
    let split_gather = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p06c2-makefile-gather",
            concat!(
                "\tLC_ALL=C ; export LC_ALL ; \\\n",
                "\t$(AWK) -f $(srcdir)/opt-gather.awk $(ALL_OPT_FILES) ",
                "$(ALL_OPT_URL_FILES) > tmp-optionlist\n",
            ),
        ),
        operation: Operation::Replace(
            include_str!("../../templates/gcc/snippets/p06-makefile-split-gather.txt")
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![split_gather],
        log: vec![LogEntry::new(
            "gcc/Makefile.in",
            Some("s-options"),
            "In multi-target builds, gather the target options as their \
             own block.",
        )],
    };

    CommitPlan {
        slug: "p06-options/02-target-option-block".into(),
        title: "Gather the target options as their own block in multi-target builds"
            .into(),
        body: vec![
            "A multi-target build keeps the common and language options in \
             a block whose content and order are identical for every \
             target, followed by the target's own block. Gathering the two \
             groups separately produces exactly that list, and the \
             generated rows and enum values follow: common OPT_* values \
             no longer depend on the target, and find_opt's binary search \
             runs through a now nontrivial cl_option_name_order. URL \
             records ride in the same gather stage as their .opt files, \
             since they merge with their options by sort adjacency; for \
             the same reason an option name must not appear in both a \
             target and a common .opt file, which holds for the in-tree \
             ports converted so far. The per-class --help listings keep \
             their order: each block is sorted by name, and no help class \
             spans the blocks. Single-target builds keep the single \
             gather run and are unchanged. Two pieces intentionally wait \
             for the follow-up that records the block boundary as a \
             marker record: grouping the struct gcc_options members by \
             block (opth-gen.awk emits Variable-record members ahead of \
             all option variables, so a target's Variable members still \
             land among the common members), and the N_COMMON_OPTS \
             sentinel for the per-target table machinery."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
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
