//! Knowledge extraction: parsing GCC's own metadata files into manifests.

pub mod configgcc;
pub mod targetdef;
pub mod texi;
pub mod usage;

use std::collections::HashSet;

use crate::config::Config;
use crate::error::{Error, Result};
use crate::gitio::Git;
use crate::knowledge::{
    self, HookRecord, Knowledge, MacroRecord, HOOKS_MANIFEST, MACROS_MANIFEST, TARGETS_MANIFEST,
};

/// The hook-definition files sharing the DEFHOOK grammar. Missing ones (e.g.
/// languages not present) are skipped silently.
const HOOK_DEFINITION_FILES: &[&str] = &[
    "gcc/target.def",
    "gcc/common/common-target.def",
    "gcc/c-family/c-target.def",
    "gcc/d/d-target.def",
    "gcc/rust/rust-target.def",
    "gcc/jit/jit-target.def",
];

/// Run the full extraction; write (or with `check`, diff) the manifests.
pub fn run(config: &Config, check: bool) -> Result<()> {
    let gcc_top = &config.gcc_directory;

    // Record what was actually scanned: the tree's current HEAD.
    let git = Git::new(gcc_top);
    let head = git.rev_parse("HEAD")?;
    if head != config.base_revision {
        eprintln!(
            "warning: gcc HEAD {} differs from pinned base_revision {}; manifests will record HEAD",
            &head[..12.min(head.len())],
            &config.base_revision[..12.min(config.base_revision.len())]
        );
    }

    // Hooks from every *.def file present.
    let mut hooks: Vec<HookRecord> = Vec::new();
    for relative_path in HOOK_DEFINITION_FILES {
        let path = gcc_top.join(relative_path);
        if !path.is_file() {
            continue;
        }
        for hook in targetdef::parse_file(&path)? {
            hooks.push(HookRecord::from_hook(&hook, relative_path));
        }
    }

    // Documented macros + usage aggregates.
    let texi_scan = texi::parse_file(&gcc_top.join("gcc/doc/tm.texi.in"))?;
    let tracked_names: HashSet<String> =
        texi_scan.macros.iter().map(|entry| entry.name.clone()).collect();
    let usage_scan = usage::scan(gcc_top, &tracked_names)?;

    let enabled_ports: Vec<String> =
        config.targets.iter().map(|triple| port_for_triple(triple)).collect();

    let mut macros: Vec<MacroRecord> = Vec::new();
    for entry in &texi_scan.macros {
        let empty = usage::UsageSummary::default();
        let usage = usage_scan.summaries.get(&entry.name).unwrap_or(&empty);
        macros.push(MacroRecord {
            name: entry.name.clone(),
            node: entry.node.clone(),
            section: entry.section.clone(),
            line: entry.line,
            continuation: entry.is_continuation,
            core_code_uses: usage.core_code_uses,
            core_conditional_uses: usage.core_conditional_uses,
            core_file_count: usage.core_file_count,
            core_sample_files: usage
                .core_sample_files
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            port_uses: usage.port_uses,
            defining_port_count: usage.defining_ports.len(),
            defining_enabled_ports: usage
                .defining_ports
                .iter()
                .filter(|port| enabled_ports.contains(port))
                .cloned()
                .collect(),
            md_dependent_ports: usage.md_dependent_ports.clone(),
        });
    }
    // Manifest order: by name for stable diffs (texi order shifts with docs).
    macros.sort_by(|first, second| first.name.cmp(&second.name));

    // Per-target config.gcc variables.
    let mut targets = Vec::new();
    for triple in &config.targets {
        targets.push(configgcc::extract(gcc_top, triple)?);
    }

    let knowledge_set = Knowledge { base_revision: head, hooks, macros, targets };

    let directory = knowledge::knowledge_directory(&config.config_path);
    std::fs::create_dir_all(&directory).map_err(|error| Error::io(&directory, error))?;

    let outputs = [
        (HOOKS_MANIFEST, knowledge::render_hooks(&knowledge_set)),
        (MACROS_MANIFEST, knowledge::render_macros(&knowledge_set)),
        (TARGETS_MANIFEST, knowledge::render_targets(&knowledge_set)),
    ];

    let mut drifted = Vec::new();
    for (file_name, rendered) in &outputs {
        let path = directory.join(file_name);
        if check {
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            if existing != *rendered {
                drifted.push(*file_name);
            }
        } else {
            std::fs::write(&path, rendered).map_err(|error| Error::io(&path, error))?;
            println!("wrote {}", path.display());
        }
    }

    if check {
        if drifted.is_empty() {
            println!(
                "manifests are up to date ({} hooks, {} macros, {} targets)",
                knowledge_set.hooks.len(),
                knowledge_set.macros.len(),
                knowledge_set.targets.len()
            );
            Ok(())
        } else {
            Err(Error::other(format!(
                "manifest drift in: {} — re-run `extract` and review the diff",
                drifted.join(", ")
            )))
        }
    } else {
        println!(
            "extracted {} hooks, {} macros ({} files scanned), {} targets",
            knowledge_set.hooks.len(),
            knowledge_set.macros.len(),
            usage_scan.files_scanned,
            knowledge_set.targets.len()
        );
        Ok(())
    }
}

/// Port directory name (gcc/config/<port>) for an enabled triple: usually the
/// tag, but x86_64/i?86 triples share the i386 port directory.
pub fn port_for_triple(triple: &str) -> String {
    let tag = Config::tag(triple);
    match tag {
        "x86_64" | "i386" | "i486" | "i586" | "i686" => "i386".to_string(),
        _ => tag.to_string(),
    }
}
