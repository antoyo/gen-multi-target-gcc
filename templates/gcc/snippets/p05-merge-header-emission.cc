/* True if MODE is a boolean mode (for the first target that has
   it; divergence shows up in the report as a non-uniform boolean
   property).  */

static bool
boolean_mode_p (const union_mode &mode)
{
  for (size_t target = 0; target < target_names.size (); target++)
    if (mode.per_target[target].present)
      return mode.per_target[target].boolean_flag != 0;
  return false;
}

/* The machmode.h wrapper class for modes of class CL, as in
   genmodes.cc's get_mode_class.  */

static const char *
wrapper_class (int cl)
{
  switch (cl)
    {
    case MODE_INT:
    case MODE_PARTIAL_INT:
      return "scalar_int_mode";

    case MODE_FRACT:
    case MODE_UFRACT:
    case MODE_ACCUM:
    case MODE_UACCUM:
      return "scalar_mode";

    case MODE_FLOAT:
    case MODE_DECIMAL_FLOAT:
      return "scalar_float_mode";

    case MODE_COMPLEX_INT:
    case MODE_COMPLEX_FLOAT:
      return "complex_mode";

    default:
      return NULL;
    }
}

/* Emit the union insn-modes.h, mirroring genmodes.cc's
   emit_insn_modes_h.  The union enum is laid out class-major, with
   every class's modes in order of first appearance across the dumps,
   so the primary target's layout leads and later targets append.  */

static void
emit_union_header (void)
{
  printf ("/* Generated automatically by genmodes-merge from the mode"
	  " tables of:");
  for (size_t target = 0; target < target_names.size (); target++)
    printf (" %s", target_names[target].c_str ());
  printf (".  */\n\n#ifndef GCC_INSN_MODES_H\n#define GCC_INSN_MODES_H\n"
	  "\nenum machine_mode\n{\n");

  for (size_t i = 0; i < union_modes.size (); i++)
    {
      const union_mode &mode = union_modes[i];
      int count = printf ("  E_%smode,", mode.name.c_str ());
      printf ("%*s/*", count < 27 ? 27 - count : 1, "");
      for (size_t target = 0; target < target_names.size (); target++)
	if (mode.per_target[target].present)
	  printf (" %s", target_names[target].c_str ());
      printf (" */\n");
      printf ("#define HAVE_%smode\n", mode.name.c_str ());
      printf ("#ifdef USE_ENUM_MODES\n");
      printf ("#define %smode E_%smode\n", mode.name.c_str (),
	      mode.name.c_str ());
      printf ("#else\n");
      if (const char *wrapper = wrapper_class (mode.cl))
	printf ("#define %smode (%s ((%s::from_int) E_%smode))\n",
		mode.name.c_str (), wrapper, wrapper, mode.name.c_str ());
      else
	printf ("#define %smode ((void) 0, E_%smode)\n",
		mode.name.c_str (), mode.name.c_str ());
      printf ("#endif\n");
    }

  puts ("  MAX_MACHINE_MODE,\n");

  for (int c = 0; c < MAX_MODE_CLASS; c++)
    {
      /* Find the class's slice and check that its boolean modes lead
	 it; they get their own range, as in genmodes.cc (see the
	 MIN_MODE_INT comment there).  */
      size_t first = 0, last = 0;
      bool have_modes = false, saw_non_boolean = false;
      for (size_t i = 0; i < union_modes.size (); i++)
	{
	  if (union_modes[i].cl != c)
	    continue;
	  if (!have_modes)
	    first = i;
	  have_modes = true;
	  last = i;
	  if (boolean_mode_p (union_modes[i]))
	    {
	      if (saw_non_boolean)
		fatal ("boolean mode %s does not lead its class",
		       union_modes[i].name.c_str ());
	    }
	  else
	    saw_non_boolean = true;
	}

      if (have_modes && boolean_mode_p (union_modes[first]))
	{
	  size_t last_boolean = first;
	  printf ("  MIN_MODE_BOOL = E_%smode,\n",
		  union_modes[first].name.c_str ());
	  while (first <= last && boolean_mode_p (union_modes[first]))
	    {
	      last_boolean = first;
	      first++;
	    }
	  printf ("  MAX_MODE_BOOL = E_%smode,\n\n",
		  union_modes[last_boolean].name.c_str ());
	  if (first > last)
	    have_modes = false;
	}

      if (have_modes)
	printf ("  MIN_%s = E_%smode,\n  MAX_%s = E_%smode,\n\n",
		mode_class_names[c], union_modes[first].name.c_str (),
		mode_class_names[c], union_modes[last].name.c_str ());
      else
	printf ("  MIN_%s = E_VOIDmode,\n  MAX_%s = E_VOIDmode,\n\n",
		mode_class_names[c], mode_class_names[c]);
    }

  puts ("  NUM_MACHINE_MODES = MAX_MACHINE_MODE\n};\n");

  for (int c = 0; c < MAX_MODE_CLASS; c++)
    {
      bool have_modes = false;
      for (size_t i = 0; i < union_modes.size (); i++)
	if (union_modes[i].cl == c)
	  have_modes = true;
      printf ("#define NUM_%s ", mode_class_names[c]);
      if (have_modes)
	printf ("(MAX_%s - MIN_%s + 1)\n", mode_class_names[c],
		mode_class_names[c]);
      else
	printf ("0\n");
    }
  printf ("\n");

  /* A property is constant only if no target adjusts it at run time
     and the targets agree on it, since activation installs the active
     target's values.  */
  bool nunits_variant = false, bytesize_variant = false;
  bool alignment_variant = false, ibit_variant = false;
  bool fbit_variant = false;
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      std::string variants = variant_properties (union_modes[i]);
      if (variants.find ("ncomponents") != std::string::npos
	  || variants.find ("precision") != std::string::npos)
	nunits_variant = true;
      if (variants.find ("bytesize") != std::string::npos)
	bytesize_variant = true;
      if (variants.find ("alignment") != std::string::npos)
	alignment_variant = true;
      if (variants.find ("ibit") != std::string::npos)
	ibit_variant = true;
      if (variants.find ("fbit") != std::string::npos)
	fbit_variant = true;
    }
  printf ("#define CONST_MODE_NUNITS%s\n", nunits_variant ? "" : " const");
  printf ("#define CONST_MODE_PRECISION%s\n", nunits_variant ? "" : " const");
  printf ("#define CONST_MODE_SIZE%s\n",
	  bytesize_variant || nunits_variant ? "" : " const");
  printf ("#define CONST_MODE_UNIT_SIZE%s\n", bytesize_variant ? "" : " const");
  printf ("#define CONST_MODE_BASE_ALIGN%s\n",
	  alignment_variant ? "" : " const");
  printf ("#define CONST_MODE_IBIT%s\n", ibit_variant ? "" : " const");
  printf ("#define CONST_MODE_FBIT%s\n", fbit_variant ? "" : " const");
  printf ("#define CONST_MODE_MASK%s\n", nunits_variant ? "" : " const");

  printf ("\n#define BITS_PER_UNIT (%u)\n", bits_per_unit_param);
  printf ("#define MAX_BITSIZE_MODE_ANY_INT %u\n",
	  max_bitsize_any_int_param);
  printf ("#define MAX_BITSIZE_MODE_ANY_MODE %u\n",
	  max_bitsize_any_mode_param);

  unsigned int int_n_entries = 0;
  for (size_t i = 0; i < union_modes.size (); i++)
    for (size_t target = 0; target < target_names.size (); target++)
      if (union_modes[i].per_target[target].present
	  && union_modes[i].per_target[target].int_n)
	{
	  int_n_entries++;
	  break;
	}
  printf ("#define NUM_INT_N_ENTS %u\n", int_n_entries);
  printf ("#define NUM_POLY_INT_COEFFS %u\n", poly_int_coeffs_param);

  puts ("\n#endif /* insn-modes.h */");
}

