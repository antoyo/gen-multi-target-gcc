/* The search find_a_program performs: the prefix walk over
   exec_prefixes, trying the machine-prefixed name in
   machine-agnostic directories.  */

static char*
find_a_program_1 (const char *name)
{
  /* Find the filename in question (special case for absolute paths).  */

  if (IS_ABSOLUTE_PATH (name))
    {
      if (access (name, X_OK) == 0)
	return xstrdup (name);

      return NULL;
    }

  const char *suffix = HOST_EXECUTABLE_SUFFIX;
  const int name_len = strlen (name);
  const int prefix_len = strlen (just_machine_prefix);
  const int suffix_len = strlen (suffix);

  /* Callback appends the file name to the directory path.  If the
     resulting file exists in the right mode, return the full pathname
     to the file.  */
  return for_each_path (&exec_prefixes, false,
			prefix_len + name_len + suffix_len,
			[=](char *path, bool machine_specific) -> char*
    {
      size_t path_len = strlen (path);

      auto search = [=](size_t len) -> char*
	{
	  memcpy (path + len, name, name_len + 1);
	  len += name_len;

	  /* Some systems have a suffix for executable files.
	     So try appending that first.  */
	  if (suffix_len)
	    {
	      memcpy (path + len, suffix, suffix_len + 1);
	      if (access_check (path, X_OK) == 0)
		return path;
	    }

	  path[len] = '\0';
	  if (access_check (path, X_OK) == 0)
	    return path;

	  return NULL;
	};

      /* Additionally search for $target-prog in machine-agnostic dirs,
	 as an additional way to disambiguate targets. Do not do this in
	 machine-specific dirs because so further disambiguation is
	 needed. */
      if (!machine_specific)
	{
	  memcpy (path + path_len, just_machine_prefix, prefix_len);
	  auto ret = search(path_len + prefix_len);
	  if (ret)
	    return ret;
#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
	  /* A machine-agnostic directory's bare "as" or "ld" is the
	     configured target's tool (a build tree's wrapper, a
	     native /usr/bin entry); a selected secondary uses only
	     the prefixed names for the cross tools.  The compiler's
	     own subprograms (cc1, collect2, lto-wrapper) are the
	     shared multi-target binaries and resolve as always.  */
	  if (mt_selected_capture != NULL
	      && (strcmp (name, "as") == 0
		  || strcmp (name, "ld") == 0))
	    return NULL;
#endif
	}

      return search(path_len);
    });
}

#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
/* Search PATH for the selected target's prefixed NAME - the
   conventional name installed cross binutils carry, as in
   <triple>-as.  */

static char *
mt_find_prefixed_on_path (const char *name)
{
  const char *path_list = env.get ("PATH");
  if (path_list == NULL)
    return NULL;
  char *prefixed
    = concat (just_machine_prefix, name, HOST_EXECUTABLE_SUFFIX,
	      NULL);
  const size_t prefixed_length = strlen (prefixed);
  const char *cursor = path_list;
  char *found = NULL;
  while (*cursor != '\0' && found == NULL)
    {
      const char *end = strchr (cursor, PATH_SEPARATOR);
      size_t span
	= end != NULL ? (size_t) (end - cursor) : strlen (cursor);
      if (span != 0)
	{
	  char *candidate
	    = XNEWVEC (char, span + 1 + prefixed_length + 1);
	  memcpy (candidate, cursor, span);
	  candidate[span] = DIR_SEPARATOR;
	  memcpy (candidate + span + 1, prefixed,
		  prefixed_length + 1);
	  if (access (candidate, X_OK) == 0)
	    found = candidate;
	  else
	    free (candidate);
	}
      cursor = end != NULL ? end + 1 : cursor + span;
    }
  free (prefixed);
  return found;
}
#endif

/* Specialization of find_a_file for programs that also takes into account
   configure-specified default programs. */

static char*
find_a_program (const char *name)
{
#if ENABLE_MULTI_TARGET && defined (MT_SECONDARY_TARGET_TRIPLES)
  /* For a selected secondary the assembler configure named with
     --with-mt-as-<tag>= wins, and the primary's configure-time
     defaults below do not apply.  The regular search already
     follows the selection - the tool directory and the prefixed
     program names build on spec_machine - and PATH supplies
     installed cross binutils under their prefixed name.  */
  if (mt_selected_capture != NULL)
    {
      if (strcmp (name, "as") == 0
	  && mt_selected_capture->configured_assembler != NULL
	  && access (mt_selected_capture->configured_assembler,
		     X_OK) == 0)
	return xstrdup (mt_selected_capture->configured_assembler);
      char *found = find_a_program_1 (name);
      if (found == NULL)
	found = mt_find_prefixed_on_path (name);
      return found;
    }
#endif
  /* Do not search if default matches query. */

#ifdef DEFAULT_ASSEMBLER
  if (! strcmp (name, "as") && access (DEFAULT_ASSEMBLER, X_OK) == 0)
    return xstrdup (DEFAULT_ASSEMBLER);
#endif

#ifdef DEFAULT_LINKER
  if (! strcmp (name, "ld") && access (DEFAULT_LINKER, X_OK) == 0)
    return xstrdup (DEFAULT_LINKER);
#endif

#ifdef DEFAULT_DSYMUTIL
  if (! strcmp (name, "dsymutil") && access (DEFAULT_DSYMUTIL, X_OK) == 0)
    return xstrdup (DEFAULT_DSYMUTIL);
#endif

#ifdef DEFAULT_WINDRES
  if (! strcmp (name, "windres") && access (DEFAULT_WINDRES, X_OK) == 0)
    return xstrdup (DEFAULT_WINDRES);
#endif

  return find_a_program_1 (name);
}
