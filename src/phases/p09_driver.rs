// Phase p09: driver dispatch. The driver learns --target=, validates
// it against the enabled targets, and routes the selection to cc1;
// later commits capture per-target specs, locate cross tools, and
// expose -print-multi-targets.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Driver;

impl Phase for Driver {
    fn id(&self) -> &'static str {
        "p09-driver"
    }

    fn title(&self) -> &'static str {
        "Driver dispatch"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![target_option_commit(), print_multi_targets_commit()])
    }
}

/// Commit 1: the driver accepts --target=<triple>. The option is
/// consumed before spec processing, validated against the enabled
/// targets, pointed at by the machine name (so -dumpmachine and the
/// prefixed tool searches follow the selection), and routed to cc1 by
/// prepending -fmulti-target= to cc1_spec — %1 carries it into cc1
/// and cc1plus through both the compile and preprocess specs.
fn target_option_commit() -> CommitPlan {
    let makefile_triples = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p09c1-makefile-triples",
            concat!(
                "CFLAGS-gcc.o += $(DRIVER_DEFINES) \
                 -DBASEVER=$(BASEVER_s)\n",
                "gcc.o: $(BASEVER)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "CFLAGS-gcc.o += $(DRIVER_DEFINES) \
                 -DBASEVER=$(BASEVER_s)\n",
                "ifneq ($(multi_target_tags),)\n",
                "# The driver validates --target= against the enabled \
                 targets.\n",
                "CFLAGS-gcc.o += \\\n",
                "  -DMT_SECONDARY_TARGET_TRIPLES=\
\"\\\"$(multi_target_triples)\\\"\"\n",
                "endif\n",
                "gcc.o: $(BASEVER)\n",
            )
            .to_string(),
        ),
    };

    let handler = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c1-handler",
            "/* driver::main is implemented as a series of driver:: \
             method calls.  */\n",
        ),
        operation: Operation::InsertBefore(
            r##"#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
/* The target selected with --target=, or null for the primary.  */
static const char *mt_selected_target;

/* Consume any --target= among OPTIONS, validate the selection
   against the targets this compiler is configured for, point the
   machine name at it and route the choice to cc1.  The last
   selection wins, as repeated options conventionally do.  */

static void
mt_handle_target_option (struct cl_decoded_option *options,
			 unsigned int *count)
{
  unsigned int in, out = 1;
  for (in = 1; in < *count; in++)
    {
      if (options[in].opt_index == OPT_SPECIAL_unknown
	  && options[in].arg != NULL
	  && startswith (options[in].arg, "--target="))
	{
	  mt_selected_target
	    = options[in].arg + strlen ("--target=");
	  continue;
	}
      options[out++] = options[in];
    }
  *count = out;

  if (mt_selected_target == NULL)
    return;

  bool known
    = strcmp (mt_selected_target, DEFAULT_TARGET_MACHINE) == 0;
  const size_t length = strlen (mt_selected_target);
  const char *cursor = MT_SECONDARY_TARGET_TRIPLES;
  while (!known && *cursor != '\0')
    {
      const char *end = strchr (cursor, ' ');
      size_t span
	= end != NULL ? (size_t) (end - cursor) : strlen (cursor);
      known = (span == length
	       && strncmp (cursor, mt_selected_target, span) == 0);
      cursor = end != NULL ? end + 1 : cursor + span;
    }
  if (!known)
    fatal_error (input_location,
		 "unknown target %qs; this compiler supports %s %s",
		 mt_selected_target, DEFAULT_TARGET_MACHINE,
		 MT_SECONDARY_TARGET_TRIPLES);

  spec_machine = mt_selected_target;
}

/* Route the --target= selection to cc1 by prepending
   -fmulti-target= to the cc1 spec.  This runs after the specs are
   set up, so it composes with a specs file's own cc1 spec instead
   of being replaced by it.  */

static void
mt_route_target_to_cc1 (void)
{
  if (mt_selected_target == NULL)
    return;
  cc1_spec = concat ("-fmulti-target=", mt_selected_target, " ",
		     cc1_spec, NULL);
}
#endif

"##
            .to_string(),
        ),
    };

    let call_site = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c1-call-site",
            concat!(
                "  global_initializations ();\n",
                "  build_multilib_strings ();\n",
                "  set_up_specs ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  global_initializations ();\n",
                "  build_multilib_strings ();\n",
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  mt_handle_target_option (decoded_options, \
                 &decoded_options_count);\n",
                "#endif\n",
                "  set_up_specs ();\n",
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  mt_route_target_to_cc1 ();\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let option_defaults = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c1-option-defaults",
            concat!(
                "  /* Process any configure-time defaults specified for the command line\n",
                "     options, via OPTION_DEFAULT_SPECS.  */\n",
                "  for (i = 0; i < ARRAY_SIZE (option_default_specs); i++)\n",
                "    do_option_spec (option_default_specs[i].name,\n",
                "\t\t    option_default_specs[i].spec);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* Process any configure-time defaults specified for the command line\n",
                "     options, via OPTION_DEFAULT_SPECS.  */\n",
                "#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  /* The primary's configured option defaults must not reach another\n",
                "     target's cc1; a target's own defaults arrive with its captured\n",
                "     specs.  */\n",
                "  if (mt_selected_target == NULL\n",
                "      || strcmp (mt_selected_target, DEFAULT_TARGET_MACHINE) == 0)\n",
                "#endif\n",
                "    for (i = 0; i < ARRAY_SIZE (option_default_specs); i++)\n",
                "      do_option_spec (option_default_specs[i].name,\n",
                "\t\t      option_default_specs[i].spec);\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![makefile_triples, handler, call_site,
                    option_defaults],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                None,
                "Pass the enabled target list to the driver in \
                 multi-target builds.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_selected_target, mt_handle_target_option, \
                      mt_route_target_to_cc1"),
                "New.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::main"),
                "Call them around setting up specs.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::set_up_specs"),
                "Keep the primary's option defaults away from a \
                 selected secondary.",
            ),
        ],
    };

    CommitPlan {
        slug: "p09-driver/1-target-option".into(),
        title: "Driver: select the compilation target with --target="
            .into(),
        body: vec![
            "A multi-target driver accepts --target=<triple>, an \
             option no driver configuration has claimed since the \
             removal of the long-obsolete -b. The selection is \
             consumed before spec processing: it is validated \
             against the configured targets — an unknown triple's \
             error lists them — the machine name follows it, so \
             -dumpmachine answers the selection and the prefixed \
             tool searches look under the selected triple, and \
             cc1_spec gains -fmulti-target=<triple>, which %1 \
             carries into cc1 and cc1plus through both the compile \
             and preprocess specs — prepended after the specs are \
             set up, so a specs file's own cc1 spec composes with \
             the selection instead of replacing it. The primary's \
             configured option defaults (OPTION_DEFAULT_SPECS) stay \
             with the primary: another target's cc1 must not \
             receive them, and a target's own defaults arrive with \
             its captured specs. The last --target= wins, as \
             repeated options conventionally do. A single-target \
             driver is unchanged and keeps rejecting the option."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 2: -print-multi-targets lists the primary and every enabled
/// secondary, one triple per line — the introspection surface the
/// testsuite's effective-target checks and build scripts key on. It
/// rides the same consumption pass as --target=, so a single-target
/// driver keeps rejecting it.
fn print_multi_targets_commit() -> CommitPlan {
    let consume = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c2-consume",
            concat!(
                "      if (options[in].opt_index == OPT_SPECIAL_unknown\n",
                "\t  && options[in].arg != NULL\n",
                "\t  && startswith (options[in].arg, \"--target=\"))\n",
                "\t{\n",
                "\t  mt_selected_target\n",
                "\t    = options[in].arg + strlen (\"--target=\");\n",
                "\t  continue;\n",
                "\t}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      if (options[in].opt_index == OPT_SPECIAL_unknown\n",
                "\t  && options[in].arg != NULL\n",
                "\t  && startswith (options[in].arg, \"--target=\"))\n",
                "\t{\n",
                "\t  mt_selected_target\n",
                "\t    = options[in].arg + strlen (\"--target=\");\n",
                "\t  continue;\n",
                "\t}\n",
                "      if (options[in].opt_index == OPT_SPECIAL_unknown\n",
                "\t  && options[in].arg != NULL\n",
                "\t  && strcmp (options[in].arg, \"-print-multi-targets\") == 0)\n",
                "\t{\n",
                "\t  /* One triple per line, primary first: the stable\n",
                "\t     introspection surface for the testsuite and build\n",
                "\t     scripts.  */\n",
                "\t  printf (\"%s\\n\", DEFAULT_TARGET_MACHINE);\n",
                "\t  const char *mt_list = MT_SECONDARY_TARGET_TRIPLES;\n",
                "\t  while (*mt_list != '\\0')\n",
                "\t    {\n",
                "\t      const char *mt_end = strchr (mt_list, ' ');\n",
                "\t      size_t mt_span = mt_end != NULL\n",
                "\t\t? (size_t) (mt_end - mt_list) : strlen (mt_list);\n",
                "\t      printf (\"%.*s\\n\", (int) mt_span, mt_list);\n",
                "\t      mt_list = mt_end != NULL\n",
                "\t\t? mt_end + 1 : mt_list + mt_span;\n",
                "\t    }\n",
                "\t  exit (0);\n",
                "\t}\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![consume],
        log: vec![
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_handle_target_option"),
                "Handle -print-multi-targets.",
            ),
        ],
    };

    CommitPlan {
        slug: "p09-driver/2-print-multi-targets".into(),
        title: "Driver: list the enabled targets with \
                -print-multi-targets"
            .into(),
        body: vec![
            "The multi-target driver answers -print-multi-targets \
             with the primary and every enabled secondary, one \
             triple per line and the primary first — the stable \
             introspection surface the testsuite's effective-target \
             checks and build scripts key on, matching the \
             -print-multi-lib family in spirit. The option rides \
             the same early consumption pass as --target=, so a \
             single-target driver keeps rejecting it."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
