//! Classification of the documented target macros into the work categories
//! that drive the patch-series phases:
//!
//! - `spec-macro`         (Class S): driver spec strings, absorbed by the
//!                        per-target `mt_driver_specs` capture.
//! - `per-port-only`      (Class D): no core dependence; ports keep their
//!                        native tm.h view, nothing to convert.
//! - `compile-time-constant` (Class L): used in core `#if` conditions or
//!                        shapes type layout; handled by the superset-headers
//!                        phase, not by hook conversion.
//! - `md-dependent`       : some port defines it in terms of .md-generated
//!                        symbols; convertible only after the ops-interface
//!                        phases.
//! - `trivially-convertible`: plain core-visible macro, convertible to a
//!                        hook/shim at any point.
//!
//! Mechanical rules first, then `knowledge/overrides.toml` wins field by
//! field. Unused-anywhere macros are reported for human review.

use std::collections::HashMap;
use std::path::Path;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::knowledge::{self, MacroRecord, TomlWriter, MACROS_MANIFEST};

pub const CLASSIFICATION_MANIFEST: &str = "classification.generated.toml";
pub const OVERRIDES_FILE: &str = "overrides.toml";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Category {
    SpecMacro,
    PerPortOnly,
    CompileTimeConstant,
    MdDependent,
    TriviallyConvertible,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::SpecMacro => "spec-macro",
            Category::PerPortOnly => "per-port-only",
            Category::CompileTimeConstant => "compile-time-constant",
            Category::MdDependent => "md-dependent",
            Category::TriviallyConvertible => "trivially-convertible",
        }
    }

    pub fn parse(text: &str) -> Option<Category> {
        Some(match text {
            "spec-macro" => Category::SpecMacro,
            "per-port-only" => Category::PerPortOnly,
            "compile-time-constant" => Category::CompileTimeConstant,
            "md-dependent" => Category::MdDependent,
            "trivially-convertible" => Category::TriviallyConvertible,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Classification {
    pub name: String,
    pub category: Category,
    /// Thematic batch (kebab-cased section) driving one commit per group.
    pub group: String,
    /// Core `#if` uses the conversion must also rewrite (informational).
    pub conditional_core_uses: usize,
    /// Why, when an override forced the category.
    pub override_reason: Option<String>,
    /// Skip reason (macro excluded from conversion work entirely).
    pub skip_reason: Option<String>,
}

/// Layout-shaping macros that must go through the superset-headers phase even
/// though nothing in their usage pattern says so mechanically. Seed list; the
/// overrides file can extend it.
const LAYOUT_MACROS: &[&str] = &[
    "FIRST_PSEUDO_REGISTER",
    "FIXED_REGISTERS",
    "CALL_USED_REGISTERS",
    "REG_ALLOC_ORDER",
    "REGISTER_NAMES",
    "N_REG_CLASSES",
    "REG_CLASS_NAMES",
    "REG_CLASS_CONTENTS",
    "MAX_BITS_PER_WORD",
    "BITS_PER_WORD",
    "UNITS_PER_WORD",
    "MIN_UNITS_PER_WORD",
    "POINTER_SIZE",
    "Pmode",
    "FUNCTION_MODE",
];

fn mechanical_category(record: &MacroRecord) -> Category {
    let driver_section = record.section.contains("Compilation Driver")
        || record.node == "Driver";
    if driver_section || record.name.ends_with("_SPEC") {
        return Category::SpecMacro;
    }
    // Class L is reserved for macros that shape type layout / array bounds;
    // plain `#ifdef MACRO` gates in core do NOT put a macro here — the
    // standard macro->hook conversion also rewrites those sites (their count
    // is carried into the classification as conversion-effort information).
    if LAYOUT_MACROS.contains(&record.name.as_str()) {
        return Category::CompileTimeConstant;
    }
    if record.core_code_uses == 0 && record.core_conditional_uses == 0 {
        return Category::PerPortOnly;
    }
    if !record.md_dependent_ports.is_empty() {
        return Category::MdDependent;
    }
    Category::TriviallyConvertible
}

fn group_of(record: &MacroRecord) -> String {
    let source = if record.section.is_empty() { &record.node } else { &record.section };
    let mut group = String::new();
    let mut previous_was_dash = true; // suppress leading dash
    for character in source.chars() {
        if character.is_ascii_alphanumeric() {
            group.push(character.to_ascii_lowercase());
            previous_was_dash = false;
        } else if !previous_was_dash {
            group.push('-');
            previous_was_dash = true;
        }
    }
    while group.ends_with('-') {
        group.pop();
    }
    if group.is_empty() { "misc".to_string() } else { group }
}

#[derive(Clone, Debug, Default)]
struct Override {
    category: Option<Category>,
    group: Option<String>,
    reason: Option<String>,
    skip: Option<String>,
}

fn read_overrides(path: &Path) -> Result<HashMap<String, Override>> {
    let mut overrides = HashMap::new();
    if !path.is_file() {
        return Ok(overrides);
    }
    let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    let toml = boml::parse(&text).map_err(|parse_failure| Error::Parse {
        file: path.to_path_buf(),
        line: 0,
        message: format!("TOML parse error: {:?}", parse_failure.kind),
    })?;
    let Ok(array) = toml.get_array("override") else {
        return Ok(overrides);
    };
    for value in array.iter() {
        let Some(table) = value.as_table() else { continue };
        let Ok(name) = table.get_string("name") else {
            return Err(Error::Parse {
                file: path.to_path_buf(),
                line: 0,
                message: "override entry without a `name`".into(),
            });
        };
        let mut entry = Override::default();
        if let Ok(category_text) = table.get_string("category") {
            entry.category = Some(Category::parse(category_text).ok_or_else(|| Error::Parse {
                file: path.to_path_buf(),
                line: 0,
                message: format!("unknown category {category_text:?} for {name}"),
            })?);
        }
        if let Ok(group) = table.get_string("group") {
            entry.group = Some(group.to_string());
        }
        if let Ok(reason) = table.get_string("reason") {
            entry.reason = Some(reason.to_string());
        }
        if let Ok(skip) = table.get_string("skip") {
            entry.skip = Some(skip.to_string());
        }
        overrides.insert(name.to_string(), entry);
    }
    Ok(overrides)
}

/// Classify all macros from the manifest; returns the list plus writes
/// `classification.generated.toml`.
pub fn run(config: &Config) -> Result<Vec<Classification>> {
    let directory = knowledge::knowledge_directory(&config.config_path);
    let macros_path = directory.join(MACROS_MANIFEST);
    if !macros_path.is_file() {
        return Err(Error::other(format!(
            "{} not found — run `extract` first",
            macros_path.display()
        )));
    }
    let macros = knowledge::read_macros(&macros_path)?;
    let overrides = read_overrides(&directory.join(OVERRIDES_FILE))?;

    // Overrides naming unknown macros are stale — hard error.
    for name in overrides.keys() {
        if !macros.iter().any(|record| &record.name == name) {
            return Err(Error::other(format!(
                "override for unknown macro {name} — remove it from {OVERRIDES_FILE} or re-run extract"
            )));
        }
    }

    let mut classifications = Vec::new();
    for record in &macros {
        let override_entry = overrides.get(&record.name);
        let mechanical = mechanical_category(record);
        let category =
            override_entry.and_then(|entry| entry.category).unwrap_or(mechanical);
        let group = override_entry
            .and_then(|entry| entry.group.clone())
            .unwrap_or_else(|| group_of(record));
        classifications.push(Classification {
            name: record.name.clone(),
            category,
            group,
            conditional_core_uses: record.core_conditional_uses,
            override_reason: override_entry.and_then(|entry| entry.reason.clone()),
            skip_reason: override_entry.and_then(|entry| entry.skip.clone()),
        });
    }

    // Persist.
    let mut writer = TomlWriter::new(
        "Macro classification — generated by `gen-multi-target-gcc classify`.\n\
         Mechanical rules + knowledge/overrides.toml. Do not edit.",
    );
    for classification in &classifications {
        writer.table_header("macro");
        writer.string("name", &classification.name);
        writer.string("category", classification.category.as_str());
        writer.string("group", &classification.group);
        writer.integer("conditional_core_uses", classification.conditional_core_uses);
        if let Some(reason) = &classification.override_reason {
            writer.string("override_reason", reason);
        }
        if let Some(skip) = &classification.skip_reason {
            writer.string("skip", skip);
        }
    }
    let output_path = directory.join(CLASSIFICATION_MANIFEST);
    std::fs::write(&output_path, writer.finish())
        .map_err(|error| Error::io(&output_path, error))?;

    // Summary.
    let mut counts: HashMap<Category, usize> = HashMap::new();
    for classification in &classifications {
        *counts.entry(classification.category).or_default() += 1;
    }
    println!("classified {} macros -> {}", classifications.len(), output_path.display());
    for category in [
        Category::TriviallyConvertible,
        Category::MdDependent,
        Category::CompileTimeConstant,
        Category::SpecMacro,
        Category::PerPortOnly,
    ] {
        println!(
            "  {:>24}: {}",
            category.as_str(),
            counts.get(&category).copied().unwrap_or(0)
        );
    }
    let overridden = classifications.iter().filter(|c| c.override_reason.is_some()).count();
    let skipped = classifications.iter().filter(|c| c.skip_reason.is_some()).count();
    if overridden + skipped > 0 {
        println!("  ({overridden} overridden, {skipped} skipped via {OVERRIDES_FILE})");
    }
    Ok(classifications)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str) -> MacroRecord {
        MacroRecord { name: name.to_string(), ..MacroRecord::default() }
    }

    #[test]
    fn spec_macros_by_name_and_section() {
        let mut asm_spec = record("ASM_SPEC");
        asm_spec.core_code_uses = 5;
        assert_eq!(mechanical_category(&asm_spec), Category::SpecMacro);

        let mut driver_macro = record("SWITCHES_NEED_SPACES");
        driver_macro.node = "Driver".into();
        assert_eq!(mechanical_category(&driver_macro), Category::SpecMacro);
    }

    #[test]
    fn usage_driven_rules() {
        let unused = record("SOME_PORT_DETAIL");
        assert_eq!(mechanical_category(&unused), Category::PerPortOnly);

        // A core `#if` gate alone does NOT make a macro Class L: the
        // conversion also rewrites those sites.
        let mut gate = record("SOME_GATE");
        gate.core_conditional_uses = 2;
        assert_eq!(mechanical_category(&gate), Category::TriviallyConvertible);

        let mut md_bound = record("SOME_MD_THING");
        md_bound.core_code_uses = 3;
        md_bound.md_dependent_ports = vec!["i386".into()];
        assert_eq!(mechanical_category(&md_bound), Category::MdDependent);

        let mut plain = record("SOME_PLAIN_VALUE");
        plain.core_code_uses = 3;
        assert_eq!(mechanical_category(&plain), Category::TriviallyConvertible);

        assert_eq!(mechanical_category(&record("UNITS_PER_WORD")), Category::CompileTimeConstant);
    }

    #[test]
    fn group_slugs() {
        let mut layout = record("X");
        layout.section = "Storage Layout".into();
        assert_eq!(group_of(&layout), "storage-layout");

        let mut driver = record("Y");
        driver.node = "Run-time Target".into();
        assert_eq!(group_of(&driver), "run-time-target");
    }
}
