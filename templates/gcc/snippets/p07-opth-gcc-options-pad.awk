if (have_target_block) {
	print "#if defined MT_GCC_OPTIONS_PAD && !defined GENERATOR_FILE"
	print "  /* Pads this target's block out to the largest gcc_options"
	print "     layout in this multi-target build.  */"
	print "  char x_mt_target_opt_pad[MT_GCC_OPTIONS_PAD];"
	print "#endif"
}
print "#ifndef GENERATOR_FILE"
print "};"
print "extern struct gcc_options global_options;"
print "extern const struct gcc_options global_options_init;"
print "extern struct gcc_options global_options_set;"
print "#define target_flags_explicit global_options_set.x_target_flags"
if (have_target_block) {
	print "#ifdef MT_GCC_OPTIONS_TOTAL"
	print "STATIC_ASSERT (sizeof (struct gcc_options)"
	print "	       == MT_GCC_OPTIONS_TOTAL);"
	print "#endif"
}
print "#endif"
