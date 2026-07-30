

/* Print one shared mode table as a global under its machmode.h
   qualifier macro, with TARGET's values at the union numbering.  */

static void
emit_core_table (const char *qualifier, const char *type,
		 const char *name, size_t target, const char *filler,
		 std::string (*row) (size_t, size_t))
{
  printf ("\n%s %s %s[NUM_MACHINE_MODES] =\n{\n", qualifier, type, name);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      std::string text;
      if (filler == NULL || union_modes[i].per_target[target].present)
	text = row (i, target);
      else
	text = filler;
      printf ("  %s,\t\t/* %s */\n", text.c_str (),
	      union_modes[i].name.c_str ());
    }
  printf ("};\n");
}

/* Emit the insn-modes.cc of a multi-target build: every shared table
   at the union numbering, holding TARGET_NAME's — the primary's —
   values, none of it const; the primary's runtime adjustments are
   appended by the build from its own genmodes.  */

static void
emit_core_tables (const std::string &target_name)
{
  size_t target = target_names.size ();
  for (size_t i = 0; i < target_names.size (); i++)
    if (target_names[i] == target_name)
      target = i;
  if (target == target_names.size ())
    fatal ("%s is not one of the dumped targets", target_name.c_str ());

  printf ("/* Generated automatically by genmodes-merge from the mode"
	  " tables of:");
  for (size_t i = 0; i < target_names.size (); i++)
    printf (" %s", target_names[i].c_str ());
  printf (".\n   The shared tables at the union mode numbering, with"
	  " the values of\n   the primary target, %s.  */\n\n",
	  target_name.c_str ());
  printf ("#include \"config.h\"\n"
	  "#include \"system.h\"\n"
	  "#include \"coretypes.h\"\n"
	  "#include \"tm.h\"\n"
	  "#include \"real.h\"\n");
  puts ("\n#define MODE_MASK(m) \\\n"
	"  ((m) >= HOST_BITS_PER_WIDE_INT) \\\n"
	"   ? HOST_WIDE_INT_M1U \\\n"
	"   : (HOST_WIDE_INT_1U << (m)) - 1");

  printf ("\nconst char *const mode_name[NUM_MACHINE_MODES] =\n{\n");
  for (size_t i = 0; i < union_modes.size (); i++)
    printf ("  \"%s\",\n", union_modes[i].name.c_str ());
  printf ("};\n");

  printf ("\nconst unsigned char mode_class[NUM_MACHINE_MODES] =\n{\n");
  for (size_t i = 0; i < union_modes.size (); i++)
    printf ("  %s,\t\t/* %s */\n",
	    mode_class_names[union_modes[i].cl],
	    union_modes[i].name.c_str ());
  printf ("};\n");

  emit_core_table ("CONST_MODE_PRECISION", "poly_uint16",
		   "mode_precision", target, NULL, precision_row);
  emit_core_table ("CONST_MODE_SIZE", "poly_uint16", "mode_size",
		   target, NULL, size_row);
  emit_core_table ("CONST_MODE_NUNITS", "poly_uint16", "mode_nunits",
		   target, NULL, nunits_row);
  emit_core_table ("CONST_MODE_WIDER", "unsigned short", "mode_next",
		   target, "E_VOIDmode", next_row);
  emit_core_table ("CONST_MODE_WIDER", "unsigned short", "mode_wider",
		   target, "E_VOIDmode", wider_row);
  emit_core_table ("CONST_MODE_WIDER", "unsigned short",
		   "mode_2xwider", target, "E_VOIDmode", wider_2x_row);
  emit_core_table ("CONST_MODE_INNER", "unsigned short", "mode_inner",
		   target, "E_VOIDmode", inner_row);
  emit_core_table ("CONST_MODE_UNIT_SIZE", "unsigned char",
		   "mode_unit_size", target, NULL, unit_size_row);
  emit_core_table ("CONST_MODE_UNIT_PRECISION", "unsigned short",
		   "mode_unit_precision", target, NULL,
		   unit_precision_row);
  emit_core_table ("CONST_MODE_COMPLEX", "unsigned short",
		   "mode_complex", target, "E_VOIDmode", complex_row);
  emit_core_table ("CONST_MODE_MASK", "unsigned HOST_WIDE_INT",
		   "mode_mask_array", target, NULL, mask_row);
  emit_core_table ("CONST_MODE_IBIT", "unsigned char", "mode_ibit",
		   target, NULL, ibit_row);
  emit_core_table ("CONST_MODE_FBIT", "unsigned char", "mode_fbit",
		   target, NULL, fbit_row);
  emit_core_table ("CONST_MODE_BASE_ALIGN", "unsigned short",
		   "mode_base_align", target, "0", base_align_row);

  printf ("\nunsigned char mode_present[NUM_MACHINE_MODES] =\n{\n");
  for (size_t i = 0; i < union_modes.size (); i++)
    printf ("  %u,\t\t/* %s */\n",
	    union_modes[i].per_target[target].present ? 1 : 0,
	    union_modes[i].name.c_str ());
  printf ("};\n");

  printf ("\nCONST_MODE_NARROWEST unsigned short"
	  " class_narrowest_mode[MAX_MODE_CLASS] =\n{\n");
  for (int c = 0; c < MAX_MODE_CLASS; c++)
    {
      std::string narrowest ("-");
      /* genmodes never counts a boolean mode as a class's narrowest,
	 keeping BImode out of the MODE_INT iteration range.  */
      for (size_t i = 0; i < union_modes.size (); i++)
	if (union_modes[i].cl == c
	    && union_modes[i].per_target[target].present
	    && !union_modes[i].per_target[target].boolean_flag)
	  {
	    narrowest = union_modes[i].name;
	    break;
	  }
      printf ("  %s,\t\t/* %s */\n", mode_reference (narrowest).c_str (),
	      mode_class_names[c]);
    }
  printf ("};\n");

  printf ("\nconst struct real_format *\n"
	  "  real_format_for_mode[NUM_MODE_FLOAT"
	  " + NUM_MODE_DECIMAL_FLOAT] =\n{\n");
  for (int c = 0; c < MAX_MODE_CLASS; c++)
    {
      if (c != MODE_FLOAT && c != MODE_DECIMAL_FLOAT)
	continue;
      for (size_t i = 0; i < union_modes.size (); i++)
	{
	  if (union_modes[i].cl != c)
	    continue;
	  const target_mode &record = union_modes[i].per_target[target];
	  if (record.present && record.format != "-"
	      && record.format != "0")
	    printf ("  &%s,\t\t/* %s */\n", record.format.c_str (),
		    union_modes[i].name.c_str ());
	  else
	    printf ("  0,\t\t/* %s */\n", union_modes[i].name.c_str ());
	}
    }
  printf ("};\n");

  /* One row per union mode any target gives an int_n; the primary's
     own entries carry its values, the rest stay zero and the target
     hook keeps them disabled.  */
  printf ("\nconst int_n_data_t int_n_data[] =\n{\n");
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      bool any = false;
      for (size_t t = 0; t < target_names.size (); t++)
	if (union_modes[i].per_target[t].present
	    && union_modes[i].per_target[t].int_n)
	  any = true;
      if (!any)
	continue;
      const target_mode &record = union_modes[i].per_target[target];
      if (record.present && record.int_n)
	printf ("  { %u, { E_%smode } },\t\t/* %s */\n", record.int_n,
		union_modes[i].name.c_str (),
		union_modes[i].name.c_str ());
      else
	printf ("  { 0, { E_VOIDmode } },\t\t/* %s */\n",
		union_modes[i].name.c_str ());
    }
  printf ("};\n");
  printf ("\n#undef MODE_MASK\n");
}
