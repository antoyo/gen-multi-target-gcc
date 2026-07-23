  /* Sanity check: make sure the target macros FIXED_REGISTERS and
     CALL_USED_REGISTERS had the right number of initializers.  The
     destinations hold MAX_HARD_REGISTERS entries, so only the
     initializers' own entries copy; the rest stay zero.  */
  gcc_assert (sizeof initial_fixed_regs
	      == FIRST_PSEUDO_REGISTER * sizeof initial_fixed_regs[0]);
  gcc_assert (sizeof initial_call_used_regs
	      == FIRST_PSEUDO_REGISTER
		 * sizeof initial_call_used_regs[0]);
#ifdef REG_ALLOC_ORDER
  gcc_assert (sizeof initial_reg_alloc_order
	      == FIRST_PSEUDO_REGISTER
		 * sizeof initial_reg_alloc_order[0]);
#endif
  gcc_assert (sizeof initial_reg_names
	      == FIRST_PSEUDO_REGISTER * sizeof initial_reg_names[0]);

  memcpy (fixed_regs, initial_fixed_regs, sizeof initial_fixed_regs);
  memcpy (call_used_regs, initial_call_used_regs,
	  sizeof initial_call_used_regs);
#ifdef REG_ALLOC_ORDER
  memcpy (reg_alloc_order, initial_reg_alloc_order,
	  sizeof initial_reg_alloc_order);
#endif
  memcpy (reg_names, initial_reg_names, sizeof initial_reg_names);
