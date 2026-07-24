
/* Which vector objects the descriptor binds.  A single-target build
   binds the configured target's vectors by their shared names.  In a
   multi-target build, a secondary target's tm.h renamed the tokens
   to the target's own vectors, so the shared names still bind them
   directly; the primary's copies name the vectors as target-def.h
   and its common counterpart define them, because the routing macros
   target.h installs for host code must not bind a descriptor through
   the switchable pointer.  */
#if ENABLE_MULTI_TARGET
# ifdef MT_TARGETM_RENAMED
#  define MT_TARGETM_REF (&targetm)
#  define MT_TARGETM_COMMON_REF (&targetm_common)
# else
extern struct gcc_target mt_targetm;
extern struct gcc_targetm_common mt_targetm_common;
#  define MT_TARGETM_REF (&mt_targetm)
#  define MT_TARGETM_COMMON_REF (&mt_targetm_common)
# endif
#else
# define MT_TARGETM_REF (&targetm)
# define MT_TARGETM_COMMON_REF (&targetm_common)
#endif
