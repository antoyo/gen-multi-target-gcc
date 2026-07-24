
/* The GTY root tables of a secondary target's blob, aggregated by
   the generated mt-gt-roots.h; activation registers them.  The
   primary's roots live in the host tables, exactly as in a
   single-target build.  */
#if defined (MT_BACKEND_PREFIX) && defined (MT_TARGETM_RENAMED)
# define MT_GT_ROOT_TAB(name) extern const struct ggc_root_tab name[];
# include "mt-gt-roots.h"
# undef MT_GT_ROOT_TAB
static const struct ggc_root_tab *const mt_backend_gt_roots[] =
{
# define MT_GT_ROOT_TAB(name) name,
# include "mt-gt-roots.h"
# undef MT_GT_ROOT_TAB
  NULL
};
# define MT_BACKEND_GT_ROOTS_REF mt_backend_gt_roots
#else
# define MT_BACKEND_GT_ROOTS_REF NULL
#endif
