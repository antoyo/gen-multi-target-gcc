

/* The renamed options.cc and options-save.cc symbols; their
   declarations in opts.h and options.h carry the shared names, and
   the rename prologues live inside the generated units.  */
#ifdef MT_BACKEND_PREFIX
extern const struct cl_option MT_RENAMED (cl_options)[];
extern const unsigned int MT_RENAMED (cl_options_count);
extern const struct cl_enum MT_RENAMED (cl_enums)[];
extern const unsigned int MT_RENAMED (cl_enums_count);
extern const unsigned short MT_RENAMED (cl_option_name_order)[];
extern struct gcc_options MT_RENAMED (global_options);
extern struct gcc_options MT_RENAMED (global_options_set);
extern const struct gcc_options MT_RENAMED (global_options_init);
extern bool MT_RENAMED (common_handle_option_auto)
  (struct gcc_options *, struct gcc_options *,
   const struct cl_decoded_option *, unsigned int, int, location_t,
   const struct cl_option_handlers *, diagnostics::context *);
extern void MT_RENAMED (cpp_handle_option_auto)
  (const struct gcc_options *, size_t, struct cpp_options *);
extern void MT_RENAMED (init_global_opts_from_cpp)
  (struct gcc_options *, const struct cpp_options *);
extern void MT_RENAMED (cl_target_option_save)
  (struct cl_target_option *, struct gcc_options *,
   struct gcc_options *);
extern void MT_RENAMED (cl_target_option_restore)
  (struct gcc_options *, struct gcc_options *,
   struct cl_target_option *);
extern void MT_RENAMED (cl_target_option_print)
  (FILE *, int, struct cl_target_option *);
extern void MT_RENAMED (cl_target_option_print_diff)
  (FILE *, int, struct cl_target_option *, struct cl_target_option *);
extern bool MT_RENAMED (cl_target_option_eq)
  (const struct cl_target_option *, const struct cl_target_option *);
extern hashval_t MT_RENAMED (cl_target_option_hash)
  (const struct cl_target_option *);
extern void MT_RENAMED (cl_target_option_stream_out)
  (struct output_block *, struct bitpack_d *,
   struct cl_target_option *);
extern void MT_RENAMED (cl_target_option_stream_in)
  (struct data_in *, struct bitpack_d *, struct cl_target_option *);
#endif
