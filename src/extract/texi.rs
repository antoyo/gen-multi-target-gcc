//! Parser for `gcc/doc/tm.texi.in`: the remaining raw target macros
//! (`@defmac` blocks) and the already-converted hooks (`@hook` directives).
//!
//! Line-oriented by design; the format is simple enough that plain string
//! operations are clearer than any pattern language.

use std::path::Path;

use crate::error::{Error, Result};

/// One documented target macro name (a `@defmac` or `@defmacx` line).
#[derive(Clone, Debug)]
pub struct MacroDocumentation {
    pub name: String,
    /// Parenthesized argument list as written, if any
    /// (e.g. `(@var{stream}, @var{name})`).
    pub arguments: Option<String>,
    /// Nearest `@node` heading above the block.
    pub node: String,
    /// Nearest `@section`/`@subsection` heading above the block.
    pub section: String,
    /// Documentation body of the block (shared by `@defmacx` siblings).
    pub body: String,
    /// 1-based line of the `@defmac`/`@defmacx` directive.
    pub line: u32,
    /// True for `@defmacx` (additional name sharing the previous block).
    pub is_continuation: bool,
}

/// Everything extracted from `tm.texi.in`.
#[derive(Clone, Debug, Default)]
pub struct TexiScan {
    pub macros: Vec<MacroDocumentation>,
    /// Hook macro names from `@hook TARGET_*` directives, in file order.
    pub hooks: Vec<String>,
}

pub fn parse_file(path: &Path) -> Result<TexiScan> {
    let text = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    parse(&text, path)
}

pub fn parse(text: &str, path: &Path) -> Result<TexiScan> {
    let mut scan = TexiScan::default();
    let mut node = String::new();
    let mut section = String::new();

    // Indices into scan.macros of the names declared by the block currently
    // being read; their shared body is filled in at `@end defmac`.
    let mut open_block: Vec<usize> = Vec::new();
    let mut body = String::new();

    for (index, line) in text.lines().enumerate() {
        let line_number = index as u32 + 1;

        if let Some(rest) = line.strip_prefix("@node ") {
            // `@node name, next, previous, up` — only the name matters.
            node = rest.split(',').next().unwrap_or(rest).trim().to_string();
        } else if let Some(rest) = line
            .strip_prefix("@section ")
            .or_else(|| line.strip_prefix("@subsection "))
        {
            section = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("@defmac ").or_else(|| {
            line.strip_prefix("@defmacx ")
        }) {
            let is_continuation = line.starts_with("@defmacx");
            if !is_continuation && !open_block.is_empty() {
                return Err(Error::Parse {
                    file: path.to_path_buf(),
                    line: line_number,
                    message: "@defmac while a previous @defmac block is still open".into(),
                });
            }
            let rest = rest.trim();
            let (name, arguments) = match rest.split_once(' ') {
                Some((name, argument_text)) => {
                    (name.to_string(), Some(argument_text.trim().to_string()))
                }
                None => (rest.to_string(), None),
            };
            open_block.push(scan.macros.len());
            scan.macros.push(MacroDocumentation {
                name,
                arguments,
                node: node.clone(),
                section: section.clone(),
                body: String::new(),
                line: line_number,
                is_continuation,
            });
        } else if line.trim_end() == "@end defmac" {
            if open_block.is_empty() {
                return Err(Error::Parse {
                    file: path.to_path_buf(),
                    line: line_number,
                    message: "@end defmac without an open @defmac".into(),
                });
            }
            let block_body = body.trim_end().to_string();
            for &macro_index in &open_block {
                scan.macros[macro_index].body = block_body.clone();
            }
            open_block.clear();
            body.clear();
        } else if let Some(rest) = line.strip_prefix("@hook ") {
            scan.hooks.push(rest.trim().to_string());
        } else if !open_block.is_empty() {
            body.push_str(line);
            body.push('\n');
        }
    }

    if !open_block.is_empty() {
        return Err(Error::Parse {
            file: path.to_path_buf(),
            line: 0,
            message: "unterminated @defmac block at end of file".into(),
        });
    }
    Ok(scan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn documentation_path() -> PathBuf {
        PathBuf::from("test.texi.in")
    }

    #[test]
    fn basic_blocks() {
        let text = "\
@node Storage Layout
@section Storage Layout
Intro text.

@defmac UNITS_PER_WORD
Number of storage units in a word.
@end defmac

@defmac ASM_OUTPUT_LABEL (@var{stream}, @var{name})
A C statement.
@end defmac

@hook TARGET_ASM_INTEGER

@defmac FIXED_REGISTERS
@defmacx CALL_USED_REGISTERS
Shared body for both names.
@end defmac
";
        let scan = parse(text, &documentation_path()).unwrap();
        assert_eq!(scan.macros.len(), 4);
        assert_eq!(scan.hooks, ["TARGET_ASM_INTEGER"]);

        let units = &scan.macros[0];
        assert_eq!(units.name, "UNITS_PER_WORD");
        assert_eq!(units.arguments, None);
        assert_eq!(units.node, "Storage Layout");
        assert_eq!(units.section, "Storage Layout");
        assert_eq!(units.body, "Number of storage units in a word.");
        assert!(!units.is_continuation);

        let label = &scan.macros[1];
        assert_eq!(label.name, "ASM_OUTPUT_LABEL");
        assert_eq!(label.arguments.as_deref(), Some("(@var{stream}, @var{name})"));

        let fixed = &scan.macros[2];
        let call_used = &scan.macros[3];
        assert_eq!(fixed.name, "FIXED_REGISTERS");
        assert!(!fixed.is_continuation);
        assert_eq!(call_used.name, "CALL_USED_REGISTERS");
        assert!(call_used.is_continuation);
        assert_eq!(fixed.body, call_used.body);
        assert_eq!(fixed.body, "Shared body for both names.");
    }

    #[test]
    fn unterminated_block_is_an_error() {
        let text = "@defmac FOO\nbody\n";
        assert!(parse(text, &documentation_path()).is_err());
    }
}
