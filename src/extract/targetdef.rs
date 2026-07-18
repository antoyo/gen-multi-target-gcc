//! Parser for GCC's `*.def` hook-definition DSL (`target.def`,
//! `common/common-target.def`, `c-family/c-target.def`, ...).
//!
//! Grammar (as used, not as C sees it):
//!   HOOK_VECTOR (INIT_MACRO, struct_name) ... HOOK_VECTOR_END (struct_name)
//!   #define HOOK_PREFIX "TARGET_..."   (applies to subsequent entries)
//!   DEFHOOK        (name, "documentation", return_type, (parameters), default_initializer)
//!   DEFHOOK_UNDOC  (name, "documentation-or-*", return_type, (parameters), default_initializer)
//!   DEFHOOKPOD     (name, "documentation", type, initializer)
//!   DEFHOOKPODX    (name, type, initializer)          -- NO documentation field
//!
//! Comments may appear between fields; documentation strings are adjacent C literals
//! with escapes and backslash-newline continuations. `DEFHOOK_UNDOC` also
//! appears inside `#define DEF_TARGET_INSN` bodies — those occurrences are in
//! preprocessor context and are skipped (the lexer classifies them for us).

use std::path::Path;

use crate::error::{Error, Result};
use crate::lexer::{Context, Kind, Lexer, Token};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HookKind {
    /// DEFHOOK: documented function hook.
    Fn,
    /// DEFHOOK_UNDOC.
    FnUndoc,
    /// DEFHOOKPOD: plain-old-data hook.
    Pod,
    /// DEFHOOKPODX: POD sharing the previous entry's documentation.
    PodX,
}

impl HookKind {
    pub fn as_str(self) -> &'static str {
        match self {
            HookKind::Fn => "defhook",
            HookKind::FnUndoc => "defhook-undoc",
            HookKind::Pod => "pod",
            HookKind::PodX => "podx",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Hook {
    pub kind: HookKind,
    /// Field name in the struct (e.g. `integer`).
    pub name: String,
    /// Override macro a port defines (HOOK_PREFIX + uppercase name,
    /// e.g. `TARGET_ASM_INTEGER`).
    pub macro_name: String,
    /// HOOK_VECTOR nesting, outermost first, including the root struct
    /// (e.g. `["gcc_target", "asm_out"]` — the field is
    /// `targetm.asm_out.integer`; skip the root to build the access path).
    pub struct_path: Vec<String>,
    /// Return type (Fn) or data type (Pod).
    pub c_type: String,
    /// Parameter list including parens; empty for POD hooks.
    pub parameters: String,
    /// Default initializer expression (may be empty).
    pub default_initializer: String,
    /// Documentation text ("*" marks intentionally-inline-undocumented).
    pub documentation: String,
    /// 1-based line of the entry in the .def file.
    pub line: u32,
}

/// Parse one `.def` file.
pub fn parse_file(path: &Path) -> Result<Vec<Hook>> {
    let source = std::fs::read_to_string(path).map_err(|error| Error::io(path, error))?;
    parse(&source, path)
}

pub fn parse(source: &str, path: &Path) -> Result<Vec<Hook>> {
    let tokens: Vec<Token> = Lexer::new(source).collect();
    let mut hooks = Vec::new();
    let mut prefix = String::from("TARGET_");
    let mut path_stack: Vec<String> = Vec::new();
    let mut token_index = 0usize;

    let parse_error = |token_at: Option<&Token>, message: &str| -> Error {
        Error::Parse {
            file: path.to_path_buf(),
            line: token_at.map_or(0, |token_value| token_value.line),
            message: message.to_string(),
        }
    };

    while token_index < tokens.len() {
        let token = &tokens[token_index];
        if token.kind != Kind::Ident {
            token_index += 1;
            continue;
        }
        let text = token.text(source);

        // `#define HOOK_PREFIX "..."` (in preprocessor context).
        if token.context == Context::PreprocDefine && text == "HOOK_PREFIX" {
            if let Some(next) = tokens.get(token_index + 1) {
                if next.kind == Kind::Str && next.context == Context::PreprocDefine {
                    prefix = unescape_c_string(next.text(source));
                }
            }
            token_index += 1;
            continue;
        }

        if token.context != Context::Code {
            token_index += 1;
            continue;
        }

        match text {
            "HOOK_VECTOR" => {
                let fields = collect_entry(source, &tokens, &mut token_index)
                    .ok_or_else(|| parse_error(Some(token), "malformed HOOK_VECTOR"))?;
                if fields.len() != 2 {
                    return Err(parse_error(Some(token), "HOOK_VECTOR expects 2 fields"));
                }
                path_stack.push(detokenize(source, &fields[1]));
            }
            "HOOK_VECTOR_END" => {
                let _ = collect_entry(source, &tokens, &mut token_index)
                    .ok_or_else(|| parse_error(Some(token), "malformed HOOK_VECTOR_END"))?;
                if path_stack.pop().is_none() {
                    return Err(parse_error(Some(token), "HOOK_VECTOR_END without HOOK_VECTOR"));
                }
            }
            "DEFHOOK" | "DEFHOOK_UNDOC" | "DEFHOOKPOD" | "DEFHOOKPODX" => {
                let kind = match text {
                    "DEFHOOK" => HookKind::Fn,
                    "DEFHOOK_UNDOC" => HookKind::FnUndoc,
                    "DEFHOOKPOD" => HookKind::Pod,
                    _ => HookKind::PodX,
                };
                let line = token.line;
                let fields = collect_entry(source, &tokens, &mut token_index)
                    .ok_or_else(|| parse_error(Some(token), "malformed hook entry"))?;

                let expected = match kind {
                    HookKind::Fn | HookKind::FnUndoc => 5,
                    HookKind::Pod => 4,
                    HookKind::PodX => 3,
                };
                if fields.len() != expected {
                    return Err(parse_error(
                        Some(token),
                        &format!(
                            "{text} expects {expected} fields, found {} (entry at line {line})",
                            fields.len()
                        ),
                    ));
                }

                let name = detokenize(source, &fields[0]);
                let (documentation_field, type_index) = match kind {
                    HookKind::PodX => (None, 1),
                    _ => (Some(&fields[1]), 2),
                };
                let documentation = documentation_field.map_or(String::new(), |field| collect_documentation(source, field));
                let c_type = detokenize(source, &fields[type_index]);
                let (parameters, initializer_index) = match kind {
                    HookKind::Fn | HookKind::FnUndoc => (detokenize(source, &fields[3]), 4),
                    _ => (String::new(), type_index + 1),
                };
                let default_initializer = detokenize(source, &fields[initializer_index]);

                hooks.push(Hook {
                    kind,
                    macro_name: format!("{prefix}{}", name.to_uppercase()),
                    name,
                    struct_path: path_stack.clone(),
                    c_type,
                    parameters,
                    default_initializer,
                    documentation,
                    line,
                });
            }
            _ => {}
        }
        token_index += 1;
    }

    if !path_stack.is_empty() {
        return Err(parse_error(None, &format!("unclosed HOOK_VECTOR: {path_stack:?}")));
    }
    Ok(hooks)
}

/// With `cursor` at the macro-name token, consume `( ... )` and return the token
/// runs of each top-level-comma-separated field. Leaves `cursor` at the closing
/// paren.
fn collect_entry<'token>(
    source: &str,
    tokens: &'token [Token],
    cursor: &mut usize,
) -> Option<Vec<Vec<&'token Token>>> {
    let mut probe = *cursor + 1;
    let open = tokens.get(probe)?;
    if !(open.kind == Kind::Punct && open.text(source) == "(") {
        return None;
    }
    probe += 1;
    let mut depth = 1usize;
    let mut fields: Vec<Vec<&Token>> = vec![Vec::new()];
    while depth > 0 {
        let token = tokens.get(probe)?;
        if token.kind == Kind::Punct {
            match token.text(source) {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                "," if depth == 1 => {
                    fields.push(Vec::new());
                    probe += 1;
                    continue;
                }
                _ => {}
            }
        }
        fields.last_mut().unwrap().push(token);
        probe += 1;
    }
    *cursor = probe;
    if fields.len() == 1 && fields[0].is_empty() {
        fields.clear();
    }
    Some(fields)
}

/// Reconstruct readable text from a token run (comments were skipped by the
/// lexer; spacing is normalized).
fn detokenize(source: &str, tokens: &[&Token]) -> String {
    let mut output = String::new();
    for (index, token) in tokens.iter().enumerate() {
        let text = token.text(source);
        if index > 0 {
            let no_space_before = matches!(text, ")" | "," | ";" | "]");
            let previous = tokens[index - 1].text(source);
            let no_space_after_prev = matches!(previous, "(" | "[" | "::" | "~");
            if !no_space_before && !no_space_after_prev {
                output.push(' ');
            }
        }
        output.push_str(text);
    }
    output
}

/// Concatenate and unescape the string literals of a documentation field.
fn collect_documentation(source: &str, tokens: &[&Token]) -> String {
    let mut output = String::new();
    for token in tokens {
        if token.kind == Kind::Str {
            output.push_str(&unescape_c_string(token.text(source)));
        }
    }
    output
}

/// Unescape a C string literal (including its quotes). Handles the escapes
/// that appear in .def docs; unknown escapes are kept verbatim.
fn unescape_c_string(literal: &str) -> String {
    let inner = literal
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(literal);
    let bytes = inner.as_bytes();
    let mut output = String::with_capacity(inner.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'\\' && index + 1 < bytes.len() {
            match bytes[index + 1] {
                b'n' => {
                    output.push('\n');
                    index += 2;
                }
                b't' => {
                    output.push('\t');
                    index += 2;
                }
                b'"' => {
                    output.push('"');
                    index += 2;
                }
                b'\'' => {
                    output.push('\'');
                    index += 2;
                }
                b'\\' => {
                    output.push('\\');
                    index += 2;
                }
                b'\n' => index += 2,                       // line continuation
                b'\r' if bytes.get(index + 2) == Some(&b'\n') => index += 3,
                other => {
                    output.push('\\');
                    output.push(other as char);
                    index += 2;
                }
            }
        } else {
            output.push(bytes[index] as char);
            index += 1;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn definition_path() -> PathBuf {
        PathBuf::from("test.def")
    }

    #[test]
    fn basic_defhook() {
        let source = r#"
HOOK_VECTOR (TARGET_INITIALIZER, gcc_target)
#undef HOOK_PREFIX
#define HOOK_PREFIX "TARGET_ASM_"
HOOK_VECTOR (TARGET_ASM_OUT, asm_out)

/* leading comment.  */
DEFHOOK
(integer,
 "Doc line one\n\
continued.",
 /* interior comment */
 bool, (rtx x, unsigned int size, int aligned_p),
 default_assemble_integer)

DEFHOOKPOD (aligned_op, "*", struct asm_int_op, TARGET_ASM_ALIGNED_INT_OP)
DEFHOOKPODX (close_paren, const char *, ")")

HOOK_VECTOR_END (asm_out)
HOOK_VECTOR_END (gcc_target)
"#;
        let hooks = parse(source, &definition_path()).unwrap();
        assert_eq!(hooks.len(), 3);

        let h = &hooks[0];
        assert_eq!(h.kind, HookKind::Fn);
        assert_eq!(h.name, "integer");
        assert_eq!(h.macro_name, "TARGET_ASM_INTEGER");
        assert_eq!(h.struct_path, ["gcc_target", "asm_out"]);
        assert_eq!(h.c_type, "bool");
        assert_eq!(h.parameters, "(rtx x, unsigned int size, int aligned_p)");
        assert_eq!(h.default_initializer, "default_assemble_integer");
        assert_eq!(h.documentation, "Doc line one\ncontinued.");

        let pod = &hooks[1];
        assert_eq!(pod.kind, HookKind::Pod);
        assert_eq!(pod.c_type, "struct asm_int_op");
        assert_eq!(pod.documentation, "*");

        let podx = &hooks[2];
        assert_eq!(podx.kind, HookKind::PodX);
        assert_eq!(podx.name, "close_paren");
        assert_eq!(podx.c_type, "const char *");
        assert_eq!(podx.default_initializer, "\")\"");
    }

    #[test]
    fn skips_defhook_in_define_body() {
        // The DEF_TARGET_INSN wrapper defines DEFHOOK_UNDOC entries inside a
        // macro body; those are preprocessor context and must be skipped.
        let source = "#define DEF_TARGET_INSN(NAME, PROTO) \\\n  DEFHOOK_UNDOC (have_##NAME, \"*\", bool, (void), false)\nDEFHOOKPODX (real_one, int, 0)\n";
        let hooks = parse(source, &definition_path()).unwrap();
        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].name, "real_one");
    }
}
