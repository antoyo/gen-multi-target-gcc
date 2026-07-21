
#include "target-backend.h"

/* Call the active target's generated optab support through the
   backend descriptor.  Single-target builds call the generated
   functions directly, at zero cost.  */

inline enum insn_code
target_backend_raw_optab_handler (unsigned scode)
{
#if ENABLE_MULTI_TARGET
  return this_target_backend->x_raw_optab_handler (scode);
#else
  return raw_optab_handler (scode);
#endif
}

inline void
target_backend_init_all_optabs (struct target_optabs *optabs)
{
#if ENABLE_MULTI_TARGET
  this_target_backend->x_init_all_optabs (optabs);
#else
  init_all_optabs (optabs);
#endif
}
