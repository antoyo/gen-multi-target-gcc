
  /* Plugin files can redefine a type the read-in state already
     holds — each port defines its own machine_function — and the
     state's mark then stops the walk before the redefinition's own
     field types are reached.  Re-walk every marked type the plugin
     output owns, so that the types only the redefinition uses are
     marked and emitted with it.  */
  if (plugin_output)
    for (type_p s = structures; s; s = s->next)
      {
	if (!union_or_struct_p (s) || s->gc_used == GC_UNUSED)
	  continue;
	enum gc_used_enum mt_level = s->gc_used;
	if (s->kind == TYPE_LANG_STRUCT)
	  {
	    for (type_p ss = s->u.s.lang_struct; ss; ss = ss->next)
	      if (get_output_file_for_structure (ss) == plugin_output)
		{
		  ss->gc_used = GC_UNUSED;
		  set_gc_used_type (ss, mt_level);
		}
	  }
	else if (get_output_file_for_structure (s) == plugin_output)
	  {
	    s->gc_used = GC_UNUSED;
	    set_gc_used_type (s, mt_level);
	  }
      }
