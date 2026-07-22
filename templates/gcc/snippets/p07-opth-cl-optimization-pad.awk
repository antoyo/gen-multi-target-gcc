print "  /* " n_opt_explicit " members */";
print "  unsigned HOST_WIDE_INT explicit_mask[" int ((n_opt_explicit + 63) / 64) "];";

if (have_target_block) {
	print "#ifdef MT_CL_OPTIMIZATION_PAD";
	print "  /* Pads this target's members out to the largest";
	print "     cl_optimization layout in this multi-target build.  */";
	print "  char x_mt_target_opt_pad[MT_CL_OPTIMIZATION_PAD];";
	print "#endif";
}
print "};";
if (have_target_block) {
	print "#ifdef MT_CL_OPTIMIZATION_TOTAL";
	print "STATIC_ASSERT (sizeof (struct cl_optimization)";
	print "	       == MT_CL_OPTIMIZATION_TOTAL);";
	print "#endif";
}
print "";
