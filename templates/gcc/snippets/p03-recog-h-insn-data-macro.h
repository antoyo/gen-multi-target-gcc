
#if ENABLE_MULTI_TARGET && !defined IN_TARGET_CODE
/* Core code addresses the active target's instruction table through
   the backend descriptor; target code and the registry itself keep
   the underlying array in scope.  */
#define insn_data (this_target_backend->insn_data)
#endif
