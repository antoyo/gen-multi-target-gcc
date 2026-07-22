
# A multi-target build pads the option structures out to the largest
# enabled target's layout; mt-options-pad.h carries the pads.  The
# genmt-optsize probe measures the structures without the padding.
if (have_target_block) {
	print "#ifndef MT_OPT_SIZE_PROBE"
	print "#include \"mt-options-pad.h\""
	print "#endif"
	print ""
}
