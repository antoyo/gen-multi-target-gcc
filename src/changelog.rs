//! GCC ChangeLog commit-message construction.
//!
//! Messages are generated from transform metadata (never diff-scraped) and
//! must satisfy `contrib/gcc-changelog/git_check_commit.py`. The ChangeLog
//! location list is parsed at runtime from that checker's source
//! (`git_commit.py`) so drift in GCC's expectations trips loudly here.

use std::path::{Path, PathBuf};

use crate::engine::LogEntry;
use crate::error::{Error, Result};

/// Total line width for entry wrapping (tab counts as 8 columns). The hard
/// checker limit is 100; GCC convention is 80.
const WRAP_COLUMNS: usize = 80;
const TAB_WIDTH: usize = 8;

/// The valid ChangeLog directories, parsed from
/// `contrib/gcc-changelog/git_commit.py` (`default_changelog_locations`).
pub struct ChangeLogLocations {
    directories: Vec<String>,
}

impl ChangeLogLocations {
    pub fn load(gcc_top: &Path) -> Result<ChangeLogLocations> {
        let path = gcc_top.join("contrib/gcc-changelog/git_commit.py");
        let text = std::fs::read_to_string(&path).map_err(|error| Error::io(&path, error))?;
        let start = text.find("default_changelog_locations").ok_or_else(|| Error::Parse {
            file: path.clone(),
            line: 0,
            message: "default_changelog_locations not found — checker layout changed?".into(),
        })?;
        let brace = text[start..].find('{').ok_or_else(|| Error::Parse {
            file: path.clone(),
            line: 0,
            message: "no `{` after default_changelog_locations".into(),
        })?;
        let after = &text[start + brace + 1..];
        let end = after.find('}').ok_or_else(|| Error::Parse {
            file: path.clone(),
            line: 0,
            message: "unterminated default_changelog_locations set".into(),
        })?;
        let mut directories = Vec::new();
        for piece in after[..end].split(',') {
            let piece = piece.trim().trim_matches(|quote| quote == '\'' || quote == '"');
            if !piece.is_empty() && !piece.starts_with('#') {
                directories.push(piece.to_string());
            }
        }
        if !directories.iter().any(|directory| directory == "gcc") {
            return Err(Error::Parse {
                file: path,
                line: 0,
                message: "parsed location list lacks `gcc` — parse error?".into(),
            });
        }
        // Longest-prefix matching wants longest first.
        directories.sort_by_key(|directory| std::cmp::Reverse(directory.len()));
        Ok(ChangeLogLocations { directories })
    }

    /// The ChangeLog directory covering `file` (longest prefix), plus the
    /// path relative to it.
    pub fn location_for<'file>(&self, file: &'file str) -> Option<(&str, &'file str)> {
        for directory in &self.directories {
            if let Some(rest) = file.strip_prefix(directory.as_str()) {
                if let Some(relative) = rest.strip_prefix('/') {
                    return Some((directory, relative));
                }
            }
        }
        None
    }
}

/// Build a conforming commit message.
///
/// Layout: title, blank, body paragraphs, blank, per-directory ChangeLog
/// blocks, optional Co-Authored-By trailers.
pub fn build_message(
    locations: &ChangeLogLocations,
    title: &str,
    body_paragraphs: &[String],
    log_entries: &[LogEntry],
    co_authors: &[String],
) -> Result<String> {
    if title.trim().is_empty() || title.len() > 100 {
        return Err(Error::other(format!("bad commit title: {title:?}")));
    }

    // Group entries by ChangeLog directory, preserving order of first
    // appearance (both of directories and of entries).
    let mut groups: Vec<(String, Vec<(String, &LogEntry)>)> = Vec::new();
    for entry in log_entries {
        let file_text = entry.file.to_string_lossy();
        let (directory, relative) =
            locations.location_for(&file_text).ok_or_else(|| Error::other(format!(
                "no ChangeLog location covers {file_text} — invalid path in a LogEntry"
            )))?;
        let directory = directory.to_string();
        let relative = relative.to_string();
        match groups.iter_mut().find(|(existing, _)| *existing == directory) {
            Some((_, entries)) => entries.push((relative, entry)),
            None => groups.push((directory, vec![(relative, entry)])),
        }
    }
    if groups.is_empty() {
        return Err(Error::other("commit has no ChangeLog entries"));
    }

    let mut message = String::new();
    message.push_str(title.trim());
    message.push('\n');
    for paragraph in body_paragraphs {
        message.push('\n');
        for line in wrap_paragraph(paragraph.trim(), WRAP_COLUMNS) {
            message.push_str(&line);
            message.push('\n');
        }
    }

    for (directory, entries) in &groups {
        message.push('\n');
        message.push_str(directory);
        message.push_str("/ChangeLog:\n\n");
        let mut previous_file: Option<&str> = None;
        for (relative, entry) in entries {
            // The checker requires one `* file` entry per file; further
            // changes to the same file continue as `(symbol):` lines.
            let mut text = String::new();
            if previous_file == Some(relative.as_str()) {
                let Some(symbol) = &entry.symbol else {
                    return Err(Error::other(format!(
                        "repeated ChangeLog entry for {relative} needs a symbol"
                    )));
                };
                text.push('(');
                text.push_str(symbol);
                text.push_str("): ");
            } else {
                text.push_str("* ");
                text.push_str(relative);
                match &entry.symbol {
                    Some(symbol) => {
                        text.push_str(" (");
                        text.push_str(symbol);
                        text.push_str("): ");
                    }
                    None => text.push_str(": "),
                }
            }
            text.push_str(entry.what.trim());
            for line in wrap_entry(&text) {
                message.push_str(&line);
                message.push('\n');
            }
            previous_file = Some(relative.as_str());
        }
    }

    for co_author in co_authors {
        message.push('\n');
        message.push_str("Co-Authored-By: ");
        message.push_str(co_author);
        message.push('\n');
    }
    Ok(message)
}

/// Wrap a ChangeLog entry: every line starts with a tab; continuation lines
/// too. Greedy word wrap against WRAP_COLUMNS with tab = 8.
fn wrap_entry(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::from("\t");
    let mut current_width = TAB_WIDTH;
    for word in text.split_whitespace() {
        let needed = if current_width > TAB_WIDTH { word.len() + 1 } else { word.len() };
        if current_width + needed > WRAP_COLUMNS && current_width > TAB_WIDTH {
            lines.push(std::mem::replace(&mut current, String::from("\t")));
            current_width = TAB_WIDTH;
        }
        if current_width > TAB_WIDTH {
            current.push(' ');
            current_width += 1;
        }
        current.push_str(word);
        current_width += word.len();
    }
    if current.len() > 1 {
        lines.push(current);
    }
    lines
}

/// Wrap a body paragraph at the given width, no indent.
fn wrap_paragraph(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if !current.is_empty() && current.len() + 1 + word.len() > width {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Convenience: a "Regenerate." entry for a generated file.
pub fn regenerate_entry(file: impl Into<PathBuf>) -> LogEntry {
    LogEntry { file: file.into(), symbol: None, what: "Regenerate.".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locations() -> ChangeLogLocations {
        let mut directories =
            vec!["gcc".to_string(), "gcc/testsuite".to_string(), "libgcc".to_string()];
        directories.sort_by_key(|directory| std::cmp::Reverse(directory.len()));
        ChangeLogLocations { directories }
    }

    #[test]
    fn location_longest_prefix() {
        let locations = locations();
        assert_eq!(
            locations.location_for("gcc/testsuite/gcc.dg/x.c"),
            Some(("gcc/testsuite", "gcc.dg/x.c"))
        );
        assert_eq!(locations.location_for("gcc/configure.ac"), Some(("gcc", "configure.ac")));
        assert_eq!(locations.location_for("unknown/file.c"), None);
    }

    #[test]
    fn message_layout() {
        let entries = vec![
            LogEntry::new("gcc/configure.ac", None, "Do not clear target_gtfiles."),
            regenerate_entry("gcc/configure"),
        ];
        let message = build_message(
            &locations(),
            "configure: Drop redundant target_gtfiles clearing",
            &["Explanation paragraph.".to_string()],
            &entries,
            &["Example Author <author@example.org>".to_string()],
        )
        .unwrap();
        let expected = "configure: Drop redundant target_gtfiles clearing\n\
                        \n\
                        Explanation paragraph.\n\
                        \n\
                        gcc/ChangeLog:\n\
                        \n\
                        \t* configure.ac: Do not clear target_gtfiles.\n\
                        \t* configure: Regenerate.\n\
                        \n\
                        Co-Authored-By: Example Author <author@example.org>\n";
        assert_eq!(message, expected);
    }

    #[test]
    fn entry_wrapping_stays_within_limit() {
        let long = "This description is quite long and needs to be wrapped over multiple \
                    lines to stay within the eighty column convention that GCC uses.";
        let entries = vec![LogEntry::new("gcc/toplev.cc", Some("toplev::main"), long)];
        let message = build_message(&locations(), "t", &[], &entries, &[]).unwrap();
        for line in message.lines() {
            let width = line.chars().map(|c| if c == '\t' { TAB_WIDTH } else { 1 }).sum::<usize>();
            assert!(width <= WRAP_COLUMNS, "line too wide: {line:?}");
        }
        assert!(message.contains("\t* toplev.cc (toplev::main): This description"));
    }

    #[test]
    fn repeated_file_entries_merge() {
        let entries = vec![
            LogEntry::new("gcc/Makefile.in", Some("OBJS"), "Add target-registry.o."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("CFLAGS-target-registry.o"),
                "New.",
            ),
        ];
        let message = build_message(&locations(), "t", &[], &entries, &[]).unwrap();
        assert!(message.contains("\t* Makefile.in (OBJS): Add target-registry.o.\n"));
        assert!(message.contains("\t(CFLAGS-target-registry.o): New.\n"));
        assert_eq!(message.matches("* Makefile.in").count(), 1);
    }
}
