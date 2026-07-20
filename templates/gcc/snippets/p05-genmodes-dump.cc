/* Dump the complete mode table in a stable line-oriented form, for
   the multi-target mode-table merge.  The adjustment expressions
   cannot be evaluated at generation time, so they are recorded as
   text.  */

static void
emit_mode_dump (void)
{
  int c;
  struct mode_data *m;
  struct mode_adjust *a;

  printf ("genmodes-dump 1\n");
  for_all_modes (c, m)
    printf ("mode %s class=%s order=%u precision=%u bytesize=%u "
	    "ncomponents=%u alignment=%u format=%s component=%s wider=%s "
	    "complex=%s ibit=%u fbit=%u int_n=%u boolean=%u\n",
	    m->name, mode_class_names[m->cl], m->order, m->precision,
	    m->bytesize, m->ncomponents, m->alignment,
	    m->format ? m->format : "-",
	    m->component ? m->component->name : "-",
	    m->wider ? m->wider->name : "-",
	    m->complex ? m->complex->name : "-",
	    m->ibit, m->fbit, m->int_n, (unsigned int) m->boolean);
  for (a = adj_nunits; a; a = a->next)
    printf ("adjust nunits %s %s\n", a->mode->name, a->adjustment);
  for (a = adj_bytesize; a; a = a->next)
    printf ("adjust bytesize %s %s\n", a->mode->name, a->adjustment);
  for (a = adj_alignment; a; a = a->next)
    printf ("adjust alignment %s %s\n", a->mode->name, a->adjustment);
  for (a = adj_format; a; a = a->next)
    printf ("adjust format %s %s\n", a->mode->name, a->adjustment);
  for (a = adj_ibit; a; a = a->next)
    printf ("adjust ibit %s %s\n", a->mode->name, a->adjustment);
  for (a = adj_fbit; a; a = a->next)
    printf ("adjust fbit %s %s\n", a->mode->name, a->adjustment);
  for (a = adj_precision; a; a = a->next)
    printf ("adjust precision %s %s\n", a->mode->name, a->adjustment);
}

