/* The generated cl_target_option entry points of one target
   (options-save.cc).  They operate on the target block of the option
   state; core consumers reach them through the target_backend_*
   accessors below.  */

struct cl_target_option_ops
{
  void (*x_cl_target_option_save) (struct cl_target_option *,
				 struct gcc_options *, struct gcc_options *);
  void (*x_cl_target_option_restore) (struct gcc_options *,
				    struct gcc_options *,
				    struct cl_target_option *);
  void (*x_cl_target_option_print) (FILE *, int, struct cl_target_option *);
  void (*x_cl_target_option_print_diff) (FILE *, int,
				       struct cl_target_option *,
				       struct cl_target_option *);
  bool (*x_cl_target_option_eq) (const struct cl_target_option *,
			       const struct cl_target_option *);
  hashval_t (*x_cl_target_option_hash) (const struct cl_target_option *);
  void (*x_cl_target_option_stream_out) (struct output_block *,
				       struct bitpack_d *,
				       struct cl_target_option *);
  void (*x_cl_target_option_stream_in) (class data_in *,
				      struct bitpack_d *,
				      struct cl_target_option *);
};

