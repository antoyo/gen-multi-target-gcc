/* The enabled and preferred_for_* attributes return an int on some
   targets and a target-specific enum on others; these wrappers give
   the descriptor a uniform signature.  */

#if HAVE_ATTR_enabled
static int
get_attr_enabled_int (rtx_insn *insn)
{
  return get_attr_enabled (insn);
}
#endif

#if HAVE_ATTR_preferred_for_size
static int
get_attr_preferred_for_size_int (rtx_insn *insn)
{
  return get_attr_preferred_for_size (insn);
}
#endif

#if HAVE_ATTR_preferred_for_speed
static int
get_attr_preferred_for_speed_int (rtx_insn *insn)
{
  return get_attr_preferred_for_speed (insn);
}
#endif

