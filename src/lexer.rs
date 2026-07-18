//! Minimal C/C++ token scanner for GCC sources.
//!
//! This is NOT a parser. It exists so that scan-driven rewrites can:
//!   - find identifier tokens (macro/hook names) outside comments and literals,
//!   - classify the context of each token (code vs preprocessor line kinds),
//!   - check parenthesis balance before/after a rewrite.
//!
//! Handled: `//` and `/* */` comments, string/char literals with escapes, raw
//! strings (`R"delimiter(...)delimiter"` with prefixes), backslash line continuations
//! (between tokens, inside `//` comments, and in preprocessor logical lines),
//! and preprocessor line structure (`#if`/`#define`/`#include`/other).
//!
//! Known limitation (irrelevant in practice for GCC sources): a backslash
//! continuation *inside* an identifier or number is not spliced.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Context {
    /// Ordinary code.
    Code,
    /// Inside the condition of `#if` / `#ifdef` / `#ifndef` / `#elif` variants.
    PreprocCond,
    /// Inside a `#define` / `#undef` logical line.
    PreprocDefine,
    /// Inside an `#include` / `#include_next` / `#import` line.
    PreprocInclude,
    /// Inside any other preprocessor line (`#pragma`, `#error`, ...).
    PreprocOther,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Ident,
    Number,
    Str,
    Char,
    /// A single punctuation byte. Multi-byte operators are emitted byte by byte.
    Punct,
}

#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    /// Byte range in the source.
    pub start: usize,
    pub end: usize,
    /// 1-based line of the token start.
    pub line: u32,
    pub context: Context,
}

impl Token {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end]
    }
}

pub struct Lexer<'a> {
    source: &'a [u8],
    position: usize,
    line: u32,
    /// Only whitespace/comments seen since the last (unescaped) newline.
    at_line_start: bool,
    /// Some(context) while inside a preprocessor logical line.
    preproc: Option<Context>,
    /// The next emitted identifier is the directive word right after `#`.
    expect_directive: bool,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Lexer {
            source: source.as_bytes(),
            position: 0,
            line: 1,
            at_line_start: true,
            preproc: None,
            expect_directive: false,
        }
    }

    fn peek(&self, offset: usize) -> u8 {
        *self.source.get(self.position + offset).unwrap_or(&0)
    }

    fn context(&self) -> Context {
        self.preproc.unwrap_or(Context::Code)
    }

    /// Consume a newline (`\n` or `\r\n`) at the current position.
    fn eat_newline(&mut self) {
        if self.peek(0) == b'\r' && self.peek(1) == b'\n' {
            self.position += 2;
        } else {
            self.position += 1;
        }
        self.line += 1;
    }

    /// True (and consumed) if the current position is a backslash-newline.
    fn eat_continuation(&mut self) -> bool {
        if self.peek(0) == b'\\'
            && (self.peek(1) == b'\n' || (self.peek(1) == b'\r' && self.peek(2) == b'\n'))
        {
            self.position += 1;
            self.eat_newline();
            true
        } else {
            false
        }
    }

    /// Skip whitespace and comments; maintain line/preproc state.
    fn skip_trivia(&mut self) {
        loop {
            match self.peek(0) {
                0 if self.position >= self.source.len() => return,
                b'\n' | b'\r' => {
                    // eat_newline handles \r\n; a lone \r is treated as a newline too.
                    self.eat_newline();
                    self.at_line_start = true;
                    self.preproc = None;
                    self.expect_directive = false;
                }
                b' ' | b'\t' | 0x0b | 0x0c => self.position += 1,
                b'\\' if self.eat_continuation() => {
                    // Logical line continues: preproc state is preserved.
                }
                b'/' if self.peek(1) == b'/' => {
                    self.position += 2;
                    loop {
                        match self.peek(0) {
                            0 if self.position >= self.source.len() => return,
                            b'\n' | b'\r' => break, // newline handled by outer loop
                            b'\\' if self.eat_continuation() => {} // comment continues
                            _ => self.position += 1,
                        }
                    }
                }
                b'/' if self.peek(1) == b'*' => {
                    self.position += 2;
                    loop {
                        match self.peek(0) {
                            0 if self.position >= self.source.len() => return,
                            b'*' if self.peek(1) == b'/' => {
                                self.position += 2;
                                break;
                            }
                            b'\n' | b'\r' => self.eat_newline(),
                            _ => self.position += 1,
                        }
                    }
                    // A block comment does not clear at_line_start:
                    // `/* x */ #define Y` is a valid directive line.
                }
                _ => return,
            }
        }
    }

    fn scan_ident(&mut self) -> (usize, usize) {
        let start = self.position;
        while matches!(self.peek(0), b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'$') {
            self.position += 1;
        }
        (start, self.position)
    }

    /// Scan a `"..."` or `'...'` literal body (opening delimiter already consumed).
    fn scan_quoted(&mut self, quote: u8) {
        loop {
            match self.peek(0) {
                0 if self.position >= self.source.len() => return, // unterminated; tolerate
                b'\\' => {
                    // Escape: consume backslash + next char (which may be a newline).
                    self.position += 1;
                    match self.peek(0) {
                        b'\n' | b'\r' => self.eat_newline(),
                        0 if self.position >= self.source.len() => return,
                        _ => self.position += 1,
                    }
                }
                b'\n' | b'\r' => return, // unterminated on this line; tolerate
                other => {
                    self.position += 1;
                    if other == quote {
                        return;
                    }
                }
            }
        }
    }

    /// Scan `R"delimiter( ... )delimiter"`; `position` is at the opening `"`.
    fn scan_raw_string(&mut self) {
        debug_assert_eq!(self.peek(0), b'"');
        self.position += 1;
        let delimiter_start = self.position;
        while self.peek(0) != b'(' && self.position < self.source.len() && self.peek(0) != b'"' {
            self.position += 1;
        }
        let delimiter: Vec<u8> = self.source[delimiter_start..self.position].to_vec();
        if self.peek(0) == b'(' {
            self.position += 1;
        }
        // Look for `)delimiter"`.
        loop {
            match self.peek(0) {
                0 if self.position >= self.source.len() => return, // unterminated; tolerate
                b'\n' | b'\r' => self.eat_newline(),
                b')' => {
                    let end_probe = self.position + 1;
                    let close = end_probe + delimiter.len();
                    if self.source.get(end_probe..close) == Some(&delimiter[..])
                        && self.source.get(close) == Some(&b'"')
                    {
                        self.position = close + 1;
                        return;
                    }
                    self.position += 1;
                }
                _ => self.position += 1,
            }
        }
    }

    fn directive_ctx(word: &[u8]) -> Context {
        match word {
            b"if" | b"ifdef" | b"ifndef" | b"elif" | b"elifdef" | b"elifndef" => Context::PreprocCond,
            b"define" | b"undef" => Context::PreprocDefine,
            b"include" | b"include_next" | b"import" => Context::PreprocInclude,
            _ => Context::PreprocOther,
        }
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        self.skip_trivia();
        if self.position >= self.source.len() {
            return None;
        }
        let start = self.position;
        let line = self.line;
        let byte = self.peek(0);

        // Preprocessor directive start.
        if byte == b'#' && self.at_line_start {
            self.position += 1;
            self.at_line_start = false;
            // Context refined once the directive word is read; `#` itself is Other.
            self.preproc = Some(Context::PreprocOther);
            self.expect_directive = true;
            return Some(Token { kind: Kind::Punct, start, end: self.position, line, context: Context::PreprocOther });
        }
        self.at_line_start = false;

        // Identifier (possibly a string prefix).
        if matches!(byte, b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'$') {
            let (identifier_start, identifier_end) = self.scan_ident();
            let word = &self.source[identifier_start..identifier_end];
            if self.expect_directive {
                self.expect_directive = false;
                let context = Self::directive_ctx(word);
                self.preproc = Some(context);
                return Some(Token { kind: Kind::Ident, start: identifier_start, end: identifier_end, line, context });
            }
            // Raw string or prefixed literal?
            if self.peek(0) == b'"' {
                if matches!(word, b"R" | b"u8R" | b"uR" | b"UR" | b"LR") {
                    self.scan_raw_string();
                    return Some(Token { kind: Kind::Str, start: identifier_start, end: self.position, line, context: self.context() });
                }
                if matches!(word, b"u8" | b"u" | b"U" | b"L") {
                    self.position += 1;
                    self.scan_quoted(b'"');
                    return Some(Token { kind: Kind::Str, start: identifier_start, end: self.position, line, context: self.context() });
                }
            }
            if self.peek(0) == b'\'' && matches!(word, b"u8" | b"u" | b"U" | b"L") {
                self.position += 1;
                self.scan_quoted(b'\'');
                return Some(Token { kind: Kind::Char, start: identifier_start, end: self.position, line, context: self.context() });
            }
            return Some(Token { kind: Kind::Ident, start: identifier_start, end: identifier_end, line, context: self.context() });
        }

        // Number (we do not interpret it; consume the preprocessing-number shape).
        if byte.is_ascii_digit() || (byte == b'.' && self.peek(1).is_ascii_digit()) {
            self.position += 1;
            loop {
                let next_byte = self.peek(0);
                if matches!(next_byte, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'.' | b'\'') {
                    // 'e'/'E'/'p'/'P' exponents may be followed by a sign.
                    self.position += 1;
                    if matches!(next_byte, b'e' | b'E' | b'p' | b'P')
                        && matches!(self.peek(0), b'+' | b'-')
                    {
                        self.position += 1;
                    }
                } else {
                    break;
                }
            }
            return Some(Token { kind: Kind::Number, start, end: self.position, line, context: self.context() });
        }

        if byte == b'"' {
            self.position += 1;
            self.scan_quoted(b'"');
            return Some(Token { kind: Kind::Str, start, end: self.position, line, context: self.context() });
        }
        if byte == b'\'' {
            self.position += 1;
            self.scan_quoted(b'\'');
            return Some(Token { kind: Kind::Char, start, end: self.position, line, context: self.context() });
        }

        // Any other byte: single punctuation token.
        self.position += 1;
        Some(Token { kind: Kind::Punct, start, end: self.position, line, context: self.context() })
    }
}

/// Parenthesis/bracket/brace balance of the token stream (comments and
/// literals excluded by construction). Returns (parens, brackets, braces).
pub fn balance(source: &str) -> (i64, i64, i64) {
    let (mut p, mut k, mut b) = (0i64, 0i64, 0i64);
    for t in Lexer::new(source) {
        if t.kind == Kind::Punct {
            match source.as_bytes()[t.start] {
                b'(' => p += 1,
                b')' => p -= 1,
                b'[' => k += 1,
                b']' => k -= 1,
                b'{' => b += 1,
                b'}' => b -= 1,
                _ => {}
            }
        }
    }
    (p, k, b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identifiers(source: &str) -> Vec<(String, Context)> {
        Lexer::new(source)
            .filter(|t| t.kind == Kind::Ident)
            .map(|t| (t.text(source).to_string(), t.context))
            .collect()
    }

    #[test]
    fn comments_and_strings_are_skipped() {
        let source = r#"
int a; // ignore b
/* ignore c
   still ignoring d */
const char *s = "not_an_ident /* nope */ // nope";
char q = 'x';
"#;
        let names: Vec<String> = identifiers(source).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["int", "a", "const", "char", "s", "char", "q"]);
    }

    #[test]
    fn string_escapes() {
        let source = r#"f("a\"b", 'c', '\'', "d\\");"#;
        let names: Vec<String> = identifiers(source).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["f"]);
        assert_eq!(balance(source), (0, 0, 0));
    }

    #[test]
    fn raw_strings() {
        let source = r###"x = R"foo(hello "world" (unbalanced) foo)" still)foo" tail; y"###;
        let names: Vec<String> = identifiers(source).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["x", "tail", "y"]);
    }

    #[test]
    fn preproc_contexts() {
        let source = "#if defined(FOO) \\\n  && BAR\nint baz;\n#define QUX 1\n#include <stdio.h>\n#pragma GCC poison ZAP\n";
        let got = identifiers(source);
        let expect = [
            ("if", Context::PreprocCond),
            ("defined", Context::PreprocCond),
            ("FOO", Context::PreprocCond),
            ("BAR", Context::PreprocCond), // continuation keeps the #if context
            ("int", Context::Code),
            ("baz", Context::Code),
            ("define", Context::PreprocDefine),
            ("QUX", Context::PreprocDefine),
            ("include", Context::PreprocInclude),
            ("stdio", Context::PreprocInclude),
            ("h", Context::PreprocInclude),
            ("pragma", Context::PreprocOther),
            ("GCC", Context::PreprocOther),
            ("poison", Context::PreprocOther),
            ("ZAP", Context::PreprocOther),
        ];
        let got_pairs: Vec<(&str, Context)> = got.iter().map(|(text, context)| (text.as_str(), *context)).collect();
        assert_eq!(got_pairs, expect);
    }

    #[test]
    fn hash_not_at_line_start_is_plain_punct() {
        // `a # b` (e.g. inside a macro body use of #/##) must not open a directive.
        let source = "int a;\nx = a #b;\n";
        let got = identifiers(source);
        assert!(got.iter().all(|(_, context)| *context == Context::Code));
    }

    #[test]
    fn continued_line_comment() {
        let source = "// comment continues \\\nstill comment\nint real;\n";
        let names: Vec<String> = identifiers(source).into_iter().map(|(name, _)| name).collect();
        assert_eq!(names, ["int", "real"]);
    }

    #[test]
    fn line_numbers() {
        let source = "a\nb\n  c\n";
        let lines: Vec<u32> = Lexer::new(source).map(|t| t.line).collect();
        assert_eq!(lines, [1, 2, 3]);
    }

    #[test]
    fn comment_before_directive() {
        let source = "/* c */ #define X 1\n";
        let got = identifiers(source);
        assert_eq!(got[0], ("define".to_string(), Context::PreprocDefine));
        assert_eq!(got[1], ("X".to_string(), Context::PreprocDefine));
    }
}
