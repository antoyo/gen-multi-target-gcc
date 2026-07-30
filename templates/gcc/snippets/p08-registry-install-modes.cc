/* Copy TABLES, the activated target's machine mode value tables, over
   the shared tables host code reads.  The target's own runtime
   adjustments run through the descriptor at the established point of
   the initialization sequence (do_compile).  */

static void
install_mode_tables (const struct mode_tables *tables)
{
  for (unsigned int index = 0; index < NUM_MACHINE_MODES; index++)
    {
      mode_precision[index] = tables->mode_precision[index];
      mode_size[index] = tables->mode_size[index];
      mode_nunits[index] = tables->mode_nunits[index];
    }
  memcpy (mode_next, tables->mode_next, sizeof (mode_next));
  memcpy (mode_wider, tables->mode_wider, sizeof (mode_wider));
  memcpy (mode_2xwider, tables->mode_2xwider, sizeof (mode_2xwider));
  memcpy (mode_inner, tables->mode_inner, sizeof (mode_inner));
  memcpy (mode_unit_size, tables->mode_unit_size,
	  sizeof (mode_unit_size));
  memcpy (mode_unit_precision, tables->mode_unit_precision,
	  sizeof (mode_unit_precision));
  memcpy (mode_complex, tables->mode_complex, sizeof (mode_complex));
  memcpy (mode_mask_array, tables->mode_mask_array,
	  sizeof (mode_mask_array));
  memcpy (mode_ibit, tables->mode_ibit, sizeof (mode_ibit));
  memcpy (mode_fbit, tables->mode_fbit, sizeof (mode_fbit));
  memcpy (mode_base_align, tables->mode_base_align,
	  sizeof (mode_base_align));
  memcpy (mode_present, tables->mode_present, sizeof (mode_present));
  memcpy (class_narrowest_mode, tables->class_narrowest_mode,
	  sizeof (class_narrowest_mode));
  memcpy (real_format_for_mode, tables->real_format_for_mode,
	  sizeof (real_format_for_mode));
}

/* The backend whose GTY roots have been registered; roots register
   once per process.  */
static const struct target_backend *gt_roots_registered;

