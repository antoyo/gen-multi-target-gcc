//! Tests against the live GCC tree. Skipped (with a note) when the tree is
//! not at the expected location; set GMT_GCC_DIR to override.

use std::path::PathBuf;

use gen_multi_target_gcc::lexer::{balance, Context, Kind, Lexer};

fn gcc_directory() -> Option<PathBuf> {
    let directory = match std::env::var_os("GMT_GCC_DIR") {
        Some(override_value) => PathBuf::from(override_value),
        None => {
            // gen-multi-target-gcc/ and gcc/ are siblings.
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent()?.join("gcc")
        }
    };
    if directory.join("gcc/BASE-VER").is_file() { Some(directory) } else { None }
}

macro_rules! require_tree {
    () => {
        match gcc_directory() {
            Some(directory) => directory,
            None => {
                eprintln!("skipping: GCC tree not found (set GMT_GCC_DIR)");
                return;
            }
        }
    };
}

#[test]
fn lex_toplev_cc() {
    let root = require_tree!();
    let source = std::fs::read_to_string(root.join("gcc/toplev.cc")).unwrap();

    // Whole-file balance outside comments/strings must be exact.
    assert_eq!(balance(&source), (0, 0, 0), "toplev.cc paren/bracket/brace balance");

    // Known identifiers must be found as code tokens.
    let mut saw_target_reinit = false;
    let mut saw_backend_init_target = false;
    let mut include_count = 0usize;
    for token in Lexer::new(&source) {
        if token.kind == Kind::Ident {
            match token.text(&source) {
                "target_reinit" if token.context == Context::Code => saw_target_reinit = true,
                "backend_init_target" if token.context == Context::Code => saw_backend_init_target = true,
                "include" if token.context == Context::PreprocInclude => include_count += 1,
                _ => {}
            }
        }
    }
    assert!(saw_target_reinit, "target_reinit not found in toplev.cc");
    assert!(saw_backend_init_target, "backend_init_target not found in toplev.cc");

    // Cross-check the #include count against a textual count of lines that
    // start a directive (the lexer must agree with this simple oracle).
    let oracle = source
        .lines()
        .filter(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with("#include") || trimmed.starts_with("# include")
        })
        .count();
    assert_eq!(include_count, oracle, "#include count mismatch vs line oracle");
}

#[test]
fn lex_target_globals_cc() {
    let root = require_tree!();
    let source = std::fs::read_to_string(root.join("gcc/target-globals.cc")).unwrap();
    assert_eq!(balance(&source), (0, 0, 0));
    let identifiers: Vec<&str> = Lexer::new(&source)
        .filter(|token| token.kind == Kind::Ident && token.context == Context::Code)
        .map(|token| token.text(&source))
        .collect();
    assert!(identifiers.contains(&"save_target_globals"));
    assert!(identifiers.contains(&"restore_target_globals"));
}

#[test]
fn lex_i386_cc_macro_heavy() {
    let root = require_tree!();
    let source = std::fs::read_to_string(root.join("gcc/config/i386/i386.cc")).unwrap();

    let tokens: Vec<_> = Lexer::new(&source).collect();
    assert!(tokens.len() > 100_000, "suspiciously few tokens: {}", tokens.len());

    // The port's final line defines targetm; the identifier must be visible
    // as a code token (this is the anchor the series relies on).
    let has_targetm_def = source.contains("struct gcc_target targetm = TARGET_INITIALIZER;");
    assert!(has_targetm_def, "i386.cc targetm definition line not found");

    // TARGET_INITIALIZER must appear as a code identifier token.
    let seen = Lexer::new(&source).any(|token| {
        token.kind == Kind::Ident && token.context == Context::Code && token.text(&source) == "TARGET_INITIALIZER"
    });
    assert!(seen);

    // Braces must balance in a well-formed TU.
    let (_, _, braces) = balance(&source);
    assert_eq!(braces, 0, "i386.cc brace balance");
}

#[test]
fn lex_all_core_headers_do_not_panic() {
    let root = require_tree!();
    // A quick robustness sweep over the core headers; none should panic and
    // every token must have sane bounds.
    let directory = root.join("gcc");
    let mut checked = 0usize;
    for entry in std::fs::read_dir(&directory).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "h") {
            let Ok(source) = std::fs::read_to_string(&path) else { continue };
            for token in Lexer::new(&source) {
                assert!(token.start < token.end && token.end <= source.len(), "bad token bounds in {}", path.display());
            }
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} headers checked; wrong directory?");
}

#[test]
fn parse_target_def() {
    use gen_multi_target_gcc::extract::targetdef::{parse_file, HookKind};
    let root = require_tree!();
    let hooks = parse_file(&root.join("gcc/target.def")).unwrap();

    // Pinned counts: these are the drift tripwire. When a trunk bump changes
    // them, extract --check reports it and these pins get updated knowingly.
    let count = |kind: HookKind| hooks.iter().filter(|hook| hook.kind == kind).count();
    assert_eq!(count(HookKind::Fn), 457, "DEFHOOK count");
    assert_eq!(count(HookKind::FnUndoc), 15, "DEFHOOK_UNDOC count");
    // 46 = 44 standalone + aligned_op/unaligned_op inline; the DEFHOOKPOD
    // inside the #define DEF_TARGET_INSN body is preproc context (skipped).
    assert_eq!(count(HookKind::Pod), 46, "DEFHOOKPOD count");
    assert_eq!(count(HookKind::PodX), 1, "DEFHOOKPODX count");

    // Spot checks against known entries.
    let integer = hooks.iter().find(|hook| hook.macro_name == "TARGET_ASM_INTEGER").unwrap();
    assert_eq!(integer.name, "integer");
    assert_eq!(integer.c_type, "bool");
    assert_eq!(integer.parameters, "(rtx x, unsigned int size, int aligned_p)");
    assert_eq!(integer.default_initializer, "default_assemble_integer");
    assert_eq!(integer.struct_path.last().map(String::as_str), Some("asm_out"));
    assert!(integer.documentation.contains("assemble_integer"));

    let have_tls = hooks.iter().find(|hook| hook.macro_name == "TARGET_HAVE_TLS");
    assert!(have_tls.is_some(), "TARGET_HAVE_TLS not found");

    // Every hook has a name and macro name; paths are within gcc_target.
    for hook in &hooks {
        assert!(!hook.name.is_empty());
        assert!(hook.macro_name.starts_with("TARGET_"), "{}", hook.macro_name);
        assert_eq!(hook.struct_path.first().map(String::as_str), Some("gcc_target"));
    }
}

#[test]
fn parse_other_target_defs() {
    use gen_multi_target_gcc::extract::targetdef::parse_file;
    let root = require_tree!();
    // The sibling hook tables parse with the same grammar.
    for (relative_path, min_hooks) in [
        ("gcc/common/common-target.def", 10),
        ("gcc/c-family/c-target.def", 8),
        ("gcc/d/d-target.def", 9),
    ] {
        let hooks = parse_file(&root.join(relative_path)).unwrap();
        assert!(hooks.len() >= min_hooks, "{relative_path}: only {} hooks", hooks.len());
    }
}

#[test]
fn parse_tm_texi_in() {
    use gen_multi_target_gcc::extract::texi::parse_file;
    let root = require_tree!();
    let scan = parse_file(&root.join("gcc/doc/tm.texi.in")).unwrap();

    // Pinned counts (drift tripwire, like the target.def pins).
    // Note: `grep -c '^@defmac'` reports 547 because it also matches the 44
    // `@defmacx` lines; the true split is 503 + 44 = 547 documented names.
    let primary = scan.macros.iter().filter(|m| !m.is_continuation).count();
    let continuation = scan.macros.iter().filter(|m| m.is_continuation).count();
    assert_eq!(primary, 503, "@defmac count");
    assert_eq!(continuation, 44, "@defmacx count");
    assert_eq!(scan.macros.len(), 547, "total documented macro names");
    assert_eq!(scan.hooks.len(), 532, "@hook count");

    // Spot checks.
    let units = scan.macros.iter().find(|m| m.name == "UNITS_PER_WORD").unwrap();
    assert_eq!(units.node, "Storage Layout");
    assert!(units.body.contains("storage units in a word"));

    let first_pseudo = scan.macros.iter().find(|m| m.name == "FIRST_PSEUDO_REGISTER").unwrap();
    assert_eq!(first_pseudo.node, "Register Basics");

    assert!(scan.hooks.iter().any(|h| h == "TARGET_ASM_INTEGER"));

    // Every macro name is a valid C identifier (a few documented entries are
    // lowercase builtins like __builtin_saveregs); every hook is TARGET_*-ish.
    for m in &scan.macros {
        assert!(
            !m.name.is_empty()
                && m.name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                && !m.name.starts_with(|ch: char| ch.is_ascii_digit()),
            "suspicious macro name {:?} at line {}",
            m.name,
            m.line
        );
    }
    for hook in &scan.hooks {
        assert!(hook.starts_with("TARGET"), "suspicious hook {hook}");
    }
}

#[test]
fn extract_config_gcc_for_prototype_targets() {
    use gen_multi_target_gcc::extract::configgcc::extract;
    let root = require_tree!();

    let x86_64 = extract(&root, "x86_64-pc-linux-gnu").unwrap();
    assert_eq!(x86_64.cpu_type, "i386");
    assert_eq!(x86_64.md_file, "i386/i386.md");
    assert!(x86_64.tm_file.iter().any(|header| header == "i386/i386.h"));
    assert!(x86_64.tm_file.iter().any(|header| header == "i386/x86-64.h"));
    assert!(!x86_64.extra_objs.is_empty());
    assert_eq!(x86_64.extra_modes, "i386/i386-modes.def");

    let aarch64 = extract(&root, "aarch64-unknown-linux-gnu").unwrap();
    assert_eq!(aarch64.cpu_type, "aarch64");
    assert_eq!(aarch64.md_file, "aarch64/aarch64.md");
    assert!(aarch64.extra_objs.iter().any(|object| object == "aarch64-builtins.o"));
    assert!(!aarch64.target_gtfiles.is_empty(), "aarch64 declares target_gtfiles");

    let m68k = extract(&root, "m68k-unknown-linux-gnu").unwrap();
    assert_eq!(m68k.cpu_type, "m68k");
    assert_eq!(m68k.md_file, "m68k/m68k.md");
    assert!(m68k.tm_file.iter().any(|header| header == "m68k/m68k.h"));

    // An unknown triple must fail loudly, not silently produce garbage.
    assert!(extract(&root, "not-a-real-triple").is_err());
}

#[test]
fn usage_scan_prototype_names() {
    use gen_multi_target_gcc::extract::usage::scan;
    use std::collections::HashSet;
    let root = require_tree!();

    let tracked: HashSet<String> = ["UNITS_PER_WORD", "FIRST_PSEUDO_REGISTER", "Pmode"]
        .iter()
        .map(|name| name.to_string())
        .collect();
    let result = scan(&root, &tracked).unwrap();
    assert!(result.files_scanned > 2000, "only {} files scanned", result.files_scanned);

    let units = &result.summaries["UNITS_PER_WORD"];
    for port in ["i386", "aarch64", "m68k"] {
        assert!(
            units.defining_ports.iter().any(|defining| defining == port),
            "UNITS_PER_WORD not seen as defined by {port}: {:?}",
            units.defining_ports
        );
    }
    assert!(units.core_code_uses > 100, "core uses: {}", units.core_code_uses);
    assert!(units.core_file_count > 20, "core files: {}", units.core_file_count);

    let first_pseudo = &result.summaries["FIRST_PSEUDO_REGISTER"];
    assert!(first_pseudo.core_code_uses > 50);
    assert!(first_pseudo.defining_ports.len() > 30, "most ports define it");

    let pmode = &result.summaries["Pmode"];
    assert!(pmode.core_code_uses > 100);
}
