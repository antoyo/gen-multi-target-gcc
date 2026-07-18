//! Usage scanner: where and how each tracked macro/hook name is used across
//! the GCC tree.
//!
//! One parallel sweep lexes every source file and checks identifier tokens
//! against the tracked-name set (more precise than pattern matching: comments,
//! strings, and literals never produce hits). Each hit is classified:
//!   - location: core (linked into cc1) vs port code (gcc/config/<port>/),
//!   - context: code, preprocessor condition, or the macro's own #define,
//!   - for port #defines: whether the definition body references
//!     .md-generated symbols (gen_*, HAVE_*, CODE_FOR_*, get_attr_*, recog,
//!     insn_data) — the marker separating trivially-convertible macros from
//!     .md-dependent ones.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::lexer::{Context, Kind, Lexer};

/// Aggregated usage of one tracked name.
#[derive(Clone, Debug, Default)]
pub struct UsageSummary {
    /// Uses in code context in core files (not gcc/config/).
    pub core_code_uses: usize,
    /// Uses inside #if/#ifdef/#elif conditions in core files.
    pub core_conditional_uses: usize,
    /// Distinct core files with any use.
    pub core_file_count: usize,
    /// Up to five sample core files (relative to the tree top).
    pub core_sample_files: Vec<PathBuf>,
    /// Uses (any context except its own #define) in port files.
    pub port_uses: usize,
    /// Ports (gcc/config/<port>) that #define this name.
    pub defining_ports: Vec<String>,
    /// Ports whose #define body references .md-generated symbols.
    pub md_dependent_ports: Vec<String>,
}

/// Scan result: summaries keyed by tracked name, plus the file count scanned.
#[derive(Debug, Default)]
pub struct UsageScan {
    pub summaries: HashMap<String, UsageSummary>,
    pub files_scanned: usize,
}

/// Does an identifier look like a symbol produced by the gen* programs?
/// The `gen_` prefix needs care: core emit-rtl.cc/rtl.h helpers also use it
/// (gen_rtx_REG, gen_reg_rtx, gen_int_mode, ...) but are NOT .md-generated.
fn is_md_generated_symbol(name: &str) -> bool {
    const CORE_GEN_HELPERS: &[&str] = &[
        "gen_reg_rtx",
        "gen_raw_REG",
        "gen_label_rtx",
        "gen_lowpart",
        "gen_lowpart_common",
        "gen_lowpart_SUBREG",
        "gen_lowpart_if_possible",
        "gen_highpart",
        "gen_highpart_mode",
        "gen_int_mode",
        "gen_int_shift_amount",
        "gen_rtvec",
        "gen_rtvec_v",
        "gen_frame_mem",
        "gen_const_mem",
        "gen_tmp_stack_mem",
        "gen_hard_reg_clobber",
    ];
    if name.starts_with("gen_") {
        return !name.starts_with("gen_rtx_") && !CORE_GEN_HELPERS.contains(&name);
    }
    name.starts_with("HAVE_")
        || name.starts_with("CODE_FOR_")
        || name.starts_with("get_attr_")
        || name == "recog"
        || name == "insn_data"
        || name == "recog_data"
}

/// The port directory name for a path under gcc/config/, if any.
fn port_of(path: &Path) -> Option<String> {
    let mut components = path.components();
    // Expect gcc/config/<port>/...
    let mut previous_was_config = false;
    let mut previous_was_gcc = false;
    for component in components.by_ref() {
        let text = component.as_os_str().to_string_lossy();
        if previous_was_config {
            return if text.contains('.') { None } else { Some(text.into_owned()) };
        }
        previous_was_config = previous_was_gcc && text == "config";
        previous_was_gcc = text == "gcc";
    }
    None
}

/// Collect the source files to scan: gcc/**/*.{h,c,cc} minus testsuite/,
/// doc/, and generated/irrelevant directories.
fn collect_files(gcc_top: &Path) -> Result<Vec<PathBuf>> {
    const EXCLUDED_DIRECTORIES: &[&str] =
        &["testsuite", "doc", "po", "ada", "go", "d", "m2", "cobol", "rust", "jit"];
    let mut files = Vec::new();
    let mut pending = vec![gcc_top.join("gcc")];
    while let Some(directory) = pending.pop() {
        let entries =
            std::fs::read_dir(&directory).map_err(|error| Error::io(&directory, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| Error::io(&directory, error))?;
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !EXCLUDED_DIRECTORIES.contains(&file_name.as_str()) {
                    pending.push(path);
                }
            } else if let Some(extension) = path.extension() {
                if extension == "h" || extension == "c" || extension == "cc" {
                    files.push(path);
                }
            }
        }
    }
    Ok(files)
}

/// Scan the tree for the given tracked names.
pub fn scan(gcc_top: &Path, tracked_names: &HashSet<String>) -> Result<UsageScan> {
    let files = collect_files(gcc_top)?;
    let files_scanned = files.len();

    let worker_count = std::thread::available_parallelism().map_or(4, |n| n.get());
    let next_index = std::sync::atomic::AtomicUsize::new(0);
    type CoreFileSets = HashMap<String, HashSet<PathBuf>>;
    let merged: Mutex<(HashMap<String, UsageSummary>, CoreFileSets)> =
        Mutex::new((HashMap::new(), HashMap::new()));

    std::thread::scope(|scope| {
        for _ in 0..worker_count {
            scope.spawn(|| {
                let mut local: HashMap<String, UsageSummary> = HashMap::new();
                // Distinct core files per name, locally.
                let mut local_core_files: HashMap<String, HashSet<PathBuf>> = HashMap::new();
                loop {
                    let index =
                        next_index.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if index >= files.len() {
                        break;
                    }
                    let path = &files[index];
                    let source = match std::fs::read_to_string(path) {
                        Ok(source) => source,
                        Err(_) => continue, // non-UTF-8 or unreadable: skip
                    };
                    let relative = path.strip_prefix(gcc_top).unwrap_or(path).to_path_buf();
                    scan_one_file(
                        &source,
                        &relative,
                        tracked_names,
                        &mut local,
                        &mut local_core_files,
                    );
                }
                // Merge into the shared maps. Full core-file sets are kept
                // until the end so sample selection is deterministic
                // regardless of thread scheduling.
                let mut shared = merged.lock().unwrap();
                let (shared_summaries, shared_core_files) = &mut *shared;
                for (name, summary) in local {
                    let target = shared_summaries.entry(name.clone()).or_default();
                    target.core_code_uses += summary.core_code_uses;
                    target.core_conditional_uses += summary.core_conditional_uses;
                    target.port_uses += summary.port_uses;
                    for port in summary.defining_ports {
                        if !target.defining_ports.contains(&port) {
                            target.defining_ports.push(port);
                        }
                    }
                    for port in summary.md_dependent_ports {
                        if !target.md_dependent_ports.contains(&port) {
                            target.md_dependent_ports.push(port);
                        }
                    }
                }
                for (name, files) in local_core_files {
                    shared_core_files.entry(name).or_default().extend(files);
                }
            });
        }
    });

    let (mut summaries, core_file_sets) = merged.into_inner().unwrap();
    for (name, files) in core_file_sets {
        let summary = summaries.entry(name).or_default();
        summary.core_file_count = files.len();
        let mut sorted: Vec<PathBuf> = files.into_iter().collect();
        sorted.sort();
        sorted.truncate(5);
        summary.core_sample_files = sorted;
    }
    for summary in summaries.values_mut() {
        summary.defining_ports.sort();
        summary.md_dependent_ports.sort();
    }
    Ok(UsageScan { summaries, files_scanned })
}

fn scan_one_file(
    source: &str,
    relative_path: &Path,
    tracked_names: &HashSet<String>,
    local: &mut HashMap<String, UsageSummary>,
    local_core_files: &mut HashMap<String, HashSet<PathBuf>>,
) {
    let port = port_of(relative_path);

    // State for detecting `#define NAME <body>` of tracked names.
    let mut after_define_directive = false;
    let mut defining: Option<String> = None; // tracked name whose body is open
    let mut body_is_md_dependent = false;

    let close_definition = |defining: &mut Option<String>,
                            body_is_md_dependent: &mut bool,
                            local: &mut HashMap<String, UsageSummary>,
                            port: &Option<String>| {
        if let (Some(name), Some(port_name)) = (defining.take(), port.as_ref()) {
            let summary = local.entry(name).or_default();
            if !summary.defining_ports.contains(port_name) {
                summary.defining_ports.push(port_name.clone());
            }
            if *body_is_md_dependent && !summary.md_dependent_ports.contains(port_name) {
                summary.md_dependent_ports.push(port_name.clone());
            }
        }
        *body_is_md_dependent = false;
    };

    for token in Lexer::new(source) {
        // A definition body ends when we leave PreprocDefine context.
        if defining.is_some() && token.context != Context::PreprocDefine {
            close_definition(&mut defining, &mut body_is_md_dependent, local, &port);
        }

        if token.kind != Kind::Ident {
            continue;
        }
        let text = token.text(source);

        if token.context == Context::PreprocDefine {
            if text == "define" {
                // Close any previous open definition (new directive line).
                close_definition(&mut defining, &mut body_is_md_dependent, local, &port);
                after_define_directive = true;
                continue;
            }
            if after_define_directive {
                after_define_directive = false;
                if tracked_names.contains(text) {
                    defining = Some(text.to_string());
                    body_is_md_dependent = false;
                }
                continue;
            }
            if defining.is_some() && is_md_generated_symbol(text) {
                body_is_md_dependent = true;
            }
            // Uses of OTHER tracked names inside a #define body count as uses.
            if defining.is_none() && tracked_names.contains(text) {
                count_use(local, local_core_files, text, &port, relative_path, false);
            }
            continue;
        }

        if !tracked_names.contains(text) {
            continue;
        }
        let conditional = token.context == Context::PreprocCond;
        count_use(local, local_core_files, text, &port, relative_path, conditional);
    }
    close_definition(&mut defining, &mut body_is_md_dependent, local, &port);
}

fn count_use(
    local: &mut HashMap<String, UsageSummary>,
    local_core_files: &mut HashMap<String, HashSet<PathBuf>>,
    name: &str,
    port: &Option<String>,
    relative_path: &Path,
    conditional: bool,
) {
    let summary = local.entry(name.to_string()).or_default();
    match port {
        Some(_) => summary.port_uses += 1,
        None => {
            if conditional {
                summary.core_conditional_uses += 1;
            } else {
                summary.core_code_uses += 1;
            }
            local_core_files
                .entry(name.to_string())
                .or_default()
                .insert(relative_path.to_path_buf());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tracked(names: &[&str]) -> HashSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn port_detection() {
        assert_eq!(port_of(Path::new("gcc/config/i386/i386.h")), Some("i386".into()));
        assert_eq!(port_of(Path::new("gcc/config/m68k/m68k.cc")), Some("m68k".into()));
        assert_eq!(port_of(Path::new("gcc/toplev.cc")), None);
        assert_eq!(port_of(Path::new("gcc/config/elfos.h")), None);
    }

    #[test]
    fn define_and_use_classification() {
        let names = tracked(&["UNITS_PER_WORD", "HAVE_cmov_thing"]);
        let mut local = HashMap::new();
        let mut core_files = HashMap::new();

        // A port header defining the macro with an .md-dependent body.
        let port_source = "#define UNITS_PER_WORD (HAVE_cmov_thing ? 8 : 4)\n";
        scan_one_file(
            port_source,
            Path::new("gcc/config/i386/i386.h"),
            &names,
            &mut local,
            &mut core_files,
        );
        let summary = &local["UNITS_PER_WORD"];
        assert_eq!(summary.defining_ports, ["i386"]);
        assert_eq!(summary.md_dependent_ports, ["i386"]);
        assert_eq!(summary.core_code_uses, 0);

        // Core code using it in code and in a preprocessor condition.
        let core_source = "\
#if UNITS_PER_WORD > 4
int wide;
#endif
int size = UNITS_PER_WORD * 2;
// UNITS_PER_WORD in a comment does not count
const char *text = \"UNITS_PER_WORD\";
";
        scan_one_file(
            core_source,
            Path::new("gcc/expr.cc"),
            &names,
            &mut local,
            &mut core_files,
        );
        let summary = &local["UNITS_PER_WORD"];
        assert_eq!(summary.core_conditional_uses, 1);
        assert_eq!(summary.core_code_uses, 1);
        assert_eq!(core_files["UNITS_PER_WORD"].len(), 1);
    }

    #[test]
    fn non_md_define_is_not_flagged() {
        let names = tracked(&["STACK_BOUNDARY"]);
        let mut local = HashMap::new();
        let mut core_files = HashMap::new();
        scan_one_file(
            "#define STACK_BOUNDARY 64\n",
            Path::new("gcc/config/m68k/m68k.h"),
            &names,
            &mut local,
            &mut core_files,
        );
        let summary = &local["STACK_BOUNDARY"];
        assert_eq!(summary.defining_ports, ["m68k"]);
        assert!(summary.md_dependent_ports.is_empty());
    }
}
