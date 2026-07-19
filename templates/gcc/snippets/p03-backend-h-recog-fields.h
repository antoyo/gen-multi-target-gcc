
  /* Generated recognizer entry points (insn-recog.cc, insn-extract.cc).  */
  int (*recog) (rtx, rtx_insn *, int *);
  void (*insn_extract) (rtx_insn *);
  rtx_insn *(*split_insns) (rtx, rtx_insn *);
  rtx_insn *(*peephole2_insns) (rtx, rtx_insn *, int *);
