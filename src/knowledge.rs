//! Knowledge manifests: the extracted facts about the GCC tree, persisted as
//! deterministic TOML under `knowledge/` and checked into this repository.
//!
//! Writing uses a small emitter (we control the shape); reading uses boml.
//! No timestamps — output depends only on the tree contents and the pinned
//! base revision, so re-running `extract` on the same tree is a no-op diff.

use std::path::{Path, PathBuf};

use boml::table::TomlTable;

use crate::error::{Error, Result};
use crate::extract::configgcc::TargetConfig;
use crate::extract::targetdef::Hook;

/// One hook record (from a *.def file) as persisted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookRecord {
    pub name: String,
    pub macro_name: String,
    /// "defhook" | "defhook-undoc" | "pod" | "podx".
    pub kind: String,
    /// Which .def file declares it (relative to the GCC top level).
    pub source: String,
    /// Dotted vector path (e.g. `gcc_target.asm_out`).
    pub path: String,
    pub c_type: String,
    pub parameters: String,
    pub default_initializer: String,
    pub line: u32,
}

impl HookRecord {
    pub fn from_hook(hook: &Hook, source: &str) -> HookRecord {
        HookRecord {
            name: hook.name.clone(),
            macro_name: hook.macro_name.clone(),
            kind: hook.kind.as_str().to_string(),
            source: source.to_string(),
            path: hook.struct_path.join("."),
            c_type: hook.c_type.clone(),
            parameters: hook.parameters.clone(),
            default_initializer: hook.default_initializer.clone(),
            line: hook.line,
        }
    }
}

/// One documented target macro with its usage aggregates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroRecord {
    pub name: String,
    pub node: String,
    pub section: String,
    pub line: u32,
    /// True if declared with @defmacx (shares the previous block).
    pub continuation: bool,
    pub core_code_uses: usize,
    pub core_conditional_uses: usize,
    pub core_file_count: usize,
    pub core_sample_files: Vec<String>,
    pub port_uses: usize,
    /// Number of ports (all 47) that #define this macro.
    pub defining_port_count: usize,
    /// Enabled prototype ports that #define it.
    pub defining_enabled_ports: Vec<String>,
    /// Ports whose definition body references .md-generated symbols.
    pub md_dependent_ports: Vec<String>,
}

/// The full manifest set.
#[derive(Clone, Debug, Default)]
pub struct Knowledge {
    pub base_revision: String,
    pub hooks: Vec<HookRecord>,
    pub macros: Vec<MacroRecord>,
    pub targets: Vec<TargetConfig>,
}

// ---------------------------------------------------------------------------
// TOML emission.

/// Minimal TOML value emitter; strings are always quoted and escaped.
pub struct TomlWriter {
    output: String,
}

impl TomlWriter {
    pub fn new(header_comment: &str) -> TomlWriter {
        let mut output = String::new();
        for line in header_comment.lines() {
            output.push_str("# ");
            output.push_str(line);
            output.push('\n');
        }
        TomlWriter { output }
    }

    pub fn table_header(&mut self, name: &str) {
        self.output.push('\n');
        self.output.push_str("[[");
        self.output.push_str(name);
        self.output.push_str("]]\n");
    }

    pub fn string(&mut self, key: &str, value: &str) {
        self.output.push_str(key);
        self.output.push_str(" = ");
        self.push_quoted(value);
        self.output.push('\n');
    }

    pub fn integer(&mut self, key: &str, value: usize) {
        self.output.push_str(key);
        self.output.push_str(" = ");
        self.output.push_str(&value.to_string());
        self.output.push('\n');
    }

    pub fn boolean(&mut self, key: &str, value: bool) {
        self.output.push_str(key);
        self.output.push_str(" = ");
        self.output.push_str(if value { "true" } else { "false" });
        self.output.push('\n');
    }

    pub fn string_array(&mut self, key: &str, values: &[String]) {
        self.output.push_str(key);
        self.output.push_str(" = [");
        for (index, value) in values.iter().enumerate() {
            if index > 0 {
                self.output.push_str(", ");
            }
            self.push_quoted(value);
        }
        self.output.push_str("]\n");
    }

    fn push_quoted(&mut self, value: &str) {
        self.output.push('"');
        for character in value.chars() {
            match character {
                '"' => self.output.push_str("\\\""),
                '\\' => self.output.push_str("\\\\"),
                '\n' => self.output.push_str("\\n"),
                '\t' => self.output.push_str("\\t"),
                '\r' => self.output.push_str("\\r"),
                control if (control as u32) < 0x20 => {
                    self.output.push_str(&format!("\\u{:04X}", control as u32));
                }
                other => self.output.push(other),
            }
        }
        self.output.push('"');
    }

    pub fn finish(self) -> String {
        self.output
    }
}

fn manifest_header(what: &str, base_revision: &str) -> String {
    format!(
        "{what} — generated by `gen-multi-target-gcc extract`.\n\
         GCC base revision: {base_revision}\n\
         Do not edit; overrides belong in knowledge/overrides.toml."
    )
}

pub fn render_hooks(knowledge: &Knowledge) -> String {
    let mut writer = TomlWriter::new(&manifest_header("Target hooks", &knowledge.base_revision));
    for hook in &knowledge.hooks {
        writer.table_header("hook");
        writer.string("name", &hook.name);
        writer.string("macro", &hook.macro_name);
        writer.string("kind", &hook.kind);
        writer.string("source", &hook.source);
        writer.string("path", &hook.path);
        writer.string("c_type", &hook.c_type);
        if !hook.parameters.is_empty() {
            writer.string("parameters", &hook.parameters);
        }
        writer.string("default", &hook.default_initializer);
        writer.integer("line", hook.line as usize);
    }
    writer.finish()
}

pub fn render_macros(knowledge: &Knowledge) -> String {
    let mut writer = TomlWriter::new(&manifest_header(
        "Documented raw target macros (@defmac) with usage aggregates",
        &knowledge.base_revision,
    ));
    for record in &knowledge.macros {
        writer.table_header("macro");
        writer.string("name", &record.name);
        writer.string("node", &record.node);
        writer.string("section", &record.section);
        writer.integer("line", record.line as usize);
        writer.boolean("continuation", record.continuation);
        writer.integer("core_code_uses", record.core_code_uses);
        writer.integer("core_conditional_uses", record.core_conditional_uses);
        writer.integer("core_file_count", record.core_file_count);
        writer.string_array("core_sample_files", &record.core_sample_files);
        writer.integer("port_uses", record.port_uses);
        writer.integer("defining_port_count", record.defining_port_count);
        writer.string_array("defining_enabled_ports", &record.defining_enabled_ports);
        writer.string_array("md_dependent_ports", &record.md_dependent_ports);
    }
    writer.finish()
}

pub fn render_targets(knowledge: &Knowledge) -> String {
    let mut writer = TomlWriter::new(&manifest_header(
        "Per-target config.gcc variables",
        &knowledge.base_revision,
    ));
    for target in &knowledge.targets {
        writer.table_header("target");
        writer.string("triple", &target.triple);
        writer.string("cpu_type", &target.cpu_type);
        writer.string("md_file", &target.md_file);
        writer.string("out_file", &target.out_file);
        writer.string("common_out_file", &target.common_out_file);
        writer.string("extra_modes", &target.extra_modes);
        writer.string("thread_file", &target.thread_file);
        writer.string_array("tm_file", &target.tm_file);
        writer.string_array("tm_p_file", &target.tm_p_file);
        writer.string_array("tm_d_file", &target.tm_d_file);
        writer.string_array("extra_objs", &target.extra_objs);
        writer.string_array("extra_gcc_objs", &target.extra_gcc_objs);
        writer.string_array("extra_options", &target.extra_options);
        writer.string_array("extra_headers", &target.extra_headers);
        writer.string_array("target_gtfiles", &target.target_gtfiles);
        writer.string_array("tmake_file", &target.tmake_file);
        writer.string_array("tm_defines", &target.tm_defines);
        writer.string_array("c_target_objs", &target.c_target_objs);
        writer.string_array("cxx_target_objs", &target.cxx_target_objs);
    }
    writer.finish()
}

// ---------------------------------------------------------------------------
// Reading back.

fn table_string(table: &TomlTable<'_>, key: &str, path: &Path) -> Result<String> {
    table.get_string(key).map(str::to_string).map_err(|_| Error::Parse {
        file: path.to_path_buf(),
        line: 0,
        message: format!("missing or non-string key `{key}`"),
    })
}

fn table_string_or_empty(table: &TomlTable<'_>, key: &str) -> String {
    table.get_string(key).unwrap_or("").to_string()
}

fn table_integer(table: &TomlTable<'_>, key: &str) -> usize {
    table.get_integer(key).unwrap_or(0) as usize
}

fn table_string_array(table: &TomlTable<'_>, key: &str) -> Vec<String> {
    match table.get_array(key) {
        Ok(array) => array
            .iter()
            .filter_map(|value| value.as_string().map(str::to_string))
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Iterate the tables of an array-of-tables key, applying `visit`.
fn for_each_table<Visit>(text: &str, path: &Path, key: &str, mut visit: Visit) -> Result<()>
where
    Visit: FnMut(&TomlTable<'_>) -> Result<()>,
{
    let toml = boml::parse(text).map_err(|parse_failure| Error::Parse {
        file: path.to_path_buf(),
        line: 0,
        message: format!("TOML parse error: {:?}", parse_failure.kind),
    })?;
    if let Ok(array) = toml.get_array(key) {
        for value in array.iter() {
            if let Some(table) = value.as_table() {
                visit(table)?;
            }
        }
    }
    Ok(())
}

pub fn read_hooks(path: &Path) -> Result<Vec<HookRecord>> {
    let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    let mut hooks = Vec::new();
    for_each_table(&text, path, "hook", |table| {
        hooks.push(HookRecord {
            name: table_string(table, "name", path)?,
            macro_name: table_string(table, "macro", path)?,
            kind: table_string(table, "kind", path)?,
            source: table_string(table, "source", path)?,
            path: table_string(table, "path", path)?,
            c_type: table_string(table, "c_type", path)?,
            parameters: table_string_or_empty(table, "parameters"),
            default_initializer: table_string_or_empty(table, "default"),
            line: table_integer(table, "line") as u32,
        });
        Ok(())
    })?;
    Ok(hooks)
}

pub fn read_macros(path: &Path) -> Result<Vec<MacroRecord>> {
    let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    let mut macros = Vec::new();
    for_each_table(&text, path, "macro", |table| {
        macros.push(MacroRecord {
            name: table_string(table, "name", path)?,
            node: table_string_or_empty(table, "node"),
            section: table_string_or_empty(table, "section"),
            line: table_integer(table, "line") as u32,
            continuation: table.get_boolean("continuation").unwrap_or(false),
            core_code_uses: table_integer(table, "core_code_uses"),
            core_conditional_uses: table_integer(table, "core_conditional_uses"),
            core_file_count: table_integer(table, "core_file_count"),
            core_sample_files: table_string_array(table, "core_sample_files"),
            port_uses: table_integer(table, "port_uses"),
            defining_port_count: table_integer(table, "defining_port_count"),
            defining_enabled_ports: table_string_array(table, "defining_enabled_ports"),
            md_dependent_ports: table_string_array(table, "md_dependent_ports"),
        });
        Ok(())
    })?;
    Ok(macros)
}

/// Manifest file names under the knowledge directory.
pub const HOOKS_MANIFEST: &str = "hooks.generated.toml";
pub const MACROS_MANIFEST: &str = "macros.generated.toml";
pub const TARGETS_MANIFEST: &str = "targets.generated.toml";

/// The knowledge directory, next to the tool's config file.
pub fn knowledge_directory(config_path: &Path) -> PathBuf {
    config_path.parent().map_or_else(|| PathBuf::from("knowledge"), |parent| {
        parent.join("knowledge")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_escapes_strings() {
        let mut writer = TomlWriter::new("header");
        writer.table_header("entry");
        writer.string("value", "a \"quoted\" \\ back\nline");
        let text = writer.finish();
        assert!(text.starts_with("# header\n"));
        assert!(text.contains(r#"value = "a \"quoted\" \\ back\nline""#));
    }

    #[test]
    fn hooks_round_trip() {
        let record = HookRecord {
            name: "integer".into(),
            macro_name: "TARGET_ASM_INTEGER".into(),
            kind: "defhook".into(),
            source: "gcc/target.def".into(),
            path: "gcc_target.asm_out".into(),
            c_type: "bool".into(),
            parameters: "(rtx x, unsigned int size, int aligned_p)".into(),
            default_initializer: "default_assemble_integer".into(),
            line: 62,
        };
        let knowledge = Knowledge {
            base_revision: "abc123".into(),
            hooks: vec![record.clone()],
            ..Knowledge::default()
        };
        let rendered = render_hooks(&knowledge);

        let scratch = std::env::temp_dir().join("gmt-hooks-round-trip.toml");
        std::fs::write(&scratch, &rendered).unwrap();
        let read_back = read_hooks(&scratch).unwrap();
        std::fs::remove_file(&scratch).ok();
        assert_eq!(read_back, vec![record]);
    }

    #[test]
    fn macros_round_trip() {
        let record = MacroRecord {
            name: "UNITS_PER_WORD".into(),
            node: "Storage Layout".into(),
            section: "Storage Layout".into(),
            line: 1000,
            continuation: false,
            core_code_uses: 245,
            core_conditional_uses: 3,
            core_file_count: 87,
            core_sample_files: vec!["gcc/expr.cc".into()],
            port_uses: 300,
            defining_port_count: 45,
            defining_enabled_ports: vec!["aarch64".into(), "i386".into(), "m68k".into()],
            md_dependent_ports: vec![],
        };
        let knowledge = Knowledge {
            base_revision: "abc123".into(),
            macros: vec![record.clone()],
            ..Knowledge::default()
        };
        let rendered = render_macros(&knowledge);

        let scratch = std::env::temp_dir().join("gmt-macros-round-trip.toml");
        std::fs::write(&scratch, &rendered).unwrap();
        let read_back = read_macros(&scratch).unwrap();
        std::fs::remove_file(&scratch).ok();
        assert_eq!(read_back, vec![record]);
    }
}
