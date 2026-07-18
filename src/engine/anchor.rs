//! Anchored text edits: byte-exact matching or loud failure.
//!
//! An anchor either binds exactly as declared (occurrence count matches) or
//! the edit fails with an `AnchorDrift` error carrying a nearest-fuzzy-match
//! *diagnostic*. We never apply an edit at a fuzzy location: on a moving GCC
//! trunk, silent misapplication is the corruption mode this tool must exclude.

use std::path::Path;

use crate::error::{Error, NearestMatch, Result};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Occurrence {
    /// The needle must occur exactly once; the edit applies there.
    ExactlyOne,
    /// The needle must occur exactly `total` times; the edit applies to the
    /// 0-based `index`-th occurrence.
    Nth { index: usize, total: usize },
    /// The needle must occur exactly `count` times; the edit applies to all.
    All { count: usize },
}

#[derive(Clone, Debug)]
pub struct Anchor {
    /// Stable ID naming this anchor in error messages (points at the phase
    /// source that declares it).
    pub id: &'static str,
    /// Byte-exact needle, possibly multi-line.
    pub needle: String,
    pub occurrence: Occurrence,
}

#[derive(Clone, Debug)]
pub enum Operation {
    InsertBefore(String),
    InsertAfter(String),
    Replace(String),
    Delete,
}

impl Anchor {
    pub fn once(id: &'static str, needle: impl Into<String>) -> Self {
        Anchor { id, needle: needle.into(), occurrence: Occurrence::ExactlyOne }
    }

    pub fn nth(id: &'static str, needle: impl Into<String>, index: usize, total: usize) -> Self {
        Anchor { id, needle: needle.into(), occurrence: Occurrence::Nth { index, total } }
    }

    pub fn all(id: &'static str, needle: impl Into<String>, count: usize) -> Self {
        Anchor { id, needle: needle.into(), occurrence: Occurrence::All { count } }
    }
}

/// Apply `operation` at `anchor` within `content`. `file` and `phase` are used only
/// for error reporting.
pub fn apply(content: &str, anchor: &Anchor, operation: &Operation, file: &Path, phase: &str) -> Result<String> {
    let hits: Vec<usize> = content.match_indices(&anchor.needle).map(|(offset, _)| offset).collect();
    let expected = match anchor.occurrence {
        Occurrence::ExactlyOne => 1,
        Occurrence::Nth { total, .. } => total,
        Occurrence::All { count } => count,
    };
    if hits.len() != expected {
        return Err(Error::AnchorDrift {
            phase: phase.to_string(),
            anchor_id: anchor.id.to_string(),
            file: file.to_path_buf(),
            expected,
            found: hits.len(),
            needle: anchor.needle.clone(),
            nearest: if hits.is_empty() { nearest_match(content, &anchor.needle) } else { None },
        });
    }

    let targets: Vec<usize> = match anchor.occurrence {
        Occurrence::ExactlyOne => vec![hits[0]],
        Occurrence::Nth { index, .. } => {
            let Some(&at) = hits.get(index) else {
                return Err(Error::other(format!(
                    "anchor {}: Nth index {index} out of range ({} hits)",
                    anchor.id,
                    hits.len()
                )));
            };
            vec![at]
        }
        Occurrence::All { .. } => hits,
    };

    // Apply back to front so earlier offsets stay valid.
    let mut output = content.to_string();
    for &at in targets.iter().rev() {
        let end = at + anchor.needle.len();
        match operation {
            Operation::InsertBefore(text) => output.insert_str(at, text),
            Operation::InsertAfter(text) => output.insert_str(end, text),
            Operation::Replace(text) => output.replace_range(at..end, text),
            Operation::Delete => output.replace_range(at..end, ""),
        }
    }
    Ok(output)
}

/// Count occurrences without editing (used by `plan --check-anchors`).
pub fn count(content: &str, needle: &str) -> usize {
    content.match_indices(needle).count()
}

/// Diagnostic-only fuzzy search: slide a window of the needle's line count
/// over the file, scoring trimmed-line token overlap. Returns the best-scoring
/// window if it clears a floor.
pub fn nearest_match(content: &str, needle: &str) -> Option<NearestMatch> {
    let needle_lines: Vec<&str> =
        needle.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    if needle_lines.is_empty() {
        return None;
    }
    let file_lines: Vec<&str> = content.lines().collect();
    if file_lines.len() < needle_lines.len() {
        return None;
    }

    let needle_tokens: Vec<Vec<&str>> = needle_lines.iter().map(|line| tokens(line)).collect();
    let mut best: Option<(usize, f64)> = None;

    for start in 0..=(file_lines.len() - needle_lines.len()) {
        let mut sum = 0.0;
        for (line_index, needle_line_tokens) in needle_tokens.iter().enumerate() {
            sum += jaccard(needle_line_tokens, &tokens(file_lines[start + line_index].trim()));
        }
        let score = sum / needle_tokens.len() as f64;
        if best.map_or(true, |(_, best_score)| score > best_score) {
            best = Some((start, score));
        }
    }

    let (start, score) = best?;
    if score < 0.5 {
        return None;
    }
    let snippet = file_lines[start..start + needle_lines.len().min(6)].join("\n");
    Some(NearestMatch { line: start as u32 + 1, similarity: score, snippet })
}

/// Split a line into identifier/number-ish tokens (non-alphanumeric = separator).
fn tokens(line: &str) -> Vec<&str> {
    line.split(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .filter(|token_text| !token_text.is_empty())
        .collect()
}

fn jaccard(first: &[&str], second: &[&str]) -> f64 {
    if first.is_empty() && second.is_empty() {
        return 1.0;
    }
    if first.is_empty() || second.is_empty() {
        return 0.0;
    }
    let set_a: std::collections::HashSet<&str> = first.iter().copied().collect();
    let set_b: std::collections::HashSet<&str> = second.iter().copied().collect();
    let intersection_size = set_a.intersection(&set_b).count() as f64;
    let union_size = set_a.union(&set_b).count() as f64;
    intersection_size / union_size
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn file() -> PathBuf {
        PathBuf::from("test.cc")
    }

    #[test]
    fn exact_replace() {
        let content = "aaa\nNEEDLE\nbbb\n";
        let anchor = Anchor::once("t1", "NEEDLE");
        let output = apply(content, &anchor, &Operation::Replace("X".into()), &file(), "p").unwrap();
        assert_eq!(output, "aaa\nX\nbbb\n");
    }

    #[test]
    fn insert_before_and_after() {
        let content = "one two three";
        let anchor = Anchor::once("t2", "two");
        let output = apply(content, &anchor, &Operation::InsertBefore("pre-".into()), &file(), "p").unwrap();
        assert_eq!(output, "one pre-two three");
        let output = apply(content, &anchor, &Operation::InsertAfter("-post".into()), &file(), "p").unwrap();
        assert_eq!(output, "one two-post three");
    }

    #[test]
    fn zero_hits_is_drift_with_nearest() {
        let content = "static void\nwrite_header (FILE *outf, const char *incl)\n{\n}\n";
        let anchor = Anchor::once("t3", "static void\nwrite_header (FILE *outf)");
        let error = apply(content, &anchor, &Operation::Delete, &file(), "p05").unwrap_err();
        match error {
            Error::AnchorDrift { found, expected, nearest, .. } => {
                assert_eq!((expected, found), (1, 0));
                let nearest_match = nearest.expect("nearest match expected");
                assert_eq!(nearest_match.line, 1);
                assert!(nearest_match.similarity > 0.5, "similarity {}", nearest_match.similarity);
            }
            other => panic!("wrong error: {other}"),
        }
    }

    #[test]
    fn two_hits_when_one_expected_is_drift() {
        let content = "X\nX\n";
        let anchor = Anchor::once("t4", "X");
        let error = apply(content, &anchor, &Operation::Delete, &file(), "p").unwrap_err();
        match error {
            Error::AnchorDrift { found, .. } => assert_eq!(found, 2),
            other => panic!("wrong error: {other}"),
        }
    }

    #[test]
    fn nth_and_all() {
        let content = "A B A B A";
        let anchor = Anchor::nth("t5", "A", 1, 3);
        let output = apply(content, &anchor, &Operation::Replace("Z".into()), &file(), "p").unwrap();
        assert_eq!(output, "A B Z B A");
        let anchor = Anchor::all("t6", "B", 2);
        let output = apply(content, &anchor, &Operation::Replace("Y".into()), &file(), "p").unwrap();
        assert_eq!(output, "A Y A Y A");
    }
}
