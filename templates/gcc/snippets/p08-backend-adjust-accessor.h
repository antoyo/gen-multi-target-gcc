
/* Run the active target's runtime machine mode adjustments (a
   generated per-target function; declared in machmode.h and repeated
   here for include-order independence).  */

extern void init_adjust_machine_modes (void);

inline void
target_backend_init_adjust_machine_modes (void)
{
#if ENABLE_MULTI_TARGET
  this_target_backend->init_adjust_machine_modes ();
#else
  init_adjust_machine_modes ();
#endif
}
