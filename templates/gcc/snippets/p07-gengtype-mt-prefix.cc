

/* In a multi-target build, each enabled target runs gengtype in
   plugin mode over the target's own GTY-carrying sources, and two
   targets routinely define markers under one name — every port
   names its per-function state machine_function.  Renaming every
   marker procedure this output defines with the target's prefix
   lets the outputs coexist in one binary; the markers the read-in
   state owns keep their names, so the output still reaches the
   shared marking routines.  */

static void
write_mt_prefix_defines (outf_p plugin_header, type_p structures_list)
{
  type_p s;

  oprintf (plugin_header, "\n/* Renames of the marker procedures "
	   "defined here; see --mt-prefix.  */\n");
  for (s = structures_list; s; s = s->next)
    if ((s->gc_used == GC_POINTED_TO || s->gc_used == GC_MAYBE_POINTED_TO)
	&& !s->u.s.base_class)
      {
	options_p opt;

	if (s->u.s.line.file == NULL)
	  continue;
	/* A target's redefinition of a type the state already holds
	   splits it into per-language variants; the rename applies
	   when any variant's definition lands here.  */
	if (s->kind == TYPE_LANG_STRUCT)
	  {
	    type_p ss;
	    for (ss = s->u.s.lang_struct; ss; ss = ss->next)
	      if (get_output_file_for_structure (ss) == plugin_header)
		break;
	    if (ss == NULL)
	      continue;
	  }
	else if (get_output_file_for_structure (s) != plugin_header)
	  continue;
	for (opt = s->u.s.opt; opt; opt = opt->next)
	  if (strcmp (opt->name, "ptr_alias") == 0)
	    break;
	if (opt)
	  continue;

	const char *s_id_for_tag = filter_type_name (s->u.s.tag);
	oprintf (plugin_header, "#define gt_ggc_mx_%s %sgt_ggc_mx_%s\n",
		 s_id_for_tag, mt_prefix_string, s_id_for_tag);
	if (s_id_for_tag != s->u.s.tag)
	  free (const_cast<char *> (s_id_for_tag));
      }
}
