//! Terminal text views: the scan report, the plan, one package (`ready check`)
//! and a build verification.
//!
//! This file holds the entry points and the small parts every view shares
//! (header, package name, finding lines, evidence). Each section of the scan
//! report lives in its own file; nothing here decides what a report says (see
//! `render::facts`) or how columns are measured (see `render::layout`).

mod check;
mod findings;
mod plan;
mod summary;
mod table;
mod verify;

pub use check::render_package;
pub use plan::render_plan;
pub use verify::render_verify;

use super::facts::{all_reports, plural, ships};
use super::layout::{Item, Out};
use super::style::{BOLD, CYAN, DIM, PLAIN, Theme, status_style};
use super::{TextOptions, clean};
use crate::model::{Finding, PackageReport, ScanReport, SourceKind};
use std::borrow::Cow;

/// Evidence lines per finding, by default and with `--verbose`.
const EVIDENCE_SHORT: usize = 2;
const EVIDENCE_CHECK: usize = 3;
const EVIDENCE_VERBOSE: usize = 10;
/// Below this width the table shows glyphs only and plan tags start the title.
const WORDS_MIN_WIDTH: usize = 90;
/// Width of the migration label column in summaries.
const LABEL_W: usize = 23;

fn out_for(opts: &TextOptions) -> Out {
    Out::new(Theme { color: opts.color, ascii: opts.ascii }, opts.clamped_width())
}

// ---------------------------------------------------------------- shared parts

fn header(o: &mut Out, tool_version: &str, rules_version: &str) {
    o.spaces(1);
    o.put(BOLD, "FlutterReady");
    o.spaces(1);
    let sep = o.t.sep();
    o.put_clean(DIM, &format!("{tool_version}{sep}rules {rules_version}"));
    o.nl();
}

/// Writes `name version` and the source / dev tags of a package.
fn package_name(o: &mut Out, p: &PackageReport) {
    o.put_clean(BOLD, &p.name);
    if !p.version.is_empty() {
        o.spaces(1);
        o.put_clean(PLAIN, &p.version);
    }
    let tag = match p.source {
        SourceKind::Git => Some("git"),
        SourceKind::Path => Some("path"),
        _ => None,
    };
    if let Some(t) = tag {
        o.spaces(1);
        o.put(DIM, t);
    }
    if !ships(p) {
        o.spaces(1);
        o.put(DIM, "dev only");
    }
}

/// One finding: glyph, rule id and title, wrapped under the title.
fn finding_line(o: &mut Out, f: &Finding, indent: usize) {
    o.spaces(indent);
    let g = o.t.glyph(f.status);
    o.put(status_style(f.status), g);
    o.spaces(1);
    o.put_clean(BOLD, &f.rule);
    o.spaces(2);
    let hang = if o.col() <= o.width / 2 { o.col() } else { indent + 2 };
    o.prose(PLAIN, &f.title, hang);
    o.nl();
}

/// Evidence lines under a finding, cut to the width, with a count of the rest.
fn evidence(o: &mut Out, f: &Finding, indent: usize, max: usize) {
    for e in f.evidence.iter().take(max) {
        o.spaces(indent);
        let loc: Cow<'_, str> = match e.line {
            Some(l) => Cow::Owned(format!("{}:{l}", e.file)),
            None => Cow::Borrowed(&e.file),
        };
        match e.snippet.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => {
                o.line_cut(DIM, &loc);
                if o.col() + 2 < o.width {
                    o.spaces(2);
                    o.line_cut(PLAIN, s);
                }
            }
            None => o.line_cut(DIM, &loc),
        }
        o.nl();
    }
    let rest = f.evidence.len().saturating_sub(max);
    if rest > 0 {
        o.spaces(indent);
        let more = format!("{} {} more (--verbose shows up to {EVIDENCE_VERBOSE})", o.t.ellipsis(), rest);
        o.line_cut(DIM, &more);
        o.nl();
    }
}

/// The detail of a finding, dimmed and wrapped.
fn detail(o: &mut Out, text: &str, indent: usize) {
    if text.is_empty() {
        return;
    }
    o.spaces(indent);
    o.prose(DIM, text, indent);
    o.nl();
}

/// Glyph and label columns of a summary row; returns the text column.
fn summary_row_start(o: &mut Out, glyph: &str, glyph_style: anstyle::Style, label: &str) -> usize {
    let gw = o.t.glyph_width();
    o.spaces(2);
    o.put(glyph_style, glyph);
    o.pad_to(2 + gw + 2, 1);
    o.put(PLAIN, label);
    let text_col = 2 + gw + 2 + LABEL_W + 2;
    o.pad_to(text_col, 2);
    text_col
}

fn sep_item<'a>(t: Theme) -> Item<'a> {
    Item::new(t.sep().trim(), DIM)
}

/// Appends `item` to `items`, after a separator when it is not the first.
fn push_sep<'a>(items: &mut Vec<Item<'a>>, t: Theme, item: Item<'a>) {
    if !items.is_empty() {
        items.push(sep_item(t));
    }
    items.push(item);
}

/// The tip that points to `ready explain`.
fn explain_tip(o: &mut Out, rule: &str) {
    let cmd = format!("ready explain {}", clean(rule, o.t.ascii));
    let mut items = vec![Item::new("Run", DIM), Item::new(cmd, CYAN)];
    items.extend("to see what a rule means and how to fix it.".split(' ').map(|w| Item::new(w, DIM)));
    o.spaces(2);
    o.flow(&items, 2);
    o.nl();
}

/// Renders a scan report for the terminal.
pub fn render_text(r: &ScanReport, opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    header(&mut o, &r.tool_version, &r.rules_version);
    summary::project(&mut o, r);
    summary::summary(&mut o, r);
    table::table(&mut o, r, opts.all);
    findings::blockers(&mut o, r);
    findings::warnings(&mut o, r);
    findings::material(&mut o, r);
    findings::problems(&mut o, all_reports(r));
    if opts.verbose {
        findings::all_findings(&mut o, all_reports(r));
    }
    if !r.plan.is_empty() {
        let n = plural(r.plan.len(), "step", "steps");
        o.section("Plan", Some(&n));
        plan::plan_steps(&mut o, &r.plan);
    }
    findings::notes(&mut o, &r.notes);
    o.finish()
}
