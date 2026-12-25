//! Column arithmetic, wrapping and the output buffer shared by every text view.
//! It knows widths and styles, not what a report means.

use super::clean;
use super::style::Theme;
use anstyle::Style;
use std::borrow::Cow;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Display width of a string in terminal columns.
pub(crate) fn width(s: &str) -> usize {
    UnicodeWidthStr::width(s)
}

/// Cuts `s` to at most `max` columns, ending with `ellipsis` when cut.
pub(crate) fn truncate<'a>(s: &'a str, max: usize, ellipsis: &str) -> Cow<'a, str> {
    if width(s) <= max {
        return Cow::Borrowed(s);
    }
    let room = max.saturating_sub(width(ellipsis));
    let mut used = 0;
    let mut end = 0;
    for (i, c) in s.char_indices() {
        let w = c.width().unwrap_or(0);
        if used + w > room {
            break;
        }
        used += w;
        end = i + c.len_utf8();
    }
    let mut out = String::with_capacity(end + ellipsis.len());
    out.push_str(&s[..end]);
    if max >= width(ellipsis) {
        out.push_str(ellipsis);
    }
    Cow::Owned(out)
}

/// Splits `text` into lines that fit: the first line in `first_max` columns,
/// the others in `rest_max`. Breaks at spaces; a word longer than a line is
/// cut. Returns slices of `text`, without leading or trailing spaces.
pub(crate) fn wrap(text: &str, first_max: usize, rest_max: usize) -> Vec<&str> {
    let mut lines = Vec::new();
    let max_for = |n: usize| if n == 0 { first_max.max(1) } else { rest_max.max(1) };
    // Current line: byte start, byte end, width.
    let mut line: Option<(usize, usize, usize)> = None;
    let mut pos = 0;
    for word in text.split(' ') {
        let start = pos;
        pos += word.len() + 1;
        if word.is_empty() {
            continue;
        }
        let ww = width(word);
        if let Some((s, e, w)) = line {
            // Only spaces lie between `e` and `start`: one column per byte.
            let gap = start - e;
            if w + gap + ww <= max_for(lines.len()) {
                line = Some((s, start + word.len(), w + gap + ww));
                continue;
            }
            lines.push(&text[s..e]);
        }
        if ww <= max_for(lines.len()) {
            line = Some((start, start + word.len(), ww));
            continue;
        }
        // A word wider than the line: cut it at character boundaries.
        let (mut s, mut w) = (start, 0);
        for (j, c) in word.char_indices() {
            let cw = c.width().unwrap_or(0);
            if w + cw > max_for(lines.len()) && w > 0 {
                lines.push(&text[s..start + j]);
                s = start + j;
                w = 0;
            }
            w += cw;
        }
        line = Some((s, start + word.len(), w));
    }
    if let Some((s, e, _)) = line {
        lines.push(&text[s..e]);
    }
    lines
}

/// A piece of text that is never split across lines.
pub(crate) struct Item<'a> {
    pub text: Cow<'a, str>,
    pub style: Style,
}

impl<'a> Item<'a> {
    pub fn new(text: impl Into<Cow<'a, str>>, style: Style) -> Self {
        Item { text: text.into(), style }
    }
}

/// The text being rendered: one buffer, the current column, the width limit.
pub(crate) struct Out {
    pub buf: String,
    pub t: Theme,
    pub width: usize,
    col: usize,
}

impl Out {
    pub fn new(t: Theme, width: usize) -> Self {
        Out { buf: String::with_capacity(8 * 1024), t, width, col: 0 }
    }

    pub fn col(&self) -> usize {
        self.col
    }

    /// Writes text that holds no newline.
    pub fn put(&mut self, style: Style, text: &str) {
        self.t.paint(&mut self.buf, style, text);
        self.col += width(text);
    }

    /// Writes text that came from a package (or anywhere untrusted): control
    /// characters are removed and, with `--ascii`, non-ASCII is replaced.
    pub fn put_clean(&mut self, style: Style, text: &str) {
        let c = clean(text, self.t.ascii);
        self.put(style, &c);
    }

    pub fn spaces(&mut self, n: usize) {
        for _ in 0..n {
            self.buf.push(' ');
        }
        self.col += n;
    }

    /// Moves to column `col`, or writes `min_gap` spaces when already past it.
    pub fn pad_to(&mut self, col: usize, min_gap: usize) {
        let n = if self.col + min_gap > col { min_gap } else { col - self.col };
        self.spaces(n);
    }

    pub fn nl(&mut self) {
        self.buf.push('\n');
        self.col = 0;
    }

    /// A section title, preceded by a blank line unless it opens the output.
    pub fn section(&mut self, title: &str, extra: Option<&str>) {
        if !self.buf.is_empty() {
            self.nl();
        }
        self.spaces(1);
        self.put(super::style::BOLD, title);
        if let Some(e) = extra {
            self.spaces(2);
            let room = self.width.saturating_sub(self.col);
            let e = truncate(e, room, self.t.ellipsis());
            self.put(super::style::DIM, &e);
        }
        self.nl();
    }

    /// Writes prose from the current column, wrapping at `indent`. Text is
    /// cleaned first. Ends without a newline and returns nothing: use `col()`.
    pub fn prose(&mut self, style: Style, text: &str, indent: usize) {
        let text = clean(text, self.t.ascii);
        let first = self.width.saturating_sub(self.col);
        let rest = self.width.saturating_sub(indent);
        for (i, line) in wrap(&text, first, rest).into_iter().enumerate() {
            if i > 0 {
                self.nl();
                self.spaces(indent);
            }
            self.put(style, line);
        }
    }

    /// Writes items separated by one space, moving to a new line at `indent`
    /// when the next item does not fit.
    pub fn flow(&mut self, items: &[Item<'_>], indent: usize) {
        self.flow_gap(items, indent, 1);
    }

    /// Like `flow`, with `gap` spaces between items.
    pub fn flow_gap(&mut self, items: &[Item<'_>], indent: usize, gap: usize) {
        let mut first_on_line = true;
        for it in items {
            let w = width(&it.text);
            let mut gap = if first_on_line { 0 } else { gap };
            if gap > 0 && self.col + gap + w > self.width {
                self.nl();
                self.spaces(indent);
                gap = 0;
            }
            self.spaces(gap);
            if self.col + w > self.width {
                // Wider than a whole line: wrap it like prose.
                self.prose(it.style, &it.text, indent);
            } else {
                self.put(it.style, &it.text);
            }
            first_on_line = false;
        }
    }

    /// Writes one line cut to the width (for evidence and other single lines).
    pub fn line_cut(&mut self, style: Style, text: &str) {
        let text = clean(text, self.t.ascii);
        let room = self.width.saturating_sub(self.col);
        let cut = truncate(&text, room, self.t.ellipsis());
        self.put(style, &cut);
    }

    pub fn finish(self) -> String {
        self.buf
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_respects_widths() {
        let t = "one two three four five six seven";
        assert_eq!(wrap(t, 9, 9), vec!["one two", "three", "four five", "six seven"]);
        assert_eq!(wrap(t, 3, 20), vec!["one", "two three four five", "six seven"]);
        assert_eq!(wrap("abcdefghij", 4, 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrap("  a   b  ", 10, 10), vec!["a   b"]);
        assert!(wrap("", 10, 10).is_empty());
    }

    #[test]
    fn wrap_counts_wide_characters() {
        for line in wrap("日本語 日本語 日本語", 8, 8) {
            assert!(width(line) <= 8, "{line}");
        }
    }

    #[test]
    fn truncate_by_columns() {
        assert_eq!(truncate("abcdef", 4, "…"), "abc…");
        assert_eq!(truncate("abc", 4, "…"), "abc");
        assert_eq!(truncate("日本語", 5, "..."), "日...");
    }
}
