/* Producing an object file runs the gcc driver over the emitted
   assembly; a selected secondary must reach that invocation too,
   selecting the cross assembler instead of tripping over the
   configured target's default arguments.  The test plants a fake
   prefixed assembler on PATH, so it never depends on installed
   cross tools, and brackets the secondary compilation with
   default-target compilations: the driver's selection is per run,
   and a stale selection would hand the default target's assembly
   to the fake cross assembler.  */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#include "libgccjit.h"

#define TEST_PROVIDES_MAIN
#define TEST_ESCHEWS_TEST_JIT
#define TEST_ESCHEWS_SET_OPTIONS
#include "harness.h"

static void
build_the_answer (gcc_jit_context *ctxt)
{
  gcc_jit_type *int_type
    = gcc_jit_context_get_type (ctxt, GCC_JIT_TYPE_INT);
  gcc_jit_function *fn
    = gcc_jit_context_new_function (ctxt, NULL,
				    GCC_JIT_FUNCTION_EXPORTED,
				    int_type, "the_answer", 0, NULL,
				    0);
  gcc_jit_block *block = gcc_jit_function_new_block (fn, NULL);
  gcc_jit_block_end_with_return (
    block, NULL,
    gcc_jit_context_new_rvalue_from_int (ctxt, int_type, 42));
}

/* Compile an object file for TRIPLE (null: the default target) to
   PATH; the object must come out non-empty.  */

static int
compile_object_for (const char *triple, const char *path)
{
  gcc_jit_context *ctxt = gcc_jit_context_acquire ();
  const char *first_error;
  struct stat object_stat;
  if (triple != NULL)
    gcc_jit_context_set_target (ctxt, triple);
  build_the_answer (ctxt);
  gcc_jit_context_compile_to_file (ctxt,
				   GCC_JIT_OUTPUT_KIND_OBJECT_FILE,
				   path);
  first_error = gcc_jit_context_get_first_error (ctxt);
  gcc_jit_context_release (ctxt);
  if (first_error != NULL)
    {
      fail ("compiling %s for %s: %s", path,
	    triple != NULL ? triple : "(default)", first_error);
      return 0;
    }
  if (stat (path, &object_stat) != 0 || object_stat.st_size == 0)
    {
      fail ("no object file at %s", path);
      return 0;
    }
  pass ("object file for %s", triple != NULL ? triple : "(default)");
  return 1;
}

/* Plant TOOLDIR/TRIPLE-as, a fake assembler writing a marker to its
   output, and prepend TOOLDIR to PATH: the driver's prefixed tool
   search ends there when no real cross assembler is installed.  */

static int
plant_fake_assembler (const char *tooldir, const char *triple)
{
  char current_directory[1024];
  char script_path[1200];
  char *extended_path;
  const char *original_path;
  FILE *script;

  mkdir (tooldir, 0755);
  snprintf (script_path, sizeof script_path, "%s/%s-as", tooldir,
	    triple);
  script = fopen (script_path, "w");
  if (script == NULL)
    return 0;
  fprintf (script,
	   "#!/bin/sh\n"
	   "output=\n"
	   "while [ \"$#\" -gt 0 ]; do\n"
	   "  if [ \"$1\" = \"-o\" ]; then output=$2; shift; fi\n"
	   "  shift\n"
	   "done\n"
	   "printf 'fake-object\\n' > \"$output\"\n");
  fclose (script);
  chmod (script_path, 0755);

  if (getcwd (current_directory, sizeof current_directory) == NULL)
    return 0;
  original_path = getenv ("PATH");
  if (original_path == NULL)
    original_path = "";
  extended_path = (char *) malloc (strlen (current_directory)
				   + strlen (tooldir)
				   + strlen (original_path) + 3);
  if (extended_path == NULL)
    return 0;
  sprintf (extended_path, "%s/%s:%s", current_directory, tooldir,
	   original_path);
  setenv ("PATH", extended_path, 1);
  free (extended_path);
  return 1;
}

/* The first SIZE bytes of PATH, or null.  */

static char *
read_file_head (const char *path, size_t size)
{
  FILE *f = fopen (path, "rb");
  char *head;
  if (f == NULL)
    return NULL;
  head = (char *) malloc (size);
  if (head == NULL || fread (head, 1, size, f) != size)
    {
      fclose (f);
      free (head);
      return NULL;
    }
  fclose (f);
  return head;
}

int
main (int argc, char **argv)
{
  const char *secondaries = getenv ("JIT_MULTI_TARGET_SECONDARIES");
  char *list, *first;
  char *head_before, *head_after;
  /* ELF identification, type and machine: identical for two object
     files of one target, different across targets.  */
  const size_t head_size = 20;

  if (secondaries == NULL || secondaries[0] == '\0')
    {
      untested ("not a multi-target compiler");
      totals ();
      return 0;
    }
  list = strdup (secondaries);
  first = strtok (list, " ");

  if (!plant_fake_assembler ("tmp-object-file-tools", first))
    {
      fail ("planting the fake cross assembler");
      totals ();
      return 0;
    }

  if (!compile_object_for (NULL, "tmp-object-file-0.o")
      || !compile_object_for (first, "tmp-object-file-1.o")
      || !compile_object_for (NULL, "tmp-object-file-2.o"))
    {
      totals ();
      return 0;
    }

  head_before = read_file_head ("tmp-object-file-0.o", head_size);
  head_after = read_file_head ("tmp-object-file-2.o", head_size);
  if (head_before == NULL || head_after == NULL)
    fail ("reading the default objects back");
  else if (memcmp (head_before, head_after, head_size) != 0)
    fail ("default objects before and after differ");
  else
    pass ("default objects before and after match");

  totals ();
  return 0;
}
