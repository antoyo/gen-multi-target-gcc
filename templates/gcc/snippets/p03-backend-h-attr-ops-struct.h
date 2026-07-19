/* The generated insn attribute and DFA scheduler entry points of one
   target (insn-attrtab.cc, insn-automata.cc).  Core consumers reach
   them through the routing macros of insn-attr-ops.h.  */

struct insn_attr_ops
{
  /* Variable-length insn support (stub hooks when the target has no
     length attribute).  */
  int (*insn_default_length) (rtx_insn *);
  int (*insn_min_length) (rtx_insn *);
  int (*insn_variable_length_p) (rtx_insn *);
  int (*insn_current_length) (rtx_insn *);

  /* The special boolean attributes consulted by the alternative
     filtering in recog.cc (stub hooks when not defined).  */
  int (*get_attr_enabled) (rtx_insn *);
  int (*get_attr_preferred_for_size) (rtx_insn *);
  int (*get_attr_preferred_for_speed) (rtx_insn *);

  /* Delay slot descriptions consumed by reorg.cc.  */
  int (*num_delay_slots) (rtx_insn *);
  int (*eligible_for_delay) (rtx_insn *, int, rtx_insn *, int);
  int (*const_num_delay_slots) (rtx_insn *);
  int (*eligible_for_annul_true) (rtx_insn *, int, rtx_insn *, int);
  int (*eligible_for_annul_false) (rtx_insn *, int, rtx_insn *, int);

  /* The DFA pipeline hazard recognizer (insn-automata.cc); null when
     the target has no insn reservations.  insn_default_latency points
     at the generated function pointer variable of the same name, set
     up by init_sched_attrs.  The void * state arguments are the
     state_t of insn-attr.h.  */
  void (*init_sched_attrs) (void);
  int (**insn_default_latency) (rtx_insn *);
  int (*bypass_p) (rtx_insn *);
  int (*insn_latency) (rtx_insn *, rtx_insn *);
  int (*maximal_insn_latency) (rtx_insn *);
  const int *max_insn_queue_index;
  int (*state_size) (void);
  void (*state_reset) (void *);
  int (*state_transition) (void *, rtx);
  int (*state_dead_lock_p) (void *);
  int (*min_insn_conflict_delay) (void *, rtx_insn *, rtx_insn *);
  void (*print_reservation) (FILE *, rtx_insn *);
  void (*dfa_start) (void);
  void (*dfa_finish) (void);
  void (*dfa_clear_single_insn_cache) (rtx_insn *);
};

