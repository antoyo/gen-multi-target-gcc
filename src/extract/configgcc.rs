//! Extraction of per-target build variables from `gcc/config.gcc`.
//!
//! `config.gcc` is a large shell fragment sourced by configure; statically
//! parsing it would mean re-implementing sh (nested case statements,
//! incremental `var="${var} ..."` appends). Instead we EXECUTE it the way
//! `gcc/configure.ac:1927` does — with `$target` preset and `target_gtfiles`
//! cleared — and print the variables we need. The simple post-defaults from
//! configure.ac (tm_file/md_file/out_file/tmake_file from `$cpu_type`) are
//! replicated; conditional additions that depend on configure feature probes
//! (defaults.h, initfini-array.h, tm-dwarf2.h) are intentionally NOT, since
//! the manifests only need the target-specific list.

use std::path::Path;

use crate::error::{Error, Result};
use crate::shexec;

/// Field separator in the driver output: ASCII unit separator, which cannot
/// appear in the shell variable values.
const FIELD_SEPARATOR: char = '\u{1f}';
/// Record separator between variables.
const RECORD_SEPARATOR: char = '\u{1e}';

/// The variables config.gcc computes for one target triple.
#[derive(Clone, Debug, Default)]
pub struct TargetConfig {
    pub triple: String,
    pub cpu_type: String,
    /// Header list making up tm.h, relative to gcc/config/ (except defaults.h
    /// and the generated option/insn headers added later by configure).
    pub tm_file: Vec<String>,
    pub tm_p_file: Vec<String>,
    pub tm_d_file: Vec<String>,
    pub md_file: String,
    pub out_file: String,
    pub extra_objs: Vec<String>,
    pub extra_gcc_objs: Vec<String>,
    pub extra_options: Vec<String>,
    pub extra_headers: Vec<String>,
    pub target_gtfiles: Vec<String>,
    pub tmake_file: Vec<String>,
    pub tm_defines: Vec<String>,
    pub extra_modes: String,
    pub c_target_objs: Vec<String>,
    pub cxx_target_objs: Vec<String>,
    pub common_out_file: String,
    pub thread_file: String,
}

/// Variables printed by the driver, in order.
const VARIABLES: &[&str] = &[
    "cpu_type",
    "tm_file",
    "tm_p_file",
    "tm_d_file",
    "md_file",
    "out_file",
    "extra_objs",
    "extra_gcc_objs",
    "extra_options",
    "extra_headers",
    "target_gtfiles",
    "tmake_file",
    "tm_defines",
    "extra_modes",
    "c_target_objs",
    "cxx_target_objs",
    "common_out_file",
    "thread_file",
];

/// Execute config.gcc for `triple` inside `gcc_top/gcc` and capture its
/// output variables.
pub fn extract(gcc_top: &Path, triple: &str) -> Result<TargetConfig> {
    let gcc_subdirectory = gcc_top.join("gcc");
    if !gcc_subdirectory.join("config.gcc").is_file() {
        return Err(Error::other(format!(
            "{} does not contain config.gcc",
            gcc_subdirectory.display()
        )));
    }

    let mut driver = String::new();
    // Mirror the ambient state configure.ac establishes before sourcing:
    // $target/$host/$build canonical triples, $srcdir, cleared target_gtfiles.
    // Deliberately NO `set -u`: configure runs config.gcc with plain sh
    // semantics where unset $with_*/$enable_* variables expand empty — that
    // is the authentic environment (config.gcc reads e.g. $target_min bare).
    driver.push_str("target=\"$1\"\nhost=\"$1\"\nbuild=\"$1\"\nsrcdir=.\ntarget_gtfiles=\n");
    driver.push_str(". ./config.gcc || exit 1\n");
    // configure.ac post-defaults (the unconditional ones).
    driver.push_str("if test x\"$tm_file\" = x; then tm_file=$cpu_type/$cpu_type.h; fi\n");
    driver.push_str("if test x\"$md_file\" = x; then md_file=$cpu_type/$cpu_type.md; fi\n");
    driver.push_str("if test x\"$out_file\" = x; then out_file=$cpu_type/$cpu_type.cc; fi\n");
    driver.push_str("if test x\"$tmake_file\" = x; then tmake_file=$cpu_type/t-$cpu_type; fi\n");
    for variable in VARIABLES {
        driver.push_str(&format!(
            "printf '%s\\037%s\\036' '{variable}' \"${{{variable}:-}}\"\n"
        ));
    }

    let captured = shexec::run_with_stdin(
        &gcc_subdirectory,
        "sh",
        &["-s", triple],
        Some(&driver),
    )?;
    if !captured.success() {
        return Err(Error::other(format!(
            "config.gcc execution failed for {triple}:\n{}",
            captured.stderr
        )));
    }

    let mut config = TargetConfig { triple: triple.to_string(), ..TargetConfig::default() };
    for record in captured.stdout.split(RECORD_SEPARATOR) {
        let Some((name, value)) = record.split_once(FIELD_SEPARATOR) else { continue };
        let value = value.trim();
        let list = || -> Vec<String> {
            value.split_whitespace().map(str::to_string).collect()
        };
        match name {
            "cpu_type" => config.cpu_type = value.to_string(),
            "tm_file" => config.tm_file = list(),
            "tm_p_file" => config.tm_p_file = list(),
            "tm_d_file" => config.tm_d_file = list(),
            "md_file" => config.md_file = value.to_string(),
            "out_file" => config.out_file = value.to_string(),
            "extra_objs" => config.extra_objs = list(),
            "extra_gcc_objs" => config.extra_gcc_objs = list(),
            "extra_options" => config.extra_options = list(),
            "extra_headers" => config.extra_headers = list(),
            "target_gtfiles" => config.target_gtfiles = list(),
            "tmake_file" => config.tmake_file = list(),
            "tm_defines" => config.tm_defines = list(),
            "extra_modes" => config.extra_modes = value.to_string(),
            "c_target_objs" => config.c_target_objs = list(),
            "cxx_target_objs" => config.cxx_target_objs = list(),
            "common_out_file" => config.common_out_file = value.to_string(),
            "thread_file" => config.thread_file = value.to_string(),
            _ => {}
        }
    }

    sanity_check(gcc_top, &config)?;
    Ok(config)
}

/// Hard asserts that catch driver bit-rot when config.gcc's interface moves.
fn sanity_check(gcc_top: &Path, config: &TargetConfig) -> Result<()> {
    if config.cpu_type.is_empty() {
        return Err(Error::other(format!(
            "config.gcc produced no cpu_type for {} — driver presets out of date?",
            config.triple
        )));
    }
    if config.md_file.is_empty() {
        return Err(Error::other(format!("empty md_file for {}", config.triple)));
    }
    let md_path = gcc_top.join("gcc/config").join(&config.md_file);
    if !md_path.is_file() {
        return Err(Error::other(format!(
            "md_file {} does not exist at {}",
            config.md_file,
            md_path.display()
        )));
    }
    for header in &config.tm_file {
        // A leading "./" marks a header generated into the build directory
        // (e.g. ./sysroot-suffix.h from t-sysroot-suffix); configure's own
        // existence check skips those too.
        if header.starts_with("./") {
            continue;
        }
        let path = gcc_top.join("gcc/config").join(header);
        if !path.is_file() {
            return Err(Error::other(format!(
                "tm_file entry {header} for {} does not exist at {}",
                config.triple,
                path.display()
            )));
        }
    }
    Ok(())
}
