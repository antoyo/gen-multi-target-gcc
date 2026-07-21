
  /* Generated optab support (insn-opinit.cc); x_-prefixed like the
     insn_attr_ops fields, because insn-opinit.h renames these names
     in multi-target builds and reaches many consumers through
     optabs.h.  */
  void (*x_init_all_optabs) (struct target_optabs *);
  enum insn_code (*x_raw_optab_handler) (unsigned);
