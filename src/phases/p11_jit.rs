// Phase p11: libgccjit. gcc_jit_context_set_target selects the
// target of a context in a multi-target compiler; the playback
// context routes it to the backend selection the way the driver
// routes --target=, and the configured target's option defaults stay
// with the configured target.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Jit;

impl Phase for Jit {
    fn id(&self) -> &'static str {
        "p11-jit"
    }

    fn title(&self) -> &'static str {
        "libgccjit"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![
            set_target_commit(),
            target_switching_commit(),
            jit_tests_commit(),
        ])
    }
}

/// Commit 1: gcc_jit_context_set_target. Recording stores the
/// triple (inherited by child contexts, reproducer-aware), the
/// entry point validates it against the registry, and playback adds
/// -fmulti-target= to the fake argv while keeping the configured
/// target's option defaults away from a selected secondary.
fn set_target_commit() -> CommitPlan {
    let recording_methods = Edit::Anchored {
        file: "gcc/jit/jit-recording.h".into(),
        anchor: Anchor::once(
            "p11c1-recording-methods",
            concat!(
                "  void\n",
                "  add_command_line_option (const char *optname);\n",
                "\n",
                "  void\n",
                "  append_command_line_options (vec <char *> \
                 *argvec);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  void\n",
                "  add_command_line_option (const char *optname);\n",
                "\n",
                "  void\n",
                "  append_command_line_options (vec <char *> \
                 *argvec);\n",
                "\n",
                "  void\n",
                "  set_target (const char *triple);\n",
                "\n",
                "  const char *get_target_triple () const;\n",
            )
            .to_string(),
        ),
    };

    let recording_field = Edit::Anchored {
        file: "gcc/jit/jit-recording.h".into(),
        anchor: Anchor::once(
            "p11c1-recording-field",
            concat!(
                "  auto_vec <char *> m_command_line_options;\n",
                "  auto_vec <char *> m_driver_options;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  auto_vec <char *> m_command_line_options;\n",
                "  auto_vec <char *> m_driver_options;\n",
                "  char *m_target_triple = nullptr;\n",
            )
            .to_string(),
        ),
    };

    let recording_bodies = Edit::Anchored {
        file: "gcc/jit/jit-recording.cc".into(),
        anchor: Anchor::once(
            "p11c1-recording-bodies",
            concat!(
                "void\n",
                "recording::context::add_command_line_option \
                 (const char *optname)\n",
                "{\n",
                "  m_command_line_options.safe_push (xstrdup \
                 (optname));\n",
                "}\n",
            ),
        ),
        operation: Operation::InsertAfter(
            r##"
/* Select the target of a multi-target compiler for this context
   and its children.  The last selection wins.  */

void
recording::context::set_target (const char *triple)
{
  free (m_target_triple);
  m_target_triple = xstrdup (triple);
}

/* The selected target triple, walking up through the parent
   contexts, or null when the configured target runs.  */

const char *
recording::context::get_target_triple () const
{
  if (m_target_triple != NULL)
    return m_target_triple;
  if (m_parent_ctxt != NULL)
    return m_parent_ctxt->get_target_triple ();
  return NULL;
}
"##
            .to_string(),
        ),
    };

    let recording_dtor = Edit::Anchored {
        file: "gcc/jit/jit-recording.cc".into(),
        anchor: Anchor::once(
            "p11c1-recording-dtor",
            concat!(
                "  char *optname;\n",
                "  FOR_EACH_VEC_ELT (m_command_line_options, i, \
                 optname)\n",
                "    free (optname);\n",
                "  FOR_EACH_VEC_ELT (m_driver_options, i, \
                 optname)\n",
                "    free (optname);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  char *optname;\n",
                "  FOR_EACH_VEC_ELT (m_command_line_options, i, \
                 optname)\n",
                "    free (optname);\n",
                "  FOR_EACH_VEC_ELT (m_driver_options, i, \
                 optname)\n",
                "    free (optname);\n",
                "  free (m_target_triple);\n",
            )
            .to_string(),
        ),
    };

    let recording_reproducer = Edit::Anchored {
        file: "gcc/jit/jit-recording.cc".into(),
        anchor: Anchor::once(
            "p11c1-recording-reproducer",
            concat!(
                "      if (!m_command_line_options.is_empty ())\n",
                "\t{\n",
                "\t  int i;\n",
                "\t  char *optname;\n",
                "\t  r.write (\"  /* User-provided command-line \
                 options.  */\\n\");\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "      if (m_target_triple != NULL)\n",
                "\tr.write (\"  gcc_jit_context_set_target (%s, \
                 \\\"%s\\\");\\n\",\n",
                "\t\t r.get_identifier (contexts[ctxt_idx]),\n",
                "\t\t m_target_triple);\n",
                "\n",
                "      if (!m_command_line_options.is_empty ())\n",
                "\t{\n",
                "\t  int i;\n",
                "\t  char *optname;\n",
                "\t  r.write (\"  /* User-provided command-line \
                 options.  */\\n\");\n",
            )
            .to_string(),
        ),
    };

    let playback_include = Edit::Anchored {
        file: "gcc/jit/jit-playback.cc".into(),
        anchor: Anchor::once(
            "p11c1-playback-include",
            "#include \"jit-playback.h\"\n",
        ),
        operation: Operation::InsertBefore(
            "#include \"target-registry.h\"\n".to_string(),
        ),
    };

    let playback_select = Edit::Anchored {
        file: "gcc/jit/jit-playback.cc".into(),
        anchor: Anchor::once(
            "p11c1-playback-select",
            concat!(
                "  ADD_ARG (ctxt_progname);\n",
                "  ADD_ARG (get_path_c_file ());\n",
                "  ADD_ARG (\"-fPIC\");\n",
            ),
        ),
        operation: Operation::Replace(
            r##"  ADD_ARG (ctxt_progname);
  ADD_ARG (get_path_c_file ());
  ADD_ARG ("-fPIC");

  /* The context's selected target, routed to the backend selection
     the way the driver routes --target=.  A selected secondary must
     not inherit the configured target's option defaults below.  */
  const char *mt_triple = m_recording_ctxt->get_target_triple ();
  bool mt_selected_secondary
    = (mt_triple != NULL
       && strcmp (mt_triple,
		  target_backend_registry[0]->triple) != 0);
  if (mt_triple != NULL)
    ADD_ARG_TAKE_OWNERSHIP (concat ("-fmulti-target=", mt_triple,
				    NULL));
"##
            .to_string(),
        ),
    };

    let playback_defaults_guard = Edit::Anchored {
        file: "gcc/jit/jit-playback.cc".into(),
        anchor: Anchor::once(
            "p11c1-playback-defaults",
            r##"    /* configure_time_options should now contain the expanded options
       from OPTION_DEFAULT_SPECS (if any).  */
    FOR_EACH_VEC_ELT (configure_time_options, i, opt)
      {
	gcc_assert (opt);
	gcc_assert (opt[0] == '-');
	ADD_ARG (opt);
      }
"##,
        ),
        operation: Operation::Replace(
            r##"    /* configure_time_options should now contain the expanded options
       from OPTION_DEFAULT_SPECS (if any).  They are the configured
       target's defaults; a selected secondary must not inherit
       them.  */
    if (!mt_selected_secondary)
      FOR_EACH_VEC_ELT (configure_time_options, i, opt)
	{
	  gcc_assert (opt);
	  gcc_assert (opt[0] == '-');
	  ADD_ARG (opt);
	}
"##
            .to_string(),
        ),
    };

    let playback_driver = Edit::Anchored {
        file: "gcc/jit/jit-playback.cc".into(),
        anchor: Anchor::once(
            "p11c1-playback-driver",
            concat!(
                "  ADD_ARG (gcc_driver_name);\n",
                "\n",
                "  add_multilib_driver_arguments (&argvec);\n",
            ),
        ),
        operation: Operation::Replace(
            r##"  ADD_ARG (gcc_driver_name);

  /* The context's selected target reaches the driver the way any
     user's selection reaches it: --target= picks the cross tools
     and the spec set.  The configured target's multilib default
     arguments describe the configured target's multilib peers; a
     selected secondary must not inherit them.  */
  const char *mt_triple = m_recording_ctxt->get_target_triple ();
  bool mt_selected_secondary
    = (mt_triple != NULL
       && strcmp (mt_triple,
		  target_backend_registry[0]->triple) != 0);
  if (mt_selected_secondary)
    argvec.safe_push (concat ("--target=", mt_triple, NULL));
  else
    add_multilib_driver_arguments (&argvec);
"##
            .to_string(),
        ),
    };

    let link_objects = Edit::Anchored {
        file: "gcc/jit/Make-lang.in".into(),
        anchor: Anchor::once(
            "p11c1-link-objects",
            concat!(
                "# We avoid using $(BACKEND) from Makefile.in in \
                 order to avoid pulling\n",
                "# in main.o\n",
                "$(LIBGCCJIT_FILENAME): $(jit_OBJS) \\\n",
                "\tlibbackend.a libcommon-target.a libcommon.a \\\n",
                "\t$(CPPLIB) $(LIBDECNUMBER) \\\n",
                "\t$(LIBDEPS) $(srcdir)/jit/libgccjit.map \\\n",
                "\t$(EXTRA_GCC_OBJS_EXCLUSIVE) $(jit.prev)\n",
                "\t@$(call LINK_PROGRESS,$(INDEX.jit),start)\n",
                "\t+$(LLINKER) $(ALL_LINKERFLAGS) $(JIT_LDFLAGS) \
                 -o $@ -shared \\\n",
                "\t     $(jit_OBJS) libbackend.a libcommon-target.a \
                 libcommon.a \\\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "# We avoid using $(BACKEND) from Makefile.in in \
                 order to avoid pulling\n",
                "# in main.o; the target registry, descriptors and \
                 driver spec\n",
                "# captures it would carry come along explicitly.\n",
                "mt_jit_backend_objects = target-registry.o \
                 target-backend-def.o \\\n",
                "\ttarget-register-tables.o $(mt_backend_objects) \
                 \\\n",
                "\t$(multi_target_tags:%=mt-%/driver-specs.o)\n",
                "\n",
                "$(LIBGCCJIT_FILENAME): $(jit_OBJS) \
                 $(mt_jit_backend_objects) \\\n",
                "\tlibbackend.a libcommon-target.a libcommon.a \\\n",
                "\t$(CPPLIB) $(LIBDECNUMBER) \\\n",
                "\t$(LIBDEPS) $(srcdir)/jit/libgccjit.map \\\n",
                "\t$(EXTRA_GCC_OBJS_EXCLUSIVE) $(jit.prev)\n",
                "\t@$(call LINK_PROGRESS,$(INDEX.jit),start)\n",
                "\t+$(LLINKER) $(ALL_LINKERFLAGS) $(JIT_LDFLAGS) \
                 -o $@ -shared \\\n",
                "\t     $(jit_OBJS) $(mt_jit_backend_objects) \\\n",
                "\t     libbackend.a libcommon-target.a \
                 libcommon.a \\\n",
            )
            .to_string(),
        ),
    };

    let entry_point_include = Edit::Anchored {
        file: "gcc/jit/libgccjit.cc".into(),
        anchor: Anchor::once(
            "p11c1-entry-include",
            concat!(
                "#include \"libgccjit.h\"\n",
                "#include \"jit-recording.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target-registry.h\"\n",
                "#include \"libgccjit.h\"\n",
                "#include \"jit-recording.h\"\n",
            )
            .to_string(),
        ),
    };

    let entry_point = Edit::Anchored {
        file: "gcc/jit/libgccjit.cc".into(),
        anchor: Anchor::once(
            "p11c1-entry-point",
            concat!(
                "  ctxt->add_command_line_option (optname);\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            r##"  ctxt->add_command_line_option (optname);
}

/* Public entrypoint.  See description in libgccjit.h.

   The real work is done by the
   gcc::jit::recording::context::set_target method in
   jit-recording.cc.  */

void
gcc_jit_context_set_target (gcc_jit_context *ctxt, const char *triple)
{
  RETURN_IF_FAIL (ctxt, NULL, NULL, "NULL context");
  JIT_LOG_FUNC (ctxt->get_logger ());
  RETURN_IF_FAIL (triple, ctxt, NULL, "NULL triple");
  if (ctxt->get_logger ())
    ctxt->get_logger ()->log ("triple: %s", triple);
  RETURN_IF_FAIL_PRINTF1 (find_target_backend (triple) != NULL,
			  ctxt, NULL,
			  "unknown target %s", triple);

  ctxt->set_target (triple);
}
"##
            .to_string(),
        ),
    };

    let header_declaration = Edit::Anchored {
        file: "gcc/jit/libgccjit.h".into(),
        anchor: Anchor::once(
            "p11c1-header-declaration",
            concat!(
                "/* Return non-zero if the type is floating \
                 point.  */\n",
                "extern int\n",
                "gcc_jit_type_is_floating_point (gcc_jit_type * \
                 type);\n",
                "\n",
                "#define \
                 LIBGCCJIT_HAVE_gcc_jit_type_is_floating_point\n",
            ),
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n",
                "/* Select the target of a multi-target compiler \
                 for this context and\n",
                "   its children: TRIPLE must name a target built \
                 into the compiler.\n",
                "   The configured target remains the default.\n",
                "\n",
                "   This API entrypoint was added in \
                 LIBGCCJIT_ABI_39; you can test for its\n",
                "   presence using\n",
                "     #ifdef \
                 LIBGCCJIT_HAVE_gcc_jit_context_set_target  */\n",
                "extern void\n",
                "gcc_jit_context_set_target (gcc_jit_context \
                 *ctxt, const char *triple);\n",
                "\n",
                "#define \
                 LIBGCCJIT_HAVE_gcc_jit_context_set_target\n",
            )
            .to_string(),
        ),
    };

    let map_node = Edit::Anchored {
        file: "gcc/jit/libgccjit.map".into(),
        anchor: Anchor::once(
            "p11c1-map-node",
            concat!(
                "LIBGCCJIT_ABI_38 {\n",
                "  global:\n",
                "    gcc_jit_type_is_floating_point;\n",
                "} LIBGCCJIT_ABI_37;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "LIBGCCJIT_ABI_38 {\n",
                "  global:\n",
                "    gcc_jit_type_is_floating_point;\n",
                "} LIBGCCJIT_ABI_37;\n",
                "\n",
                "LIBGCCJIT_ABI_39 {\n",
                "  global:\n",
                "    gcc_jit_context_set_target;\n",
                "} LIBGCCJIT_ABI_38;\n",
            )
            .to_string(),
        ),
    };

    let compatibility_docs = Edit::Anchored {
        file: "gcc/jit/docs/topics/compatibility.rst".into(),
        anchor: Anchor::once(
            "p11c1-compatibility-docs",
            concat!(
                ".. _LIBGCCJIT_ABI_38:\n",
                "\n",
                "``LIBGCCJIT_ABI_38``\n",
                "--------------------\n",
                "``LIBGCCJIT_ABI_38`` covers the addition of\n",
                "\n",
                " * :func:`gcc_jit_type_is_floating_point`\n",
            ),
        ),
        operation: Operation::InsertAfter(
            concat!(
                "\n",
                ".. _LIBGCCJIT_ABI_39:\n",
                "\n",
                "``LIBGCCJIT_ABI_39``\n",
                "--------------------\n",
                "``LIBGCCJIT_ABI_39`` covers the addition of\n",
                "\n",
                " * :func:`gcc_jit_context_set_target`\n",
            )
            .to_string(),
        ),
    };

    let contexts_docs = Edit::Anchored {
        file: "gcc/jit/docs/topics/contexts.rst".into(),
        anchor: Anchor::once(
            "p11c1-contexts-docs",
            concat!(
                "Output options\n",
                "**************\n",
            ),
        ),
        operation: Operation::InsertBefore(
            concat!(
                "Target selection\n",
                "****************\n",
                "\n",
                ".. function:: void gcc_jit_context_set_target \
                 (gcc_jit_context *ctxt,\\\n",
                "                                              \
                 const char *triple)\n",
                "\n",
                "   Select the target of a multi-target compiler \
                 for this context and\n",
                "   its children.  ``triple`` must name a target \
                 built into the\n",
                "   compiler (one configured with \
                 ``--enable-multi-target=``); the\n",
                "   configured target remains the default, and an \
                 unknown triple is\n",
                "   reported as an error on the context.  One \
                 context observes one\n",
                "   target; distinct contexts in the same process \
                 may select distinct\n",
                "   targets.\n",
                "\n",
                "   Producing an object file or a library runs the \
                 GCC driver over\n",
                "   the emitted assembly, and the selection reaches \
                 it as\n",
                "   ``--target=``: the selected target's cross \
                 assembler must be\n",
                "   discoverable the way the driver's ``--target=`` \
                 finds its\n",
                "   tools.  Linking an executable or a library \
                 additionally needs\n",
                "   the target's linker, startup files and \
                 libraries: pass ``-B``\n",
                "   and ``--sysroot`` driver options pointing at a \
                 cross toolchain\n",
                "   through \
                 :func:`gcc_jit_context_add_driver_option`.\n",
                "\n",
                "   This entrypoint was added in \
                 :ref:`LIBGCCJIT_ABI_39`; you can test\n",
                "   for its presence using\n",
                "\n",
                "   .. code-block:: c\n",
                "\n",
                "      #ifdef \
                 LIBGCCJIT_HAVE_gcc_jit_context_set_target\n",
                "\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            recording_methods,
            recording_field,
            recording_bodies,
            recording_dtor,
            recording_reproducer,
            playback_include,
            playback_select,
            playback_defaults_guard,
            playback_driver,
            link_objects,
            entry_point_include,
            entry_point,
            header_declaration,
            map_node,
            compatibility_docs,
            contexts_docs,
        ],
        log: vec![
            LogEntry::new(
                "gcc/jit/libgccjit.h",
                Some("gcc_jit_context_set_target, \
                      LIBGCCJIT_HAVE_gcc_jit_context_set_target"),
                "New.",
            ),
            LogEntry::new(
                "gcc/jit/libgccjit.cc",
                Some("gcc_jit_context_set_target"),
                "New entrypoint.",
            ),
            LogEntry::new(
                "gcc/jit/libgccjit.map",
                Some("LIBGCCJIT_ABI_39"),
                "New ABI tag.",
            ),
            LogEntry::new(
                "gcc/jit/jit-recording.h",
                Some("recording::context"),
                "Add set_target, get_target_triple and \
                 m_target_triple.",
            ),
            LogEntry::new(
                "gcc/jit/jit-recording.cc",
                Some("recording::context::set_target, \
                      recording::context::get_target_triple"),
                "New.",
            ),
            LogEntry::new(
                "gcc/jit/jit-recording.cc",
                Some("recording::context::~context"),
                "Free the triple.",
            ),
            LogEntry::new(
                "gcc/jit/jit-recording.cc",
                Some("recording::context::dump_reproducer_to_file"),
                "Replay set_target.",
            ),
            LogEntry::new(
                "gcc/jit/jit-playback.cc",
                Some("playback::context::make_fake_args"),
                "Route the selection to the backend and keep the \
                 configured target's option defaults away from a \
                 selected secondary.",
            ),
            LogEntry::new(
                "gcc/jit/jit-playback.cc",
                Some("playback::context::invoke_driver"),
                "Pass --target= for a selected secondary and keep \
                 the configured target's multilib default arguments \
                 away from it.",
            ),
            LogEntry::new(
                "gcc/jit/Make-lang.in",
                Some("mt_jit_backend_objects"),
                "New; link the registry, descriptors and driver \
                 spec captures into libgccjit.",
            ),
            LogEntry::new(
                "gcc/jit/docs/topics/compatibility.rst",
                Some("LIBGCCJIT_ABI_39"),
                "Document it.",
            ),
            LogEntry::new(
                "gcc/jit/docs/topics/contexts.rst",
                Some("Target selection"),
                "New section.",
            ),
        ],
    };

    CommitPlan {
        slug: "p11-jit/1-set-target".into(),
        title: "jit: add gcc_jit_context_set_target".into(),
        body: vec![
            "libgccjit gains target selection. \
             gcc_jit_context_set_target names a target built into a \
             multi-target compiler for a context and its children; \
             the recording context stores the triple (child \
             contexts inherit it, reproducers replay it), the entry \
             point validates it against the target registry so an \
             unknown triple is an immediate context error listing \
             nothing the backend cannot deliver, and playback \
             routes it to the backend selection exactly the way \
             the driver routes --target=: -fmulti-target= joins the \
             fake argv the compiler proper is invoked with, where \
             the established pre-decode scan activates the target. \
             The configured target's configure-time option defaults \
             (the OPTION_DEFAULT_SPECS the jit replays because no \
             driver runs) stay with the configured target: a \
             selected secondary must not inherit, say, \
             -march=x86-64 into an aarch64 compilation — the same \
             separation the driver applies. Selecting the \
             configured target is indistinguishable from selecting \
             nothing. A single-target build accepts exactly its own \
             triple, so the entry point is uniformly available \
             under the new LIBGCCJIT_ABI_39 tag; repeated \
             activation rides the switching machinery the \
             activation phase built — first activation caches the \
             target's globals, re-activation restores them.",
            "Compiling to an object file, a library or an \
             executable runs the gcc driver over the emitted \
             assembly, and the selection reaches that invocation \
             the same way: a selected secondary joins the driver's \
             argv as --target=, engaging the driver's own dispatch \
             — the captured spec set and the cross tool search. The \
             configured target's multilib default arguments, which \
             describe the configured target's multilib peers \
             (x86-64's -m64) and which another target's option \
             tables reject outright, stay with the configured \
             target.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        // The header's established "#ifdef LIBGCCJIT_HAVE_...  */"
        // comment convention trips the checker's comment-ending
        // heuristic.
        style_allowances: vec![
            "dot, space, space, end of comment",
        ],
    }
}

/// Commit 2: target switching within one process. Activation's GTY
/// root registration was deliberately once-per-process ("switching
/// back is a later phase's concern" — this is that phase): each
/// backend now registers its roots once and stays registered, so a
/// libgccjit process can activate one target after another.
fn target_switching_commit() -> CommitPlan {
    let roots_flags = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p11c2-roots-flags",
            concat!(
                "/* The backend whose GTY roots have been \
                 registered; roots register\n",
                "   once per process.  */\n",
                "static const struct target_backend \
                 *gt_roots_registered;\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Which backends' GTY roots have been registered; \
                 each registers\n",
                "   once and stays registered.  */\n",
                "static bool gt_roots_registered[ARRAY_SIZE \
                 (target_backend_registry)];\n",
            )
            .to_string(),
        ),
    };

    let roots_registration = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p11c2-roots-registration",
            r##"  /* Register the target's GTY roots the way plugin roots register.
     The primary carries no vector here; its roots live in the host
     root tables.  Re-activation (libgccjit) must not register a
     vector twice; switching back to a previously active backend is
     a later phase's concern.  */
  if (backend->gt_ggc_roots != NULL && gt_roots_registered != backend)
    {
      gcc_assert (gt_roots_registered == NULL);
      gt_roots_registered = backend;
      for (const struct ggc_root_tab *const *table
	     = backend->gt_ggc_roots;
	   *table != NULL; table++)
	ggc_register_root_tab (*table);
    }
"##,
        ),
        operation: Operation::Replace(
            r##"  /* Register the target's GTY roots the way plugin roots register.
     The primary carries no vector here; its roots live in the host
     root tables.  Each backend registers once and stays registered:
     a port's rooted statics are always valid addresses, so marking
     an inactive target's roots is safe, and switching targets in
     one process (libgccjit) needs every used target marked.  */
  if (backend->gt_ggc_roots != NULL)
    {
      unsigned int index = 0;
      while (target_backend_registry[index] != backend)
	index++;
      if (!gt_roots_registered[index])
	{
	  gt_roots_registered[index] = true;
	  for (const struct ggc_root_tab *const *table
		 = backend->gt_ggc_roots;
	       *table != NULL; table++)
	    ggc_register_root_tab (*table);
	}
    }
"##
            .to_string(),
        ),
    };

    let default_activation = Edit::Anchored {
        file: "gcc/toplev.cc".into(),
        anchor: Anchor::once(
            "p11c2-default-activation",
            r##"    const char *mt_triple = NULL;
    for (int i = 1; i < argc; i++)
      if (startswith (argv[i], "-fmulti-target="))
	mt_triple = argv[i] + strlen ("-fmulti-target=");
    if (mt_triple != NULL)
      activate_target_backend (mt_triple);
"##,
        ),
        operation: Operation::Replace(
            r##"    const char *mt_triple = NULL;
    for (int i = 1; i < argc; i++)
      if (startswith (argv[i], "-fmulti-target="))
	mt_triple = argv[i] + strlen ("-fmulti-target=");
    /* No selection means the primary — explicitly, because an
       earlier invocation in this process (libgccjit) may have
       activated another target.  */
    activate_target_backend (mt_triple != NULL
			     ? mt_triple
			     : target_backend_registry[0]->triple);
"##
            .to_string(),
        ),
    };

    let primary_mode_tables = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p11c2-primary-mode-tables",
            "CFLAGS-target-backend-def.o += \
             -DTARGET_BACKEND_PRIMARY_TRIPLE=\"\\\"$(target)\\\"\"\n",
        ),
        operation: Operation::Replace(
            concat!(
                "CFLAGS-target-backend-def.o += \
                 -DTARGET_BACKEND_PRIMARY_TRIPLE=\"\\\"$(target)\\\"\"\n",
                "ifneq ($(multi_target_tags),)\n",
                "# Switching back to the primary must reinstall its \
                 runtime mode\n",
                "# tables like any other activation: the host \
                 descriptor binds the\n",
                "# primary tag's blob (the primary tag is always the \
                 first).\n",
                "CFLAGS-target-backend-def.o += \\\n",
                "  -DMT_BACKEND_MODE_TABLES=mt_mode_tables_\
                 $(firstword $(multi_target_tags))\n",
                "endif\n",
            )
            .to_string(),
        ),
    };

    let owner_map_include = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p11c2-owner-map-include",
            concat!(
                "#include \"ggc.h\"\n",
                "#include \"mode-tables.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"ggc.h\"\n",
                "#include \"hash-map.h\"\n",
                "#include \"mode-tables.h\"\n",
            )
            .to_string(),
        ),
    };

    let owner_map_thunks = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p11c2-owner-map-thunks",
            concat!(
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
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* cfun->machine belongs to the port; the generated \
                 wrapper macros\n",
                "   of a multi-target build route its markers here \
                 (gengtype's\n",
                "   --mt-thunk).  The wrappers only call on non-null \
                 pointers, so a\n",
                "   port with no machine_function never arrives \
                 here.\n",
                "\n",
                "   Every registered backend's roots stay installed \
                 across\n",
                "   activations, so a collection can reach another \
                 target's\n",
                "   functions: each machine_function must be walked \
                 by the port\n",
                "   that laid it out, not by the active one.  The \
                 recorder notes\n",
                "   the allocating backend; a freed object's entry \
                 is overwritten\n",
                "   when the allocator reuses its address for a new\n",
                "   machine_function.  */\n",
                "\n",
                "static hash_map<void *, const struct target_backend \
                 *>\n",
                "  *mt_machine_function_owners;\n",
                "\n",
                "void\n",
                "mt_record_machine_function_owner (void *machine)\n",
                "{\n",
                "  if (mt_machine_function_owners == NULL)\n",
                "    mt_machine_function_owners\n",
                "      = new hash_map<void *, const struct \
                 target_backend *> ();\n",
                "  mt_machine_function_owners->put (machine, \
                 this_target_backend);\n",
                "}\n",
                "\n",
                "/* The backend whose init_machine_status allocated \
                 MACHINE; the\n",
                "   active backend when no record exists.  */\n",
                "\n",
                "static const struct target_backend *\n",
                "mt_machine_function_owner (void *machine)\n",
                "{\n",
                "  const struct target_backend **slot\n",
                "    = (mt_machine_function_owners != NULL\n",
                "       ? mt_machine_function_owners->get (machine) \
                 : NULL);\n",
                "  return slot != NULL ? *slot : \
                 this_target_backend;\n",
                "}\n",
                "\n",
                "void\n",
                "mt_active_ggc_mx_machine_function (void *x_p)\n",
                "{\n",
                "  const struct target_backend *owner\n",
                "    = mt_machine_function_owner (x_p);\n",
                "  gcc_assert (owner->x_ggc_mx_machine_function != \
                 NULL);\n",
                "  owner->x_ggc_mx_machine_function (x_p);\n",
                "}\n",
                "\n",
                "void\n",
                "mt_active_pch_nx_machine_function (void *x_p)\n",
                "{\n",
                "  const struct target_backend *owner\n",
                "    = mt_machine_function_owner (x_p);\n",
                "  gcc_assert (owner->x_pch_nx_machine_function != \
                 NULL);\n",
                "  owner->x_pch_nx_machine_function (x_p);\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let owner_declaration = Edit::Anchored {
        file: "gcc/target-registry.h".into(),
        anchor: Anchor::once(
            "p11c2-owner-declaration",
            concat!(
                "/* Make the backend built for a triplet the one the \
                 compiler\n",
                "   addresses; an unknown triplet is a fatal \
                 error.  */\n",
                "extern void activate_target_backend (const char \
                 *);\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "/* Make the backend built for a triplet the one the \
                 compiler\n",
                "   addresses; an unknown triplet is a fatal \
                 error.  */\n",
                "extern void activate_target_backend (const char \
                 *);\n",
                "\n",
                "/* Note the backend whose init_machine_status \
                 allocated a\n",
                "   machine_function; garbage collection walks the \
                 object with its\n",
                "   allocator's marker.  */\n",
                "extern void mt_record_machine_function_owner (void \
                 *);\n",
            )
            .to_string(),
        ),
    };

    let function_include = Edit::Anchored {
        file: "gcc/function.cc".into(),
        anchor: Anchor::once(
            "p11c2-function-include",
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"stringpool.h\"\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "#include \"target-backend.h\"\n",
                "#include \"target-registry.h\"\n",
                "#include \"stringpool.h\"\n",
            )
            .to_string(),
        ),
    };

    let function_record = Edit::Anchored {
        file: "gcc/function.cc".into(),
        anchor: Anchor::once(
            "p11c2-function-record",
            concat!(
                "  if (init_machine_status)\n",
                "    cfun->machine = (*init_machine_status) ();\n",
                "\n",
                "#if ENABLE_MULTI_TARGET\n",
                "  if (this_target_backend->x_override_abi_format != \
                 NULL)\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "  if (init_machine_status)\n",
                "    cfun->machine = (*init_machine_status) ();\n",
                "\n",
                "#if ENABLE_MULTI_TARGET\n",
                "  /* Garbage collection walks the object with its \
                 allocator's\n",
                "     marker; see \
                 mt_record_machine_function_owner.  */\n",
                "  if (cfun->machine != NULL)\n",
                "    mt_record_machine_function_owner \
                 (cfun->machine);\n",
                "\n",
                "  if (this_target_backend->x_override_abi_format != \
                 NULL)\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![roots_flags, roots_registration,
                    primary_mode_tables, owner_map_include,
                    owner_map_thunks, owner_declaration,
                    function_include, function_record,
                    default_activation],
        log: vec![
            LogEntry::new(
                "gcc/Makefile.in",
                None,
                "Bind the primary tag's mode tables into the host \
                 descriptor.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                None,
                "Include hash-map.h.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("gt_roots_registered"),
                "One flag per backend instead of a single \
                 registration.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("install_target_backend"),
                "Register each backend's roots once and keep them \
                 registered.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_machine_function_owners"),
                "New map; record each machine_function's allocating \
                 backend.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_ggc_mx_machine_function"),
                "Walk a machine_function with its owner's marker.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("mt_active_pch_nx_machine_function"),
                "Likewise.",
            ),
            LogEntry::new(
                "gcc/target-registry.h",
                Some("mt_record_machine_function_owner"),
                "Declare it.",
            ),
            LogEntry::new(
                "gcc/function.cc",
                None,
                "Include target-registry.h.",
            ),
            LogEntry::new(
                "gcc/function.cc",
                Some("allocate_struct_function"),
                "Record the new machine_function's owner.",
            ),
            LogEntry::new(
                "gcc/toplev.cc",
                Some("toplev::main"),
                "Activate the primary explicitly when nothing is \
                 selected.",
            ),
        ],
    };

    CommitPlan {
        slug: "p11-jit/2-target-switching".into(),
        title: "jit: allow switching targets within one process"
            .into(),
        body: vec![
            "Activation registered a target's GTY roots at most \
             once per process, asserting that no other target had \
             registered before — switching back was left to the \
             phase that needs it, and gcc_jit_context_set_target is \
             that phase: one libgccjit process activates one target \
             after another, once per context. Each backend now \
             registers its root vector the first time it becomes \
             active and stays registered. Keeping an inactive \
             target's roots registered is safe and deliberate: a \
             port's rooted statics are static storage, always valid \
             to mark, and whatever they still reference from an \
             earlier activation must survive precisely until the \
             target is activated again and reinitializes them. \
             Compilers that only ever activate one target per \
             process — every non-jit invocation — register exactly \
             what they did before. The pre-decode scan's other \
             blind spot closes with it: no -fmulti-target= used to \
             mean no activation at all, which a process that had \
             already switched would read as \"keep the previous \
             target\" — an unselected compilation must mean the \
             primary, so the scan now activates it explicitly.",
            "Two pre-switching assumptions surface once one process \
             activates target after target. The host descriptor \
             carried no mode tables — the primary's runtime tables \
             were its seeded natives, pristine in any process that \
             never activates anything else — so switching back to \
             the primary kept the previous secondary's tables, and \
             a default-target compilation after an m68k one looked \
             for a 16-bit float mode in a float chain that ends at \
             extended double. The descriptor now binds the primary \
             tag's blob, and re-activation reinstalls it like any \
             other activation; a process that never switches \
             installs values identical to its seed.",
            "Keeping every target's roots reachable has one \
             consequence for the collector: it can now find another \
             target's struct function objects, and cfun->machine is \
             laid out by the port that allocated it. The registry's \
             machine_function marker thunks used to dispatch on the \
             active backend, which walks a foreign object with the \
             wrong port's marker — or asserts, when the active port \
             has no machine_function of its own. \
             allocate_struct_function now records the allocating \
             backend of every machine_function, and the thunks walk \
             each object with its owner's marker. The record lives \
             in an ordinary hash table keyed by address: a freed \
             object's entry is dead weight until the allocator \
             reuses the address for a new machine_function, at \
             which point the recorder overwrites it.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

/// Commit 3: the jit.dg tests. jit.exp exposes a multi-target
/// compiler's secondary targets to the tests through the
/// environment (from -print-multi-targets); the two-contexts test
/// runs the A->B->A byte-compare, and the error test checks the
/// unknown-triple rejection under any build.
fn jit_tests_commit() -> CommitPlan {
    let exp_environment = Edit::Anchored {
        file: "gcc/testsuite/jit.dg/jit.exp".into(),
        anchor: Anchor::once(
            "p11c3-exp-environment",
            concat!(
                "global GCC_UNDER_TEST\n",
                "if ![info exists GCC_UNDER_TEST] {\n",
                "    set GCC_UNDER_TEST \"[find_gcc]\"\n",
                "}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "global GCC_UNDER_TEST\n",
                "if ![info exists GCC_UNDER_TEST] {\n",
                "    set GCC_UNDER_TEST \"[find_gcc]\"\n",
                "}\n",
                "\n",
                "# Expose a multi-target compiler's secondary \
                 targets to the tests;\n",
                "# the multi-target testcases skip themselves when \
                 the list is empty.\n",
                "set mt_result [remote_exec host \
                 \"$GCC_UNDER_TEST -print-multi-targets\"]\n",
                "set env(JIT_MULTI_TARGET_SECONDARIES) \"\"\n",
                "if { [lindex $mt_result 0] == 0 } {\n",
                "    set mt_list {}\n",
                "    foreach mt_line [split [lindex $mt_result 1] \
                 \"\\n\"] {\n",
                "\tset mt_line [string trim $mt_line]\n",
                "\tif { [regexp \
                 {^[A-Za-z0-9_]+(-[-A-Za-z0-9_.]+)+$} $mt_line] } \
                 {\n",
                "\t    lappend mt_list $mt_line\n",
                "\t}\n",
                "    }\n",
                "    if { [llength $mt_list] >= 2 } {\n",
                "\tset env(JIT_MULTI_TARGET_SECONDARIES) \\\n",
                "\t    [join [lrange $mt_list 1 end] \" \"]\n",
                "    }\n",
                "}\n",
            )
            .to_string(),
        ),
    };

    let two_contexts_test = Edit::NewFile {
        path: "gcc/testsuite/jit.dg/test-multi-target-two-contexts.c"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/\
             test-multi-target-two-contexts.c"
        )
        .to_string(),
    };
    let error_test = Edit::NewFile {
        path: "gcc/testsuite/jit.dg/test-multi-target-error.c".into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/test-multi-target-error.c"
        )
        .to_string(),
    };
    let longdouble_test = Edit::NewFile {
        path: "gcc/testsuite/jit.dg/test-multi-target-longdouble.c"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/\
             test-multi-target-longdouble.c"
        )
        .to_string(),
    };
    let reuse_context_test = Edit::NewFile {
        path: "gcc/testsuite/jit.dg/test-multi-target-reuse-context.c"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/\
             test-multi-target-reuse-context.c"
        )
        .to_string(),
    };
    let threads_test = Edit::NewFile {
        path: "gcc/testsuite/jit.dg/test-multi-target-threads.c"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/\
             test-multi-target-threads.c"
        )
        .to_string(),
    };
    let object_file_test = Edit::NewFile {
        path: "gcc/testsuite/jit.dg/test-multi-target-object-file.c"
            .into(),
        contents: include_str!(
            "../../templates/gcc/testsuite/\
             test-multi-target-object-file.c"
        )
        .to_string(),
    };

    let exp_pthread = Edit::Anchored {
        file: "gcc/testsuite/jit.dg/jit.exp".into(),
        anchor: Anchor::once(
            "p11c3-exp-pthread",
            concat!(
                "    # test-threads.c needs to be linked against \
                 pthreads\n",
                "    if {[string match \"*test-threads.c\" $prog]} \
                 {\n",
                "\tappend extra_tool_flags \" -lpthread\"\n",
                "    }\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "    # test-threads.c needs to be linked against \
                 pthreads\n",
                "    if {[string match \"*test-threads.c\" $prog]} \
                 {\n",
                "\tappend extra_tool_flags \" -lpthread\"\n",
                "    }\n",
                "\n",
                "    # ... as does test-multi-target-threads.c\n",
                "    if {[string match \
                 \"*test-multi-target-threads.c\" $prog]} {\n",
                "\tappend extra_tool_flags \" -lpthread\"\n",
                "    }\n",
            )
            .to_string(),
        ),
    };

    let exp_reproducers = Edit::Anchored {
        file: "gcc/testsuite/jit.dg/jit.exp".into(),
        anchor: Anchor::once(
            "p11c3-exp-reproducers",
            concat!(
                "    # We expect most testcases to generate a \
                 reproducer.\n",
                "    # The exceptions are the tutorials (which \
                 don't have a \"test-\"\n",
                "    # prefix), and test-threads.c and \
                 test-benchmark.c (which are each\n",
                "    # unique).\n",
                "    verbose \
                 \"is_testcase_meant_to_generate_a_reproducer: \
                 $name\"\n",
                "    if { [string match \"*test-*\" $name] } {\n",
                "\tif { [string match \"*test-threads.c\" $name] \
                 } {\n",
                "\t    return 0\n",
                "\t}\n",
                "\tif { [string match \"*test-benchmark.c\" \
                 $name] } {\n",
                "\t    return 0\n",
                "\t}\n",
            ),
        ),
        operation: Operation::Replace(
            concat!(
                "    # We expect most testcases to generate a \
                 reproducer.\n",
                "    # The exceptions are the tutorials (which \
                 don't have a \"test-\"\n",
                "    # prefix), test-threads.c and test-benchmark.c \
                 (which are each\n",
                "    # unique), and the multi-target tests (which \
                 drive their own\n",
                "    # contexts).\n",
                "    verbose \
                 \"is_testcase_meant_to_generate_a_reproducer: \
                 $name\"\n",
                "    if { [string match \"*test-*\" $name] } {\n",
                "\tif { [string match \"*test-threads.c\" $name] \
                 } {\n",
                "\t    return 0\n",
                "\t}\n",
                "\tif { [string match \"*test-benchmark.c\" \
                 $name] } {\n",
                "\t    return 0\n",
                "\t}\n",
                "\tif { [string match \"*test-multi-target-*.c\" \
                 $name] } {\n",
                "\t    return 0\n",
                "\t}\n",
            )
            .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![exp_environment, exp_reproducers, exp_pthread,
                    two_contexts_test, longdouble_test,
                    reuse_context_test, threads_test,
                    object_file_test, error_test],
        log: vec![
            LogEntry::new(
                "gcc/testsuite/jit.dg/jit.exp",
                None,
                "Expose the secondary targets to the tests; link \
                 the threads test against pthreads.",
            ),
            LogEntry::new(
                "gcc/testsuite/jit.dg/\
                 test-multi-target-two-contexts.c",
                None,
                "New test.",
            ),
            LogEntry::new(
                "gcc/testsuite/jit.dg/\
                 test-multi-target-longdouble.c",
                None,
                "New test.",
            ),
            LogEntry::new(
                "gcc/testsuite/jit.dg/\
                 test-multi-target-reuse-context.c",
                None,
                "New test.",
            ),
            LogEntry::new(
                "gcc/testsuite/jit.dg/\
                 test-multi-target-threads.c",
                None,
                "New test.",
            ),
            LogEntry::new(
                "gcc/testsuite/jit.dg/\
                 test-multi-target-object-file.c",
                None,
                "New test.",
            ),
            LogEntry::new(
                "gcc/testsuite/jit.dg/test-multi-target-error.c",
                None,
                "New test.",
            ),
        ],
    };

    CommitPlan {
        slug: "p11-jit/3-tests".into(),
        title: "testsuite: exercise libgccjit target selection".into(),
        body: vec![
            "The jit.dg harness learns about multi-target \
             compilers: jit.exp asks the driver under test for \
             -print-multi-targets and hands the secondary triplets \
             to the testcases through the environment, so the tests \
             never hardcode a configuration and skip themselves as \
             untested under a single-target build. The two-contexts \
             test is the state-bleed catcher: one process compiles \
             the same function for a secondary, for another target, \
             and for the first secondary again, and the first and \
             third outputs must be byte-identical — any state the \
             middle activation leaks into the third shows up as a \
             byte difference. Default-target compilations bracket \
             the sequence and must also match each other, so a \
             switch that disturbs the unselected primary shows up \
             the same way. The long double test aims the same \
             comparison at the sharpest shared state: x86-64 and \
             m68k both keep an 80-bit extended float in XFmode with \
             different layouts, installed at activation time, and a \
             leaked format means silently wrong constant bits, not \
             a crash. The reuse test retargets one context in \
             place: it builds the function once and compiles the \
             same recording three times with set_target calls in \
             between, so a retarget that stops steering a context \
             once it has compiled shows up as a middle output \
             identical to the first, and state leaked between \
             playbacks of one recording as a first-versus-third \
             byte difference. The threads test compiles from \
             concurrent threads, one per configured target with \
             the default target included, a fresh context per \
             iteration: libgccjit serializes the compilations \
             internally, but every interleaving of activations \
             must leave each thread's outputs byte-identical \
             across its iterations. Its workers never touch the \
             dejagnu harness, which is not thread-safe; they \
             record their results and the main thread reports \
             after joining. The object-file test drives the driver \
             leg: producing an object file runs the gcc driver over \
             the emitted assembly, which under a selection must \
             find the cross assembler rather than replay the \
             configured target's default arguments — the test \
             plants a fake prefixed assembler on PATH, so it never \
             depends on installed cross tools, and brackets the \
             secondary compilation with default-target ones, \
             catching a selection that leaks across the embedded \
             driver's runs. The error test checks the \
             unknown-triple rejection, which behaves identically \
             under any build: a single-target compiler accepts \
             exactly its own triple.",
        ]
        .into_iter()
        .map(|paragraph| paragraph.to_string())
        .collect(),
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
