  /* In a multi-target build, rename the routine into the target's
     symbol namespace first.  A subroutine's macro lands in
     insn-recog.h, which every insn-recog file includes; a root
     routine's macro precedes its definition.  */
  if (mt_prefix && (in_header || proc_id == 0))
    switch (os->type)
      {
      case RECOG:
	if (proc_id)
	  fprintf (f, "#define recog_%d %srecog_%d\n",
		   proc_id, mt_prefix, proc_id);
	else
	  fprintf (f, "#define recog %srecog\n", mt_prefix);
	break;

      case SPLIT:
	if (proc_id)
	  fprintf (f, "#define split_%d %ssplit_%d\n",
		   proc_id, mt_prefix, proc_id);
	else
	  fprintf (f, "#define split_insns %ssplit_insns\n", mt_prefix);
	break;

      case PEEPHOLE2:
	if (proc_id)
	  fprintf (f, "#define peephole2_%d %speephole2_%d\n",
		   proc_id, mt_prefix, proc_id);
	else
	  fprintf (f, "#define peephole2_insns %speephole2_insns\n",
		   mt_prefix);
	break;

      default:
	gcc_unreachable ();
      }

