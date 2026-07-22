for (i = 0; i < n_target_explicit_mask; i++) {
	print "  " var_target_explicit_mask[i] ";";
}

if (have_target_block) {
	print "#ifdef MT_CL_TARGET_OPTION_PAD";
	print "  /* Pads this target's members out to the largest";
	print "     cl_target_option layout in this multi-target build.  */";
	print "  char x_mt_target_opt_pad[MT_CL_TARGET_OPTION_PAD];";
	print "#endif";
}
print "};";
if (have_target_block) {
	print "#ifdef MT_CL_TARGET_OPTION_TOTAL";
	print "STATIC_ASSERT (sizeof (struct cl_target_option)";
	print "	       == MT_CL_TARGET_OPTION_TOTAL);";
	print "#endif";
}
print "";
print "";
