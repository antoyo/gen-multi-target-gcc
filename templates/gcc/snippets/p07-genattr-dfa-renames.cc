      /* In a multi-target build, rename the generated scheduler
	 surface into the target's symbol namespace.  init_sched_attrs
	 is renamed in the tune-attribute branch below; without a tune
	 attribute it is a function-like stub macro, not a symbol.  */
      mt_prefix_define ("internal_dfa_insn_code", "");
      mt_prefix_define ("insn_default_latency", "");
      mt_prefix_define ("bypass_p", "");
      mt_prefix_define ("insn_latency", "");
      mt_prefix_define ("maximal_insn_latency", "");
      mt_prefix_define ("insn_alts", "");
      mt_prefix_define ("max_insn_queue_index", "");
      mt_prefix_define ("state_size", "");
      mt_prefix_define ("state_reset", "");
      mt_prefix_define ("state_transition", "");
      mt_prefix_define ("state_alts", "");
      mt_prefix_define ("min_issue_delay", "");
      mt_prefix_define ("state_dead_lock_p", "");
      mt_prefix_define ("min_insn_conflict_delay", "");
      mt_prefix_define ("print_reservation", "");
      mt_prefix_define ("get_cpu_unit_code", "");
      mt_prefix_define ("cpu_unit_reservation_p", "");
      mt_prefix_define ("insn_has_dfa_reservation_p", "");
      mt_prefix_define ("dfa_clean_insn_cache", "");
      mt_prefix_define ("dfa_clear_single_insn_cache", "");
      mt_prefix_define ("dfa_start", "");
      mt_prefix_define ("dfa_finish", "");

