//! Output: terminal text, Markdown and JSON.
//!
//! Every renderer is a pure function from a report to a `String`, so it is
//! fast (one buffer) and testable. The caller decides the options (width,
//! color, ASCII) and writes the result through `anstream`, which strips or
//! translates styles for pipes, files, `NO_COLOR` and old Windows consoles.

mod facts;
mod layout;
mod markdown;
#[cfg(test)]
mod render_tests;
mod style;
mod text;

pub use markdown::markdown;
pub use text::{render_package, render_plan, render_text, render_verify};

use std::borrow::Cow;

/// Narrowest and widest layouts.
pub const MIN_WIDTH: usize = 60;
pub const MAX_WIDTH: usize = 140;
/// Width used when nothing says how wide the output is.
pub const DEFAULT_WIDTH: usize = 100;

/// How to render text output.
#[derive(Debug, Clone, Copy)]
pub struct TextOptions {
    /// Terminal width in columns; clamped to `MIN_WIDTH..=MAX_WIDTH`.
    pub width: usize,
    /// Emit ANSI styles.
    pub color: bool,
    /// Pure ASCII output: no Unicode glyphs, arrows or box characters.
    pub ascii: bool,
    /// Show every package in the table, including pure Dart ones.
    pub all: bool,
    /// Show every finding with up to ten evidence lines, ready ones included.
    pub verbose: bool,
}

impl Default for TextOptions {
    fn default() -> Self {
        TextOptions { width: DEFAULT_WIDTH, color: false, ascii: false, all: false, verbose: false }
    }
}

impl TextOptions {
    /// The width, clamped to `MIN_WIDTH..=MAX_WIDTH`.
    pub(crate) fn clamped_width(&self) -> usize {
        self.width.clamp(MIN_WIDTH, MAX_WIDTH)
    }
}

/// Unicode characters that reorder text on screen (bidirectional controls).
/// They are invisible and can make a line read differently from what it is.
fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Removes control characters from text that came from package files, so a
/// hostile package cannot inject terminal escape sequences. Newlines are kept;
/// bidirectional controls are dropped.
pub fn sanitize(s: &str) -> String {
    s.chars().filter(|c| !is_bidi_control(*c)).map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect()
}

/// Text ready for one line of terminal output: every control character
/// (newlines included) becomes a space, bidirectional controls are dropped,
/// and with `ascii` every non-ASCII character is replaced.
pub(crate) fn clean(s: &str, ascii: bool) -> Cow<'_, str> {
    let ok = |c: char| !c.is_control() && !is_bidi_control(c) && (!ascii || c.is_ascii());
    if s.chars().all(ok) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if is_bidi_control(c) {
            continue;
        }
        if c.is_control() {
            out.push(' ');
        } else if ascii && !c.is_ascii() {
            style::ascii_fold(c, &mut out);
        } else {
            out.push(c);
        }
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_escape_sequences() {
        assert_eq!(sanitize("a\x1b[31mb\x07"), "a [31mb ");
        assert_eq!(sanitize("a\u{202e}b\nc"), "ab\nc");
    }

    #[test]
    fn clean_is_single_line_and_ascii_on_request() {
        assert_eq!(clean("a\nb\tc", false), "a b c");
        assert!(matches!(clean("plain", true), Cow::Borrowed(_)));
        assert_eq!(clean("x → y…", true), "x -> y...");
        assert_eq!(clean("日本", true), "??");
    }
}
