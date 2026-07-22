

/* Print a poly_int initializer with poly_coeffs coefficients: FMT
   formats VALUE as the constant coefficient, the others are zero,
   and TAG names the mode in the trailing comment.  */
static void
tagged_poly_printf (const char *fmt, unsigned int value, const char *tag)
{
  unsigned int i;
  int count = printf ("  { ");
  count += printf (fmt, value);
  for (i = 1; i < poly_coeffs; i++)
    count += printf (", 0");
  count += printf (" },");
  printf ("%*s/* %s */\n", 27 - count, "", tag);
}
