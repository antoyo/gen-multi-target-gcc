	for (i = opt_low; i < opt_high; i++) {
		if (flag_set_p("SetByCombined", flags[i]))
			print "  false, /* frontend_set_" var_name(flags[i]) " */"
	}
}
if (have_target_block) {
	print "#if defined MT_GCC_OPTIONS_PAD && !defined GENERATOR_FILE"
	print "  {}, /* x_mt_target_opt_pad */"
	print "#endif"
}
print "};"
