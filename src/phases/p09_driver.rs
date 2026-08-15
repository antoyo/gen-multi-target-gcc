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

    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            target_option_commit(),
            print_multi_targets_commit(),
            driver_specs_commit(),
            foreign_option_text_commit(),
            cross_tool_commit(config),
            testsuite_commit(),
        ])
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

/* Consume any --target= among OPTIONS and point the machine name
   at the selection.  The last selection wins, as repeated options
   conventionally do.  Validation waits until the driver's own
   diagnostics are configured.  */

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

  if (mt_selected_target != NULL)
    spec_machine = mt_selected_target;
}

/* Diagnose an unknown --target= selection.  This runs right after
   the specs are set up — after process_command has configured the
   driver's own diagnostics, so the error obeys the diagnostic
   options — and before the selection is used any further.  */

static void
mt_validate_target_selection (void)
{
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
                "  mt_validate_target_selection ();\n",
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

    let finalize_reset = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c1-finalize-reset",
            concat!(
                "  spec_machine = DEFAULT_TARGET_MACHINE;\n",
                "  greatest_status = 1;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  spec_machine = DEFAULT_TARGET_MACHINE;\n",
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  mt_selected_target = NULL;\n",
                "#endif\n",
                "  greatest_status = 1;\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![makefile_triples, handler, call_site,
                    option_defaults, finalize_reset],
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
                      mt_validate_target_selection, \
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
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::finalize"),
                "Clear the selection.",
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
             error lists them, and it is issued only after the \
             driver's own diagnostics are configured, so it obeys \
             the diagnostic options — the machine name follows it, \
             so \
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
             repeated options conventionally do. The selection is \
             per driver run: driver::finalize clears it, because \
             libgccjit's embedded driver runs again in the same \
             process. A single-target \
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

/// Commit 3: per-target driver spec capture. The driver's spec
/// strings (ASM_SPEC, EXTRA_SPECS, DRIVER_SELF_SPECS,
/// OPTION_DEFAULT_SPECS) are baked from the primary's headers at
/// build time; a new driver-specs.cc, compiled once per enabled
/// target inside that target's header context, captures each
/// target's values, and the driver installs the selected
/// secondary's asm and named specs over its built-ins before any
/// spec is processed. Self specs and option defaults are captured
/// but not run (foreign-option-text routing is the follow-up).
fn driver_specs_commit() -> CommitPlan {
    let new_fragment_header = Edit::NewFile {
        path: "gcc/driver-spec-macros.h".into(),
        contents: include_str!(
            "../../templates/gcc/driver-spec-macros.h"
        )
        .to_string(),
    };

    // The PIE fragments were private to gcc.cc, defined ahead of the
    // spec strings it bakes in; target macros compose with them (m68k's
    // ASM_PCREL_SPEC), so the capture context needs the same
    // vocabulary.  Hoist the block into the shared header.
    let hoist_pie_fragments = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-pie-fragments",
            include_str!(
                "../../templates/gcc/snippets/p09-pie-spec-block.txt"
            ),
        ),
        operation: Operation::Replace(
            "#include \"driver-spec-macros.h\"\n".to_string(),
        ),
    };

    let new_specs_header = Edit::NewFile {
        path: "gcc/mt-driver-specs.h".into(),
        contents: include_str!("../../templates/gcc/mt-driver-specs.h")
            .to_string(),
    };
    let new_specs_source = Edit::NewFile {
        path: "gcc/driver-specs.cc".into(),
        contents: include_str!("../../templates/gcc/driver-specs.cc")
            .to_string(),
    };

    // The captures link into every driver binary (xgcc, cpp, and the
    // language drivers all link GCC_OBJS); prerequisite lists expand
    // when a rule is parsed, so the append sits at the definition.
    let makefile_driver_objects = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p09c3-makefile-driver-objects",
            concat!(
                "# Object files for gcc many-languages driver.\n",
                "GCC_OBJS = gcc.o gcc-main.o ggc-none.o \
                 gcc-urlifier.o options-urls.o\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# Object files for gcc many-languages driver.\n",
                "GCC_OBJS = gcc.o gcc-main.o ggc-none.o \
                 gcc-urlifier.o options-urls.o\n",
                "ifneq ($(multi_target_tags),)\n",
                "# Each enabled target's captured driver specs link \
                 into every driver.\n",
                "GCC_OBJS += $(multi_target_tags:%=mt-%/driver-specs.o)\n",
                "endif\n",
            )
            .to_string(),
        ),
    };

    let makefile_rule = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p09c3-makefile-rule",
            concat!(
                "# The registry enumerates the enabled targets' \
                 descriptors through\n",
                "# this generated list.\n",
                "mt-backend-list.h: Makefile\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "# Each target's driver-facing specs: the shared \
                 source file compiled\n",
                "# inside the target's header context.\n",
                "$(multi_target_tags:%=mt-%/driver-specs.o): \\\n",
                "  mt-%/driver-specs.o: $(srcdir)/driver-specs.cc \\\n",
                "  $(srcdir)/mt-driver-specs.h \
                 $(srcdir)/driver-spec-macros.h \\\n",
                "  mt-config-%.sh $(CONFIG_H) \\\n",
                "  mt-%/insn-modes.dump $(mt_context_prerequisites)\n",
                "\t. ./mt-config-$*.sh; \\\n",
                "\t$(COMPILER) -c $(ALL_COMPILERFLAGS) \
                 $(mt_host_context_flags) \\\n",
                "\t  -I mt-$* $(ALL_CPPFLAGS) \\\n",
                "\t  -DMT_DRIVER_SPECS_SYMBOL=mt_driver_specs_$* \\\n",
                "\t  -DMT_BACKEND_TRIPLE=\"\\\"$$mt_triple\\\"\" \\\n",
                "\t  -o $@ $<\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let makefile_gcc_object_dep = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p09c3-makefile-gcc-dep",
            concat!(
                "# The driver validates --target= against the enabled \
                 targets.\n",
                "CFLAGS-gcc.o += \\\n",
                "  -DMT_SECONDARY_TARGET_TRIPLES=\
\"\\\"$(multi_target_triples)\\\"\"\n",
                "endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# The driver validates --target= against the enabled \
                 targets.\n",
                "CFLAGS-gcc.o += \\\n",
                "  -DMT_SECONDARY_TARGET_TRIPLES=\
\"\\\"$(multi_target_triples)\\\"\"\n",
                "gcc.o: mt-backend-list.h\n",
                "endif\n",
            )
            .to_string(),
        ),
    };

    let registry = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-registry",
            concat!(
                "#if ENABLE_MULTI_TARGET && defined \
                 (MT_SECONDARY_TARGET_TRIPLES)\n",
                "/* The target selected with --target=, or null for \
                 the primary.  */\n",
                "static const char *mt_selected_target;\n",
            ),
        ),
        operation: Operation::Replace(
            r##"#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
#include "mt-driver-specs.h"

/* The enabled targets' captured driver specs, one per tag, compiled
   from driver-specs.cc inside each target's own header context.  */
#define MT_BACKEND(tag) \
  extern const struct mt_driver_specs mt_driver_specs_##tag;
#include "mt-backend-list.h"
#undef MT_BACKEND

static const struct mt_driver_specs *const mt_driver_specs_registry[] =
{
#define MT_BACKEND(tag) &mt_driver_specs_##tag,
#include "mt-backend-list.h"
#undef MT_BACKEND
};

/* The selected secondary's capture, or null when the primary
   runs.  */
static const struct mt_driver_specs *mt_selected_capture;

/* The target selected with --target=, or null for the primary.  */
static const char *mt_selected_target;
"##
            .to_string(),
        ),
    };

    let install_function = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-install",
            concat!(
                "  cc1_spec = concat (\"-fmulti-target=\", \
                 mt_selected_target, \" \",\n",
                "\t\t     cc1_spec, NULL);\n",
                "}\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            r##"  cc1_spec = concat ("-fmulti-target=", mt_selected_target, " ",
		     cc1_spec, NULL);
}

/* When a secondary target is selected, install its captured specs
   over the driver's built-in ones: the assembler spec, the named
   specs the link command references — the linker emulation and the
   dynamic linker live in "link" — and the named specs they
   reference through %(name), which set_spec enters into the list
   every later expansion resolves names against.  This runs inside
   set_up_specs, once every spec source has been read and before
   switch validation, so switches that only the selection's specs
   match validate.  The captured option defaults are not run: they
   act on configure-time defaults, which only the primary has.  */

static void
mt_install_driver_specs (void)
{
  if (mt_selected_capture == NULL)
    return;
  set_spec ("asm", mt_selected_capture->asm_spec, false);
  for (size_t entry = 0;
       entry < mt_selected_capture->num_extra_specs; entry++)
    set_spec (mt_selected_capture->extra_specs[entry].name,
	      mt_selected_capture->extra_specs[entry].spec, false);
  for (size_t entry = 0;
       entry < mt_selected_capture->num_link_specs; entry++)
    {
      const char *spec = mt_selected_capture->link_specs[entry].spec;
#ifdef HAVE_LD_SYSROOT
      /* The sysroot option rides the link spec, exactly as
	 set_up_specs grafts it onto the built-in one this capture
	 replaces.  */
      if (target_system_root
	  && strcmp (mt_selected_capture->link_specs[entry].name,
		     "link") == 0)
	{
	  obstack_grow (&obstack, "%(sysroot_spec) ",
			strlen ("%(sysroot_spec) "));
	  obstack_grow0 (&obstack, spec, strlen (spec));
	  spec = XOBFINISH (&obstack, const char *);
	}
#endif
      set_spec (mt_selected_capture->link_specs[entry].name, spec,
		false);
    }
}
#endif
"##
            .to_string(),
        ),
    };

    let resolve_capture = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-resolve-capture",
            concat!(
                "  if (mt_selected_target != NULL)\n",
                "    spec_machine = mt_selected_target;\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            r##"  if (mt_selected_target == NULL)
    return;

  spec_machine = mt_selected_target;

  /* Resolve the selection's capture; an unknown triple leaves it
     null, for the validation after set_up_specs to diagnose.  */
  if (strcmp (mt_selected_target, DEFAULT_TARGET_MACHINE) != 0)
    for (size_t index = 0;
	 index < ARRAY_SIZE (mt_driver_specs_registry); index++)
      if (strcmp (mt_driver_specs_registry[index]->triple,
		  mt_selected_target) == 0)
	{
	  mt_selected_capture = mt_driver_specs_registry[index];
	  break;
	}

  /* A selected secondary is a cross compilation: the configured
     target's native startfile prefixes must stay out of its
     link.  */
  if (mt_selected_capture != NULL)
    cross_compile = "1";
}
"##
            .to_string(),
        ),
    };

    let call_site = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-call-site",
            concat!(
                "  /* Now we have the specs.\n",
                "     Set the `valid' bits for switches that match \
                 anything in any spec.  */\n",
                "\n",
                "  validate_all_switches ();\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* Now we have the specs.\n",
                "     Set the `valid' bits for switches that match \
                 anything in any spec.  */\n",
                "\n",
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  /* A selected secondary's captured specs go in \
                 first: switches that\n",
                "     only its specs match must validate.  */\n",
                "  mt_install_driver_specs ();\n",
                "#endif\n",
                "  validate_all_switches ();\n",
            )
            .to_string(),
        ),
    };

    let hoist_libatomic_fragment = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-hoist-libatomic",
            concat!(
                "/* Here is the spec for running the linker, after \
                 compiling all files.  */\n",
                "\n",
                "#if defined(TARGET_PROVIDES_LIBATOMIC) && \
                 defined(USE_LD_AS_NEEDED)\n",
                "#ifdef USE_LD_AS_NEEDED_LDSCRIPT\n",
                "#define LINK_LIBATOMIC_SPEC \
                 \"%{!fno-link-libatomic:-latomic_asneeded} \"\n",
                "#else\n",
                "#define LINK_LIBATOMIC_SPEC \
                 \"%{!fno-link-libatomic:\" LD_AS_NEEDED_OPTION \\\n",
                "\t\t\t    \" -latomic \" LD_NO_AS_NEEDED_OPTION \
                 \"} \"\n",
                "#endif\n",
                "#else\n",
                "#define LINK_LIBATOMIC_SPEC \"\"\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Here is the spec for running the linker, after \
                 compiling all files.  */\n",
            )
            .to_string(),
        ),
    };

    let cross_reassert = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-cross-reassert",
            concat!(
                "  /* Look for startfiles in the standard places.  \
                 */\n",
                "  if (*startfile_prefix_spec != 0\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  /* A specs file read above may have reset the \
                 cross_compile spec;\n",
                "     a selected secondary stays a cross \
                 compilation.  */\n",
                "  if (mt_selected_capture != NULL)\n",
                "    cross_compile = \"1\";\n",
                "#endif\n",
                "\n",
                "  /* Look for startfiles in the standard places.  \
                 */\n",
                "  if (*startfile_prefix_spec != 0\n",
            )
            .to_string(),
        ),
    };

    let finalize_reset = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c3-finalize-reset",
            concat!(
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  mt_selected_target = NULL;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "  mt_selected_target = NULL;\n",
                "  mt_selected_capture = NULL;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            new_fragment_header,
            hoist_pie_fragments,
            hoist_libatomic_fragment,
            new_specs_header,
            new_specs_source,
            makefile_driver_objects,
            makefile_rule,
            makefile_gcc_object_dep,
            registry,
            resolve_capture,
            install_function,
            call_site,
            cross_reassert,
            finalize_reset,
        ],
        log: vec![
            LogEntry::new(
                "gcc/driver-spec-macros.h",
                None,
                "New file, holding the PIE spec fragments moved out \
                 of gcc.cc.",
            ),
            LogEntry::new(
                "gcc/mt-driver-specs.h",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/driver-specs.cc",
                None,
                "New file.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("GCC_OBJS"),
                "Add the captured driver specs in multi-target \
                 builds.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/driver-specs.o"),
                "New rule.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("gcc.o"),
                "Depend on the target list header.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("PIE_SPEC, FPIE_SPEC, FPIC_SPEC, \
                      FPIE_OR_FPIC_SPEC"),
                "Move the fragment block to driver-spec-macros.h and \
                 include it.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("LINK_LIBATOMIC_SPEC"),
                "Move to driver-spec-macros.h.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_driver_specs_registry, \
                      mt_selected_capture, \
                      mt_install_driver_specs"),
                "New.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_handle_target_option"),
                "Resolve the selection's capture; treat a selected \
                 secondary as a cross compilation.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::set_up_specs"),
                "Install the selection's specs before validating \
                 switches; keep a selected secondary a cross \
                 compilation past a specs file.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::finalize"),
                "Clear the resolved capture with the selection.",
            ),
        ],
    };

    CommitPlan {
        slug: "p09-driver/3-driver-specs".into(),
        title: "Driver: capture each target's specs".into(),
        body: vec![
            "The driver's spec strings — ASM_SPEC, the EXTRA_SPECS \
             it names, OPTION_DEFAULT_SPECS — are baked from the \
             primary's headers at build time, so a selected \
             secondary would assemble with the primary's assembler \
             options. A new driver-specs.cc, compiled once per \
             enabled target inside that target's header context \
             (the target-backend-def.cc pattern), captures each \
             target's values; every driver binary links the \
             captures, and when a secondary is selected the driver \
             installs its assembler spec and its named specs over \
             the built-ins once every spec source has been read and \
             before switch validation — switches that only the \
             selection's specs match, aarch64's -mbig-endian, must \
             validate. The PIE option-matching \
             fragments gcc.cc has always defined privately ahead of \
             the spec strings it bakes in move to a shared \
             driver-spec-macros.h: target macros compose their \
             specs with them — m68k's ASM_PCREL_SPEC does — so the \
             capture context needs the same vocabulary; the \
             libatomic link fragment gnu-user.h's link_gcc_c_sequence \
             composes with moves for the same reason. Installing \
             the named specs \
             matters as much as the assembler spec itself: a \
             target's ASM_SPEC is commonly just %(name) references \
             — m68k's is exactly that pair — which set_spec enters \
             into the list every later expansion resolves against. \
             A target's DRIVER_SELF_SPECS travel with the capture \
             too, but are not run yet: self-spec output is decoded \
             with the driver's own — the primary's — option tables, \
             and a foreign target's normalizations collide with \
             primary options of the same name but a different value \
             space (aarch64's forced -mabi=lp64 meets x86's \
             -mabi=ms/sysv), the same collision any foreign option \
             text hits today; running them rides on the follow-up \
             that routes foreign option text through the driver \
             undecoded. \
             The captured option defaults are not run: they act on \
             configure-time defaults, which only the primary has — \
             the names collide across targets, so running one \
             target's entries against another's configured values \
             would smuggle, say, the primary's --with-arch into an \
             aarch64 cc1. Spec functions a capture references \
             (aarch64's %:rewrite_march family) are not carried \
             over yet, so options that reach them under a secondary \
             selection fail with the driver's usual unknown spec \
             function error; carrying the functions needs the \
             target's common code in the driver and stays a \
             follow-up. A single-target driver is unchanged."
                .to_string(),
            "The link command's named specs travel with the capture \
             and install the same way: link — the linker emulation \
             and the dynamic linker live there, and feeding the \
             configured target's to a cross linker is an immediate \
             unrecognised-emulation error — lib, libgcc, startfile, \
             endfile, link_gcc_c_sequence and post_link. The driver \
             routes their text only: the files they name (crt \
             objects, libc, libgcc) resolve through the prefixes \
             the user supplies with -B and --sysroot, exactly as \
             they do for any cross driver, so a selected secondary \
             also counts as a cross compilation — the configured \
             target's native startfile prefixes (/lib, /usr/lib) \
             must stay out of a foreign link. The captured libgcc \
             spec is the target macro's value: the driver's runtime \
             shared-libgcc rewrite acts on the built-in spec before \
             the selection installs, and a secondary has no libgcc \
             of this build to share in the first place."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 4: foreign option text routing. The driver's option tables
/// are the primary's, so another target's options — a user's
/// -mbig-endian for aarch64, or the -mabi=lp64 a captured self spec
/// injects — cannot be validated in the driver at all. Under a
/// secondary selection, -m switches route through as text and the
/// selected target's cc1 judges them; with that in place, the
/// selection's captured DRIVER_SELF_SPECS run where the primary's
/// macro entries sit.
fn foreign_option_text_commit() -> CommitPlan {
    // do_self_spec sits far above the capture machinery in gcc.cc;
    // the selection pointer moves up to the file's forward
    // declarations (an incomplete type suffices for the pointer),
    // and the old declaration site gains mt_primary_self_specs.
    let forward_declaration = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c4-forward-declaration",
            concat!(
                "static void do_option_spec (const char *, \
                 const char *);\n",
                "static void do_self_spec (const char *);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "static void do_option_spec (const char *, \
                 const char *);\n",
                "static void do_self_spec (const char *);\n",
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "/* The selected secondary's driver spec capture, or \
                 null when the\n",
                "   primary runs; the type lives with the capture \
                 registry below.  */\n",
                "struct mt_driver_specs;\n",
                "static const struct mt_driver_specs \
                 *mt_selected_capture;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let primary_self_specs = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c4-primary-self-specs",
            concat!(
                "/* The selected secondary's capture, or null when \
                 the primary\n",
                "   runs.  */\n",
                "static const struct mt_driver_specs \
                 *mt_selected_capture;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* The primary's own DRIVER_SELF_SPECS entries; \
                 they occupy fixed\n",
                "   positions in driver_self_specs, where a selected \
                 secondary's\n",
                "   captured entries run instead.  */\n",
                "static const char *const mt_primary_self_specs[]\n",
                "  = { DRIVER_SELF_SPECS };\n",
            )
            .to_string(),
        ),
    };

    let route_unrecognized = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c4-route-unrecognized",
            concat!(
                "void\n",
                "driver::handle_unrecognized_options ()\n",
                "{\n",
                "  for (size_t i = 0; (int) i < n_switches; i++)\n",
                "    if (! switches[i].validated)\n",
                "      {\n",
            ),
        ),
        operation: Operation::Replace(
            r##"void
driver::handle_unrecognized_options ()
{
  for (size_t i = 0; (int) i < n_switches; i++)
    if (! switches[i].validated)
      {
#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
	/* Under a secondary selection the driver only routes target
	   option text: a switch starting with -m is outside its own
	   — the primary's — tables, reaches cc1 through the m-star
	   group in every compile spec, and is judged there against
	   the selected target's tables.  */
	if (mt_selected_capture != NULL && switches[i].part1[0] == 'm')
	  {
	    switches[i].validated = true;
	    continue;
	  }
#endif
"##
            .to_string(),
        ),
    };

    let route_self_spec_output = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c4-route-self-spec",
            concat!(
                "\t    default:\n",
                "\t      read_cmdline_option (&global_options, \
                 &global_options_set,\n",
                "\t\t\t\t   decoded_options + j, UNKNOWN_LOCATION,\n",
                "\t\t\t\t   CL_DRIVER, &handlers, global_dc);\n",
                "\t      break;\n",
            ),
        ),
        operation: Operation::Replace(
            r##"	    default:
#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
	      /* Under a secondary selection, a self spec's -m output
		 is saved as switch text, the way an unknown option
		 would be: the primary's handlers cannot judge
		 another target's options.  */
	      if (mt_selected_capture != NULL
		  && decoded_options[j].orig_option_with_args_text
		     != NULL
		  && decoded_options[j].orig_option_with_args_text[0]
		     == '-'
		  && decoded_options[j].orig_option_with_args_text[1]
		     == 'm')
		{
		  save_switch
		    (decoded_options[j].orig_option_with_args_text,
		     0, NULL, true, false);
		  break;
		}
#endif
	      read_cmdline_option (&global_options, &global_options_set,
				   decoded_options + j, UNKNOWN_LOCATION,
				   CL_DRIVER, &handlers, global_dc);
	      break;
"##
            .to_string(),
        ),
    };

    let run_captured_self_specs = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c4-run-self-specs",
            concat!(
                "  /* Process DRIVER_SELF_SPECS, adding any new \
                 options to the end\n",
                "     of the command line.  */\n",
                "\n",
                "  for (i = 0; i < ARRAY_SIZE (driver_self_specs); \
                 i++)\n",
                "    do_self_spec (driver_self_specs[i]);\n",
            ),
        ),
        operation: Operation::Replace(
            r##"  /* Process DRIVER_SELF_SPECS, adding any new options to the end
     of the command line.  */

  for (i = 0; i < ARRAY_SIZE (driver_self_specs); i++)
#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
    /* The DRIVER_SELF_SPECS entries occupy the ARRAY_SIZE
       (mt_primary_self_specs) positions starting at 1; a selected
       secondary's captured self specs run in their place, once,
       while the generic entries around them keep running.  */
    if (mt_selected_capture != NULL
	&& i >= 1 && i < 1 + ARRAY_SIZE (mt_primary_self_specs))
      {
	if (i == 1)
	  for (size_t entry = 0;
	       entry < mt_selected_capture->num_self_specs; entry++)
	    do_self_spec (mt_selected_capture->self_specs[entry]);
      }
    else
      do_self_spec (driver_self_specs[i]);
#else
    do_self_spec (driver_self_specs[i]);
#endif
"##
            .to_string(),
        ),
    };

    let header_comment = Edit::Anchored {
        file: "gcc/mt-driver-specs.h".into(),
        anchor: Anchor::once(
            "p09c4-header-comment",
            concat!(
                "  /* The target's DRIVER_SELF_SPECS entries.  They \
                 normalize the\n",
                "     command line — forcing default endianness or \
                 ABI options onto\n",
                "     it — and wait for the driver to learn to carry \
                 a foreign\n",
                "     target's option text undecoded.  */\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  /* The target's DRIVER_SELF_SPECS entries.  They \
                 normalize the\n",
                "     command line — forcing default endianness or \
                 ABI options onto\n",
                "     it — and run in place of the primary's own \
                 entries.  */\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            forward_declaration,
            primary_self_specs,
            route_unrecognized,
            route_self_spec_output,
            run_captured_self_specs,
            header_comment,
        ],
        log: vec![
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_selected_capture"),
                "Move up to the forward declarations.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_primary_self_specs"),
                "New.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::handle_unrecognized_options"),
                "Route -m switches through under a secondary \
                 selection.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("do_self_spec"),
                "Save a self spec's -m output as switch text under \
                 a secondary selection.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("driver::set_up_specs"),
                "Run the selection's captured self specs in place \
                 of the primary's.",
            ),
            LogEntry::new(
                "gcc/mt-driver-specs.h",
                Some("mt_driver_specs"),
                "Update the self_specs comment.",
            ),
        ],
    };

    CommitPlan {
        slug: "p09-driver/4-foreign-option-text".into(),
        title: "Driver: route foreign option text to the selected \
                target"
            .into(),
        body: vec![
            "Under a secondary selection the driver now routes \
             target option text instead of judging it. Its option \
             tables are the primary's, so another target's options \
             — a user's -mbig-endian for aarch64, or the -mabi=lp64 \
             a captured self spec injects — cannot be validated in \
             the driver at all: validate_switches never validates \
             unknown switches from built-in specs, and a known name \
             can carry a foreign value space (x86's -mabi=ms/sysv \
             meets aarch64's -mabi=lp64). A -m switch therefore \
             passes through unrejected: every compile spec hands \
             %{m*} to cc1 and cc1plus, so the selected target's own \
             tables accept or reject it with the right diagnostic — \
             teaching the driver every target's tables would buy \
             nothing the compiler proper does not already do. Self \
             spec output takes the same route, saved directly as \
             switch text the way an unknown option would be. With \
             that in place, the selection's captured \
             DRIVER_SELF_SPECS run where the primary's macro \
             entries sit in driver_self_specs — aarch64 forces its \
             default endianness and ABI onto the command line so \
             its other specs stay simple — while the generic \
             entries around them (fdump-final-insns, configure \
             --with-specs, the -pthread implications) keep running. \
             A foreign -m option that reaches no compile job — a \
             link-only invocation — is now diagnosed by the tool \
             that would consume it rather than the driver. The \
             primary's own invocations, with or without --target=, \
             are unchanged, as is a single-target driver."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 5: cross tool lookup. Most of the assembler search followed
/// the selection since --target= landed (tool directory and prefixed
/// program names build on spec_machine); this commit covers the rest:
/// a --with-mt-as-<tag>= configure override, the <triple>-as PATH
/// fallback, skipping the primary's --with-as default, and a clear
/// error instead of silently running the host assembler. -S needs no
/// assembler; -### keeps printing the bare name.
fn cross_tool_commit(config: &Config) -> CommitPlan {
    let configure_override = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p09c5-configure-override",
            include_str!(
                "../../templates/gcc/snippets/\
                 p09-configure-finish-anchor.txt"
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/\
                 p09-configure-finish-new.txt"
            )
            .to_string(),
        ),
    };

    let regenerate_configure = Edit::Command {
        working_directory: "gcc".into(),
        program: config.autoconf269.clone(),
        arguments: vec![],
    };

    let makefile_define = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p09c5-makefile-define",
            concat!(
                "\t  -DMT_DRIVER_SPECS_SYMBOL=mt_driver_specs_$* \
                 \\\n",
                "\t  -DMT_BACKEND_TRIPLE=\"\\\"$$mt_triple\\\"\" \
                 \\\n",
                "\t  -o $@ $<\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "\t  -DMT_DRIVER_SPECS_SYMBOL=mt_driver_specs_$* \
                 \\\n",
                "\t  -DMT_BACKEND_TRIPLE=\"\\\"$$mt_triple\\\"\" \
                 \\\n",
                "\t  $${mt_configured_as:+\
-DMT_CONFIGURED_ASSEMBLER=\"\\\"$$mt_configured_as\\\"\"} \\\n",
                "\t  -o $@ $<\n",
            )
            .to_string(),
        ),
    };

    let struct_field = Edit::Anchored {
        file: "gcc/mt-driver-specs.h".into(),
        anchor: Anchor::once(
            "p09c5-struct-field",
            concat!(
                "  const char *const *self_specs;\n",
                "  size_t num_self_specs;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  const char *const *self_specs;\n",
                "  size_t num_self_specs;\n",
                "\n",
                "  /* The assembler configure named for the target \
                 with\n",
                "     --with-mt-as-<tag>=, or null.  */\n",
                "  const char *configured_assembler;\n",
            )
            .to_string(),
        ),
    };

    let capture_fallback = Edit::Anchored {
        file: "gcc/driver-specs.cc".into(),
        anchor: Anchor::once(
            "p09c5-capture-fallback",
            concat!(
                "#ifndef OPTION_DEFAULT_SPECS\n",
                "#define OPTION_DEFAULT_SPECS { \"\", \"\" }\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#ifndef OPTION_DEFAULT_SPECS\n",
                "#define OPTION_DEFAULT_SPECS { \"\", \"\" }\n",
                "#endif\n",
                "\n",
                "/* The build passes the override from \
                 --with-mt-as-<tag>= when\n",
                "   configure recorded one.  */\n",
                "#ifndef MT_CONFIGURED_ASSEMBLER\n",
                "#define MT_CONFIGURED_ASSEMBLER NULL\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let capture_initializer = Edit::Anchored {
        file: "gcc/driver-specs.cc".into(),
        anchor: Anchor::once(
            "p09c5-capture-initializer",
            concat!(
                "  mt_captured_self_specs,\n",
                "  ARRAY_SIZE (mt_captured_self_specs),\n",
                "  mt_captured_option_defaults,\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  mt_captured_self_specs,\n",
                "  ARRAY_SIZE (mt_captured_self_specs),\n",
                "  MT_CONFIGURED_ASSEMBLER,\n",
                "  mt_captured_option_defaults,\n",
            )
            .to_string(),
        ),
    };

    // The fence in execute and the override check dereference the
    // capture, so the forward declaration becomes the real type.
    let complete_type = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c5-complete-type",
            concat!(
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "/* The selected secondary's driver spec capture, or \
                 null when the\n",
                "   primary runs; the type lives with the capture \
                 registry below.  */\n",
                "struct mt_driver_specs;\n",
                "static const struct mt_driver_specs \
                 *mt_selected_capture;\n",
                "#endif\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#if ENABLE_MULTI_TARGET \
                 && defined (MT_SECONDARY_TARGET_TRIPLES)\n",
                "#include \"mt-driver-specs.h\"\n",
                "\n",
                "/* The selected secondary's driver spec capture, or \
                 null when the\n",
                "   primary runs.  */\n",
                "static const struct mt_driver_specs \
                 *mt_selected_capture;\n",
                "#endif\n",
            )
            .to_string(),
        ),
    };

    let program_search = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c5-program-search",
            include_str!(
                "../../templates/gcc/snippets/\
                 p09-find-a-program-anchor.txt"
            ),
        ),
        operation: Operation::Replace(
            include_str!(
                "../../templates/gcc/snippets/\
                 p09-find-a-program-new.cc"
            )
            .to_string(),
        ),
    };

    let assembler_fence = Edit::Anchored {
        file: "gcc/gcc.cc".into(),
        anchor: Anchor::once(
            "p09c5-assembler-fence",
            concat!(
                "#endif /* DEBUG */\n",
                "    }\n",
                "\n",
                "#ifdef ENABLE_VALGRIND_CHECKING\n",
            ),
        ),
        operation: Operation::Replace(
            r##"#endif /* DEBUG */
    }

#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
  /* A selected secondary must never fall back to the host's
     assembler: silently running the wrong architecture's tool is
     worse than an error.  An unresolved program still carries its
     bare spec name.  */
  if (mt_selected_capture != NULL)
    for (i = 0; i < n_commands; i++)
      if (strcmp (commands[i].argv[0], "as") == 0)
	fatal_error (input_location,
		     "assembler for %qs was not found; install"
		     " %<%sas%> or configure with %<--with-mt-as-%>",
		     mt_selected_capture->triple,
		     just_machine_prefix);
#endif

#ifdef ENABLE_VALGRIND_CHECKING
"##
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            configure_override,
            regenerate_configure,
            makefile_define,
            struct_field,
            capture_fallback,
            capture_initializer,
            complete_type,
            program_search,
            assembler_fence,
        ],
        log: vec![
            LogEntry::new(
                "gcc/configure.ac",
                None,
                "Record each target's --with-mt-as override in its \
                 mt-config file.",
            ),
            crate::changelog::regenerate_entry("gcc/configure"),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("mt-%/driver-specs.o"),
                "Pass the configured assembler.",
            ),
            LogEntry::new(
                "gcc/mt-driver-specs.h",
                Some("mt_driver_specs"),
                "Add configured_assembler.",
            ),
            LogEntry::new(
                "gcc/driver-specs.cc",
                None,
                "Capture it.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_selected_capture"),
                "Complete the type at the declaration.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("find_a_program_1"),
                "Split out of find_a_program.  For a selected \
                 secondary, never take a machine-agnostic \
                 directory's bare as or ld — they are the \
                 configured target's tools.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("mt_find_prefixed_on_path"),
                "New.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("find_a_program"),
                "For a selected secondary, honor the configured \
                 assembler, skip the primary's tool defaults and \
                 fall back to the prefixed name on PATH.",
            ),
            LogEntry::new(
                "gcc/gcc.cc",
                Some("execute"),
                "Refuse the host assembler for a selected \
                 secondary.",
            ),
        ],
    };

    CommitPlan {
        slug: "p09-driver/5-cross-tools".into(),
        title: "Driver: locate a selected secondary's cross tools"
            .into(),
        body: vec![
            "A selected secondary now finds its assembler the way a \
             dedicated cross driver would. Most of the search has \
             followed the selection since the driver learned \
             --target=: the tool directory ($exec_prefix/<triple>/\
             bin) and the machine-prefixed program names both build \
             on spec_machine. This commit covers everything around \
             that search. The primary's configure-time tool \
             defaults (--with-as) name the primary's assembler and \
             no longer apply under a secondary selection; a \
             per-target --with-mt-as-<tag>= configure override, \
             recorded in the target's mt-config file and baked into \
             its driver spec capture, is honored first; and when \
             the regular search finds nothing, the driver looks for \
             the prefixed <triple>-as on PATH — the conventional \
             name installed cross binutils carry. When all of that \
             fails and the assembler is actually about to run, the \
             driver stops with a clear error naming the prefixed \
             tool and the configure override, instead of silently \
             handing another architecture's assembly to the host's \
             as. Compiling to -S continues to need no assembler at \
             all, -### keeps printing the unresolved name the way \
             every driver does, and -print-prog-name=as answers \
             through the same resolution, so it reports exactly \
             what would run. The primary's own lookups, with or \
             without --target=, are unchanged."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        // The split moves two upstream comments whose single space
        // before the closing marker trips the checker on the diff's
        // added lines.
        style_allowances: vec![
            "dot, space, space, end of comment",
        ],
    }
}

/// Commit 6: the dejagnu harness. New effective targets keyed on
/// -print-multi-targets (multi_target, per-tag variants, assembler
/// usability probes) and a gcc.dg/multi-target/ directory whose
/// driver runs generic tests plainly and each enabled target's
/// mt-<tag>-*.c tests under --target=<triple>.
fn testsuite_commit() -> CommitPlan {
    let effective_targets = Edit::Anchored {
        file: "gcc/testsuite/lib/target-supports.exp".into(),
        anchor: Anchor::once(
            "p09c6-target-supports",
            concat!(
                "# Return 1 if GCC was configured with $pattern.\n",
                "proc check_configured_with { pattern } {\n",
            ),
        ),
        operation: Operation::InsertBefore(
            include_str!(
                "../../templates/gcc/testsuite/\
                 target-supports-multi-target.exp"
            )
            .to_string(),
        ),
    };

    let test_files = [
        "multi-target.exp",
        "unknown-target-1.c",
        "default-unchanged-1.c",
        "mt-m68k-select-1.c",
        "mt-aarch64-select-1.c",
        "mt-m68k-xf-format-1.c",
        "mt-x86_64-xf-format-1.c",
        "mt-m68k-size-type-1.c",
        "mt-m68k-march-reject-1.c",
        "mt-m68k-foreign-option-1.c",
        "mt-m68k-driver-as-1.c",
        "mt-m68k-driver-as-missing-1.c",
    ];
    let template_contents: [&str; 12] = [
        include_str!(
            "../../templates/gcc/testsuite/multi-target.exp"
        ),
        include_str!(
            "../../templates/gcc/testsuite/unknown-target-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/default-unchanged-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-m68k-select-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-aarch64-select-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-m68k-xf-format-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-x86_64-xf-format-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-m68k-size-type-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-m68k-march-reject-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/\
             mt-m68k-foreign-option-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/mt-m68k-driver-as-1.c"
        ),
        include_str!(
            "../../templates/gcc/testsuite/\
             mt-m68k-driver-as-missing-1.c"
        ),
    ];

    let mut edits = vec![effective_targets];
    for (name, contents) in
        test_files.iter().zip(template_contents.iter())
    {
        edits.push(Edit::NewFile {
            path: format!("gcc/testsuite/gcc.dg/multi-target/{name}")
                .into(),
            contents: contents.to_string(),
        });
    }

    let mut log = vec![LogEntry::new(
        "gcc/testsuite/lib/target-supports.exp",
        Some("multi_target_list, multi_target_triple, \
              check_effective_target_multi_target, \
              check_effective_target_multi_target_x86_64, \
              check_effective_target_multi_target_aarch64, \
              check_effective_target_multi_target_m68k, \
              multi_target_can_assemble, \
              check_effective_target_multi_target_as_aarch64, \
              check_effective_target_multi_target_as_m68k, \
              multi_target_as_unresolved, \
              check_effective_target_multi_target_as_unresolved_m68k"),
        "New.",
    )];
    log.push(LogEntry::new(
        "gcc/testsuite/gcc.dg/multi-target/multi-target.exp",
        None,
        "New test driver.",
    ));
    for name in &test_files[1..] {
        log.push(LogEntry::new(
            format!("gcc/testsuite/gcc.dg/multi-target/{name}"),
            None,
            "New test.",
        ));
    }

    let transform = Transform { edits, log };

    CommitPlan {
        slug: "p09-driver/6-testsuite".into(),
        title: "testsuite: exercise the multi-target driver".into(),
        body: vec![
            "The multi-target surface gets its dejagnu harness. New \
             effective targets in target-supports.exp key on the \
             driver's own introspection: multi_target_list caches \
             -print-multi-targets, multi_target answers for any \
             multi-target compiler, per-tag checks \
             (multi_target_m68k and friends) report whether a \
             target is built in, multi_target_as_<tag> probes \
             whether the selection can actually assemble — the \
             resolved tool accepting real output, whatever resolved \
             it — and multi_target_as_unresolved_<tag> reports the \
             driver finding no assembler at all, the precondition \
             of the missing-tool error. gcc.dg/multi-target/ runs \
             generic tests plainly — the unknown-triple error \
             listing every built-in target, and a default \
             compilation the .exp additionally byte-compares \
             against an explicit selection of the primary — and \
             each enabled target's mt-<tag>-*.c tests under \
             --target=<triple>: code-generation selection \
             (scan-assembler on target instructions), the m68k \
             motorola long double against the primary's padded \
             intel format (the mode-collision regression), the \
             selection's own size type, per-target rejection of \
             foreign -march= values and unknown -m options, and \
             assembling through the cross assembler with the \
             missing-assembler error covered by its unresolved \
             precondition. The .exp also checks -print-multi-\
             targets leads with the primary and scans -### for \
             spec-capture routing (m68k --pcrel under -fPIC, \
             aarch64 -EB under -mbig-endian). A single-target \
             compiler skips the directory: the option probe leaves \
             the target list empty.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
