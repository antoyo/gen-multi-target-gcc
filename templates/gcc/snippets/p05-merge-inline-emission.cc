/* Union-wide property variance, for the CONST_MODE_* defines and the
   inline fast paths.  */

struct union_variance
{
  bool nunits;
  bool bytesize;
  bool alignment;
  bool ibit;
  bool fbit;
};

static union_variance
compute_union_variance (void)
{
  union_variance variance = union_variance ();
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      std::string variants = variant_properties (union_modes[i]);
      if (variants.find ("ncomponents") != std::string::npos
	  || variants.find ("precision") != std::string::npos)
	variance.nunits = true;
      if (variants.find ("bytesize") != std::string::npos)
	variance.bytesize = true;
      if (variants.find ("alignment") != std::string::npos)
	variance.alignment = true;
      if (variants.find ("ibit") != std::string::npos)
	variance.ibit = true;
      if (variants.find ("fbit") != std::string::npos)
	variance.fbit = true;
    }
  return variance;
}

/* The union index of NAME, which must exist.  */

static size_t
union_index_of (const std::string &name)
{
  std::map<std::string, size_t>::iterator found
    = union_index_by_name.find (name);
  if (found == union_index_by_name.end ())
    fatal ("mode %s is not in the union", name.c_str ());
  return found->second;
}

/* The union index of the mode that MODE_INDEX's unit size and
   precision come from for TARGET: the component, except that
   MODE_PARTIAL_INT modes are their own unit, as in genmodes.cc.  */

static size_t
unit_index (size_t mode_index, size_t target)
{
  const union_mode &mode = union_modes[mode_index];
  const target_mode &record = mode.per_target[target];
  if (mode.cl != MODE_PARTIAL_INT && record.component != "-")
    return union_index_of (record.component);
  return mode_index;
}

/* True if MODE_INDEX's byte size is adjusted at run time for TARGET:
   directly, through a unit count adjustment, or through a size
   adjustment of its component — the propagation to containing modes
   of genmodes.cc's emit_mode_size_inline.  */

static bool
bytesize_adjusted_p (size_t mode_index, size_t target)
{
  const union_mode &mode = union_modes[mode_index];
  const target_mode &record = mode.per_target[target];
  if (!record.present)
    return false;
  if (record.adjusted_bytesize || record.adjusted_nunits)
    return true;
  if (record.component != "-")
    {
      size_t component = union_index_of (record.component);
      if (union_modes[component].per_target[target].adjusted_bytesize)
	return true;
    }
  return false;
}

/* Emit the shared head of one inline accessor: RESULT_TYPE
   FUNCTION_NAME, falling back to the table declared as TABLE_EXTERN.  */

static void
emit_inline_head (const char *result_type, const char *function_name,
		  const std::string &table_extern, bool with_assert)
{
  printf ("#ifdef __cplusplus\n"
	  "inline __attribute__((__always_inline__))\n"
	  "#else\n"
	  "extern __inline__ __attribute__((__always_inline__,"
	  " __gnu_inline__))\n"
	  "#endif\n"
	  "%s\n"
	  "%s (machine_mode mode)\n"
	  "{\n"
	  "  extern %s[NUM_MACHINE_MODES];\n", result_type, function_name,
	  table_extern.c_str ());
  if (with_assert)
    printf ("  gcc_assert (mode >= 0 && mode < NUM_MACHINE_MODES);\n");
  printf ("  switch (mode)\n    {\n");
}

/* Emit the shared tail: the fall back to TABLE_NAME.  */

static void
emit_inline_tail (const char *table_name)
{
  printf ("    default: return %s[mode];\n    }\n}\n\n", table_name);
}

/* Emit the union insn-modes-inline.h, mirroring genmodes.cc's
   emit_insn_modes_inline_h.  A mode gets an inline fast path only when
   every contributing target computes the same value and none adjusts
   it at run time; everything else falls back to the table, which
   activation fills with the active target's values.  */

static void
emit_union_inline_header (void)
{
  union_variance variance = compute_union_variance ();

  printf ("/* Generated automatically by genmodes-merge from the mode"
	  " tables of:");
  for (size_t target = 0; target < target_names.size (); target++)
    printf (" %s", target_names[target].c_str ());
  printf (".  */\n\n#ifndef GCC_INSN_MODES_INLINE_H\n"
	  "#define GCC_INSN_MODES_INLINE_H\n"
	  "\n#if !defined (USED_FOR_TARGET) && GCC_VERSION >= 4001\n\n");

  std::string table_extern
    (variance.bytesize || variance.nunits ? "" : "const ");
  table_extern += "poly_uint16 mode_size";
  emit_inline_head ("poly_uint16", "mode_size_inline", table_extern, true);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      bool can_inline = true, first = true;
      unsigned int value = 0;
      for (size_t target = 0; target < target_names.size (); target++)
	{
	  const target_mode &record = union_modes[i].per_target[target];
	  if (!record.present)
	    continue;
	  if (bytesize_adjusted_p (i, target))
	    can_inline = false;
	  if (first)
	    value = record.bytesize;
	  else if (value != record.bytesize)
	    can_inline = false;
	  first = false;
	}
      if (can_inline)
	printf ("    case E_%smode: return %u;\n",
		union_modes[i].name.c_str (), value);
    }
  emit_inline_tail ("mode_size");

  table_extern = variance.nunits ? "" : "const ";
  table_extern += "poly_uint16 mode_nunits";
  emit_inline_head ("poly_uint16", "mode_nunits_inline", table_extern, false);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      bool can_inline = true, first = true;
      unsigned int value = 0;
      for (size_t target = 0; target < target_names.size (); target++)
	{
	  const target_mode &record = union_modes[i].per_target[target];
	  if (!record.present)
	    continue;
	  if (record.adjusted_nunits)
	    can_inline = false;
	  if (first)
	    value = record.ncomponents;
	  else if (value != record.ncomponents)
	    can_inline = false;
	  first = false;
	}
      if (can_inline)
	printf ("    case E_%smode: return %u;\n",
		union_modes[i].name.c_str (), value);
    }
  emit_inline_tail ("mode_nunits");

  table_extern = "const unsigned short mode_inner";
  emit_inline_head ("unsigned short", "mode_inner_inline", table_extern,
		    true);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      bool can_inline = true, first = true;
      std::string inner;
      for (size_t target = 0; target < target_names.size (); target++)
	{
	  const target_mode &record = union_modes[i].per_target[target];
	  if (!record.present)
	    continue;
	  std::string unit = union_modes[unit_index (i, target)].name;
	  if (first)
	    inner = unit;
	  else if (inner != unit)
	    can_inline = false;
	  first = false;
	}
      if (can_inline)
	printf ("    case E_%smode: return E_%smode;\n",
		union_modes[i].name.c_str (), inner.c_str ());
    }
  emit_inline_tail ("mode_inner");

  table_extern = "CONST_MODE_UNIT_SIZE unsigned char mode_unit_size";
  emit_inline_head ("unsigned char", "mode_unit_size_inline", table_extern,
		    true);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      bool can_inline = true, first = true;
      unsigned int value = 0;
      for (size_t target = 0; target < target_names.size (); target++)
	{
	  const target_mode &record = union_modes[i].per_target[target];
	  if (!record.present)
	    continue;
	  size_t unit = unit_index (i, target);
	  if (bytesize_adjusted_p (unit, target))
	    can_inline = false;
	  unsigned int unit_size
	    = union_modes[unit].per_target[target].bytesize;
	  if (first)
	    value = unit_size;
	  else if (value != unit_size)
	    can_inline = false;
	  first = false;
	}
      if (can_inline)
	printf ("    case E_%smode: return %u;\n",
		union_modes[i].name.c_str (), value);
    }
  emit_inline_tail ("mode_unit_size");

  table_extern = "const unsigned short mode_unit_precision";
  emit_inline_head ("unsigned short", "mode_unit_precision_inline",
		    table_extern, true);
  for (size_t i = 0; i < union_modes.size (); i++)
    {
      bool can_inline = true, first = true;
      std::string value;
      for (size_t target = 0; target < target_names.size (); target++)
	{
	  const target_mode &record = union_modes[i].per_target[target];
	  if (!record.present)
	    continue;
	  const target_mode &unit
	    = union_modes[unit_index (i, target)].per_target[target];
	  char text[32];
	  if (unit.precision != (unsigned int) -1)
	    snprintf (text, sizeof text, "%u", unit.precision);
	  else
	    snprintf (text, sizeof text, "%u*BITS_PER_UNIT", unit.bytesize);
	  if (first)
	    value = text;
	  else if (value != text)
	    can_inline = false;
	  first = false;
	}
      if (can_inline)
	printf ("    case E_%smode: return %s;\n",
		union_modes[i].name.c_str (), value.c_str ());
    }
  emit_inline_tail ("mode_unit_precision");

  puts ("#endif /* GCC_VERSION >= 4001 */");
  puts ("\n#endif /* insn-modes-inline.h */");
}

