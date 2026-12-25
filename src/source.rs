//! Language-neutral reading of C-like source text: Gradle scripts (Groovy,
//! Kotlin DSL), Swift and Objective-C.
//!
//! Nothing here parses a language. Comments are blanked out (same length,
//! same lines) so byte offsets found in the code map back to the original
//! file, and lines are indexed so an offset can be shown as `file:line`.
//! All slicing is char-boundary safe: the text comes from downloaded
//! packages and may hold any UTF-8.

use std::ops::Range;

/// A source file with comments blanked out (same length, same lines).
pub struct Script {
    pub code: String,
    line_starts: Vec<usize>,
}

impl Script {
    /// Strips comments and indexes the lines of a source file.
    pub fn parse(src: &str) -> Script {
        let code = strip_comments(src);
        let mut line_starts = vec![0];
        for (i, b) in code.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i + 1);
            }
        }
        Script { code, line_starts }
    }

    /// 1-based line number of a byte offset.
    pub fn line_of(&self, offset: usize) -> u32 {
        (self.line_starts.partition_point(|&s| s <= offset)) as u32
    }

    /// Byte range of the line containing `offset`, without its `\n`.
    pub fn line_range(&self, offset: usize) -> Range<usize> {
        let line = self.line_of(offset) as usize;
        let start = self.line_starts[line - 1];
        let end = self.line_starts.get(line).map_or(self.code.len(), |&next| next - 1);
        start..end
    }

    /// The text of the line containing `offset`, trimmed.
    pub fn line_text(&self, offset: usize) -> &str {
        self.code[self.line_range(offset)].trim()
    }

    /// Byte offsets of every occurrence of `needle` in code (not in comments).
    pub fn find_all(&self, needle: &str) -> Vec<usize> {
        self.code.match_indices(needle).map(|(i, _)| i).collect()
    }
}

/// At most `max_len` bytes of `s` from `start`, cut back to a char boundary.
/// Empty when `start` is past the end or inside a character.
pub fn window(s: &str, start: usize, max_len: usize) -> &str {
    let Some(rest) = s.get(start..) else { return "" };
    let mut end = max_len.min(rest.len());
    while !rest.is_char_boundary(end) {
        end -= 1;
    }
    &rest[..end]
}

/// Replaces `//` and `/* */` comments with spaces (newlines kept), leaving
/// string literals intact.
pub fn strip_comments(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    let mut in_str: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_str {
            out.push(b);
            if b == b'\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1]);
                i += 2;
                continue;
            }
            if b == q || b == b'\n' {
                in_str = None;
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                out.push(b' ');
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            out.extend_from_slice(b"  ");
            i += 2;
            while i < bytes.len() && !(bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/') {
                out.push(if bytes[i] == b'\n' { b'\n' } else { b' ' });
                i += 1;
            }
            if i < bytes.len() {
                out.extend_from_slice(b"  ");
                i += 2;
            }
            continue;
        }
        if b == b'"' || b == b'\'' {
            in_str = Some(b);
        }
        out.push(b);
        i += 1;
    }
    // Comment bytes became spaces, so a multi-byte character inside a comment
    // is blanked byte by byte and the rest stays valid UTF-8; lossy is a guard.
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_comments_but_not_strings() {
        let s = "a // apply plugin: 'kotlin-android'\nb '//not a comment' /* x\ny */ c";
        let out = strip_comments(s);
        assert!(!out.contains("kotlin-android"));
        assert!(out.contains("'//not a comment'"));
        assert_eq!(out.lines().count(), s.lines().count());
        assert!(out.contains(" c"));
        // Non-ASCII in comments and code keeps offsets and stays valid.
        let s = "let é = 1 // café\n/* ü */ x";
        let out = strip_comments(s);
        assert_eq!(out.len(), s.len());
        assert!(out.contains("let é = 1") && !out.contains("café") && !out.contains('ü'));
    }

    #[test]
    fn lines_and_window() {
        let s = Script::parse("ab\ncdé\n\nx");
        assert_eq!(s.line_of(0), 1);
        assert_eq!(s.line_of(3), 2);
        assert_eq!(s.line_range(4), 3..7);
        assert_eq!(s.line_text(4), "cdé");
        assert_eq!(s.line_range(8), 8..8);
        assert_eq!(s.line_text(9), "x");
        let t = "aé";
        assert_eq!(window(t, 0, 2), "a");
        assert_eq!(window(t, 0, 3), "aé");
        assert_eq!(window(t, 2, 5), "");
        assert_eq!(window(t, 9, 5), "");
    }
}
