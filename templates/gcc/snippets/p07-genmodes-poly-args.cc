  int i;
  for (i = 1; i < argc; i++)
    if (!strcmp (argv[i], "-h"))
      gen_header = true;
    else if (!strcmp (argv[i], "-i"))
      gen_inlines = true;
    else if (!strcmp (argv[i], "-m"))
      gen_min = true;
    else if (!strcmp (argv[i], "-X"))
      gen_dump = true;
    else if (startswith (argv[i], "--mt-poly-coeffs="))
      {
	poly_coeffs = atoi (argv[i] + strlen ("--mt-poly-coeffs="));
	mt_poly_override = true;
      }
    else
      {
	error ("usage: %s [-h|-i|-m|-X] [--mt-poly-coeffs=<n>] > file",
	       progname);
	return FATAL_EXIT_CODE;
      }

  if (mt_poly_override
      && (poly_coeffs < NUM_POLY_INT_COEFFS || poly_coeffs > 2))
    {
      error ("--mt-poly-coeffs must cover the native count");
      return FATAL_EXIT_CODE;
    }
