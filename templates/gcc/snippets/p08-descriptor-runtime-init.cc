    MT_RENAMED (cl_target_option_save),
    MT_RENAMED (cl_target_option_restore),
    MT_RENAMED (cl_target_option_print),
    MT_RENAMED (cl_target_option_print_diff),
    MT_RENAMED (cl_target_option_eq),
    MT_RENAMED (cl_target_option_hash),
    MT_RENAMED (cl_target_option_stream_out),
    MT_RENAMED (cl_target_option_stream_in)
  },

  /* The tm.h renames route targetm_common to the target's own vector
     in a multi-target build, exactly as they route targetm above.  */
  &targetm_common,

  MT_RENAMED (cl_options),
  MT_RENAMED (cl_options_count),
  MT_RENAMED (cl_enums),
  MT_RENAMED (cl_enums_count),
#if ENABLE_MULTI_TARGET
  MT_RENAMED (cl_option_name_order),
#else
  /* Single-target option tables are sorted as a whole; no permutation
     exists or is needed.  */
  NULL,
#endif

  &MT_RENAMED (global_options),
  &MT_RENAMED (global_options_set),
  &MT_RENAMED (global_options_init),

  MT_RENAMED (common_handle_option_auto),
  MT_RENAMED (cpp_handle_option_auto),
  MT_RENAMED (init_global_opts_from_cpp),

  MT_BACKEND_MODE_TABLES_REF
};
