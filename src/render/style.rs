//! Glyphs, colors and their ASCII fallbacks. Only bold, dim and the basic
//! ANSI colors are used, so every terminal shows them; no output is written here.
//!
//! Colors never carry meaning alone: every status keeps a glyph and, where
//! there is room, a word.

use crate::model::Status;
use anstyle::{AnsiColor, Style};
use std::fmt::Write;

pub(crate) const PLAIN: Style = Style::new();
pub(crate) const BOLD: Style = Style::new().bold();
pub(crate) const DIM: Style = Style::new().dimmed();
pub(crate) const RED: Style = AnsiColor::Red.on_default();
pub(crate) const YELLOW: Style = AnsiColor::Yellow.on_default();
pub(crate) const GREEN: Style = AnsiColor::Green.on_default();
pub(crate) const MAGENTA: Style = AnsiColor::Magenta.on_default();
pub(crate) const CYAN: Style = AnsiColor::Cyan.on_default();

/// The color of a status. `not_applicable` is dimmed.
pub(crate) fn status_style(s: Status) -> Style {
    match s {
        Status::NotApplicable => DIM,
        Status::Ready => GREEN,
        Status::Unknown => MAGENTA,
        Status::Warning => YELLOW,
        Status::Blocker => RED,
    }
}

/// How to draw: with or without color, Unicode or plain ASCII.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Theme {
    pub color: bool,
    pub ascii: bool,
}

impl Theme {
    pub fn glyph(self, s: Status) -> &'static str {
        match (s, self.ascii) {
            (Status::NotApplicable, false) => "·",
            (Status::Ready, false) => "●",
            (Status::Unknown, false) => "?",
            (Status::Warning, false) => "▲",
            (Status::Blocker, false) => "✖",
            (Status::NotApplicable, true) => "-",
            (Status::Ready, true) => "[OK]",
            (Status::Unknown, true) => "[?]",
            (Status::Warning, true) => "[!!]",
            (Status::Blocker, true) => "[XX]",
        }
    }

    /// Widest glyph, for column alignment.
    pub fn glyph_width(self) -> usize {
        if self.ascii { 4 } else { 1 }
    }

    pub fn arrow(self) -> &'static str {
        if self.ascii { "->" } else { "→" }
    }

    /// Separator between items on one line.
    pub fn sep(self) -> &'static str {
        if self.ascii { " | " } else { " · " }
    }

    /// Bullet for notes.
    pub fn bullet(self) -> &'static str {
        if self.ascii { "-" } else { "·" }
    }

    pub fn ellipsis(self) -> &'static str {
        if self.ascii { "..." } else { "…" }
    }

    /// Appends `text` to `out` in `style` (plain when color is off).
    pub fn paint(self, out: &mut String, style: Style, text: &str) {
        if self.color && !style.is_plain() && !text.is_empty() {
            let _ = write!(out, "{}{}{}", style.render(), text, style.render_reset());
        } else {
            out.push_str(text);
        }
    }
}

/// ASCII stand-in for a non-ASCII character, used with `--ascii`.
pub(crate) fn ascii_fold(c: char, out: &mut String) {
    match c {
        '…' => out.push_str("..."),
        '→' | '⟶' => out.push_str("->"),
        '←' => out.push_str("<-"),
        '·' | '•' | '–' | '—' | '−' => out.push('-'),
        '‘' | '’' | '′' => out.push('\''),
        '“' | '”' | '″' => out.push('"'),
        '×' => out.push('x'),
        '\u{a0}' | '\u{2002}'..='\u{200a}' => out.push(' '),
        _ => out.push('?'),
    }
}
