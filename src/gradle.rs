//! Lightweight reading of Gradle build scripts (Groovy and Kotlin DSL).
//!
//! This is not a Gradle parser. It removes comments, keeps string literals,
//! and tracks `{}` blocks so rules can tell whether a statement sits inside an
//! `if`/`else` block or inside a named block such as `android { ... }`.
//! Comment stripping and line mapping are shared with the Swift and
//! Objective-C rules and live in [`crate::source`].

pub use crate::source::{Script, strip_comments};

/// Gradle-specific queries on a [`Script`].
impl Script {
    /// Names of the enclosing blocks at `offset`, outermost first. A block's
    /// name is the text before its `{` since the previous statement boundary,
    /// for example `android`, `if (x)`, `plugins`, `kotlin`.
    pub fn enclosing_blocks(&self, offset: usize) -> Vec<String> {
        let bytes = self.code.as_bytes();
        let mut stack: Vec<String> = Vec::new();
        let mut i = 0;
        let mut in_str: Option<u8> = None;
        while i < offset.min(bytes.len()) {
            let b = bytes[i];
            if let Some(q) = in_str {
                if b == b'\\' {
                    i += 2;
                    continue;
                }
                if b == q {
                    in_str = None;
                }
                i += 1;
                continue;
            }
            match b {
                b'"' | b'\'' => in_str = Some(b),
                b'{' => stack.push(block_header(&self.code[..i])),
                b'}' => {
                    stack.pop();
                }
                _ => {}
            }
            i += 1;
        }
        stack
    }

    /// True if `offset` is inside an `if`/`else`/`when` block, or on a line
    /// guarded by an inline `if (...)`.
    pub fn is_conditional(&self, offset: usize) -> bool {
        if self.enclosing_blocks(offset).iter().any(|h| is_conditional_header(h)) {
            return true;
        }
        let line = self.line_text(offset);
        let before = match line.find(['\'', '"']) {
            Some(i) => &line[..i],
            None => line,
        };
        has_word(before, "if") || has_word(before, "else")
    }

    /// True if `offset` is directly or indirectly inside a block named `name`.
    pub fn is_inside(&self, offset: usize, name: &str) -> bool {
        self.enclosing_blocks(offset).iter().any(|h| last_word(h) == name)
    }

    /// Whether the script declares `name` as a setting: `name 'x'`, `name = "x"`,
    /// `name("x")`. Returns the offset of the first declaration.
    pub fn find_setting(&self, name: &str) -> Option<usize> {
        for off in self.find_all(name) {
            if !is_word_boundary(&self.code, off, name.len()) {
                continue;
            }
            // `hasProperty("namespace")` mentions the name inside a string.
            if off > 0 && matches!(self.code.as_bytes()[off - 1], b'"' | b'\'') {
                continue;
            }
            let rest = self.code[off + name.len()..].trim_start_matches([' ', '\t']);
            if rest.starts_with('=') && !rest.starts_with("==")
                || rest.starts_with('"')
                || rest.starts_with('\'')
                || rest.starts_with('(')
            {
                return Some(off);
            }
        }
        None
    }
}

fn is_conditional_header(h: &str) -> bool {
    let h = h.trim();
    has_word(h, "if") || has_word(h, "else") || has_word(h, "when") || h.contains("?.let")
}

fn last_word(h: &str) -> &str {
    let h = h.trim().trim_end_matches(|c: char| c == ')' || c.is_whitespace());
    // `android` or `project.android` or `android(` -> android
    let h = h.split('(').next().unwrap_or(h).trim();
    h.rsplit(|c: char| c == '.' || c.is_whitespace()).next().unwrap_or(h)
}

fn block_header(before: &str) -> String {
    let start = before.rfind(['{', '}', ';']).map(|i| i + 1).unwrap_or(0);
    let seg = &before[start..];
    // Keep only the last two lines: enough for `if (cond)\n{`.
    let lines: Vec<&str> = seg.lines().filter(|l| !l.trim().is_empty()).collect();
    let n = lines.len();
    lines[n.saturating_sub(2)..].join(" ").trim().to_string()
}

/// True when `s[off..off + len]` is not part of a longer identifier.
pub fn is_word_boundary(s: &str, off: usize, len: usize) -> bool {
    let bytes = s.as_bytes();
    let before_ok = off == 0 || !is_ident(bytes[off - 1]);
    let after_ok = off + len >= bytes.len() || !is_ident(bytes[off + len]);
    before_ok && after_ok
}

fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// True when `word` appears in `s` as a whole identifier.
pub fn has_word(s: &str, word: &str) -> bool {
    s.match_indices(word).any(|(i, _)| is_word_boundary(s, i, word.len()))
}

/// Extracts a version number written after `marker` on the same line,
/// for example `id "com.android.application" version "8.7.0"`.
pub fn version_after(line: &str, marker: &str) -> Option<String> {
    let idx = line.find(marker)?;
    let rest = &line[idx + marker.len()..];
    let vidx = rest.find("version")?;
    let rest = &rest[vidx + "version".len()..];
    let rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '(' || c == '=');
    let q = rest.chars().next()?;
    if q != '"' && q != '\'' {
        return None;
    }
    let rest = &rest[1..];
    let end = rest.find(q)?;
    Some(rest[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_conditional_blocks() {
        let src = r#"
android {
    namespace 'a.b'
}
if (agpMajor < 9) {
    apply plugin: 'kotlin-android'
}
apply plugin: 'kotlin-parcelize'
"#;
        let s = Script::parse(src);
        let k = s.find_all("'kotlin-android'")[0];
        assert!(s.is_conditional(k));
        let p = s.find_all("'kotlin-parcelize'")[0];
        assert!(!s.is_conditional(p));
        let n = s.find_setting("namespace").unwrap();
        assert!(s.is_inside(n, "android"));
        assert_eq!(s.line_of(n), 3);
    }

    #[test]
    fn inline_if_is_conditional() {
        let s = Script::parse("if (!builtIn) apply plugin: 'kotlin-android'\n");
        assert!(s.is_conditional(s.find_all("'kotlin-android'")[0]));
    }

    #[test]
    fn setting_forms() {
        assert!(Script::parse("android {\n namespace = \"a\"\n}").find_setting("namespace").is_some());
        assert!(Script::parse("android { namespace 'a' }").find_setting("namespace").is_some());
        assert!(Script::parse("if (namespace == null) {}").find_setting("namespace").is_none());
        assert!(Script::parse("myNamespace = 'a'").find_setting("namespace").is_none());
    }

    #[test]
    fn version_extraction() {
        assert_eq!(
            version_after(r#"id "com.android.application" version "8.7.0" apply false"#, "com.android.application")
                .as_deref(),
            Some("8.7.0")
        );
        assert_eq!(
            version_after(r#"id("com.android.application") version "9.0.1" apply false"#, "com.android.application")
                .as_deref(),
            Some("9.0.1")
        );
    }
}
