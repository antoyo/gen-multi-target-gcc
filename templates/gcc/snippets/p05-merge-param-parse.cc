      else if (tokens[0] == "param")
	{
	  if (tokens.size () != 3)
	    fatal ("%s:%u: truncated param record", file, line_number);
	  unsigned int value = strtoul (tokens[2].c_str (), NULL, 10);
	  if (tokens[1] == "bits_per_unit")
	    {
	      if (bits_per_unit_param && bits_per_unit_param != value)
		fatal ("%s: bits_per_unit %u does not match %u", file,
		       value, bits_per_unit_param);
	      bits_per_unit_param = value;
	    }
	  else if (tokens[1] == "max_bitsize_mode_any_int")
	    max_bitsize_any_int_param = MAX (max_bitsize_any_int_param, value);
	  else if (tokens[1] == "max_bitsize_mode_any_mode")
	    max_bitsize_any_mode_param
	      = MAX (max_bitsize_any_mode_param, value);
	  else if (tokens[1] == "poly_int_coeffs")
	    poly_int_coeffs_param = MAX (poly_int_coeffs_param, value);
	  else
	    fatal ("%s:%u: unknown param %s", file, line_number,
		   tokens[1].c_str ());
	}
