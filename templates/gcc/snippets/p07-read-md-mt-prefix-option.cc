	/* A multi-target build passes --mt-prefix=mt_<tag>_ so that
	   the generated code's external symbols land in the target's
	   own namespace.  */
	if (startswith (argv[i], "--mt-prefix="))
	  {
	    mt_prefix = argv[i] + strlen ("--mt-prefix=");
	    continue;
	  }

