
#if ENABLE_MULTI_TARGET
/* The option table of a multi-target build is the common block
   followed by the target block, each sorted by name; a name-sorted
   position maps to a table index through the generated
   cl_option_name_order.  A single-target table is sorted as a whole,
   and positions are the indexes themselves.  */
#define OPTION_AT_RANK(rank) ((size_t) cl_option_name_order[rank])
#else
#define OPTION_AT_RANK(rank) (rank)
#endif
