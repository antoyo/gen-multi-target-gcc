const struct target_backend default_target_backend =
{
  TARGET_BACKEND_PRIMARY_TRIPLE,
  &targetm
};

#if ENABLE_MULTI_TARGET
/* The backend the compiler is currently addressing.  */
const struct target_backend *this_target_backend
  = &default_target_backend;
#endif
