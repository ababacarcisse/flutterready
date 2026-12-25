//! The package table of the scan report: one row per plugin, one status
//! column per migration and a "Latest" column. It picks words or glyphs from
//! the width; which packages are listed is decided in `render::facts`.

use super::WORDS_MIN_WIDTH;
use crate::model::{Migration, PackageReport, ScanReport, Status};
use crate::render::clean;
use crate::render::facts::{self, all_reports, is_app, plural, ships};
use crate::render::layout::{Item, Out, truncate, width};
use crate::render::style::{BOLD, DIM, MAGENTA, PLAIN, Theme, status_style};
use std::borrow::Cow;
use std::iter;

/// Widest package name and version in the table before they are cut.
const NAME_MAX: usize = 32;
const VERSION_MAX: usize = 16;

/// What the last column of the table says about a newer version.
fn latest_cell(p: &PackageReport, t: Theme, words: bool) -> Option<(String, anstyle::Style)> {
    if p.error.is_some() {
        return Some(("not analysed".into(), MAGENTA));
    }
    let l = p.latest.as_ref()?;
    if l.version == p.version {
        return Some(("up to date".into(), DIM));
    }
    let w = l.worst();
    let tail = if words { w.label() } else { t.glyph(w) };
    let v = clean(&l.version, t.ascii);
    Some((format!("{} {v} {tail}", t.arrow()), status_style(w)))
}

/// Space between status columns: tighter when they hold glyphs only.
fn col_gap(words: bool) -> usize {
    if words { 2 } else { 1 }
}

/// The table, its legend and the count of packages it leaves out.
pub(super) fn table(o: &mut Out, r: &ScanReport, all: bool) {
    let rows: Vec<&PackageReport> = all_reports(r).filter(|p| facts::in_table(p, all)).collect();
    let hidden = r.packages.iter().filter(|p| !facts::in_table(p, all) && p.error.is_none()).count();
    o.section(if all { "Packages" } else { "Plugins with native code" }, None);

    let names: Vec<String> = rows
        .iter()
        .map(|p| {
            let n = clean(&p.name, o.t.ascii);
            if is_app(p) { format!("{n} (app)") } else { n.into_owned() }
        })
        .collect();
    let versions: Vec<Cow<'_, str>> = rows.iter().map(|p| clean(&p.version, o.t.ascii)).collect();
    let mut name_w =
        names.iter().map(|n| width(n)).chain(iter::once(width("Package"))).max().unwrap_or(7).min(NAME_MAX);
    let ver_w =
        versions.iter().map(|v| width(v)).chain(iter::once(width("Version"))).max().unwrap_or(7).min(VERSION_MAX);

    let layout = |words: bool, name_w: usize| {
        let cols: Vec<(&'static str, usize)> = Migration::ALL
            .iter()
            .map(|&m| {
                let h = match (words, m) {
                    (false, Migration::SwiftPm) => "SPM",
                    (false, Migration::UiScene) => "UIS",
                    (false, Migration::MaterialUi) => "MUI",
                    _ => m.short(),
                };
                let cell = if words { o.t.glyph_width() + 1 + "warning".len() } else { o.t.glyph_width() };
                (h, width(h).max(cell))
            })
            .collect();
        let latest: Vec<Option<(String, anstyle::Style)>> = rows.iter().map(|p| latest_cell(p, o.t, words)).collect();
        let latest_w = latest.iter().flatten().map(|(s, _)| width(s)).max().unwrap_or(0);
        let total = 2
            + name_w
            + 2
            + ver_w
            + (2 - col_gap(words))
            + cols.iter().map(|(_, w)| col_gap(words) + w).sum::<usize>()
            + if latest_w > 0 { 2 + latest_w.max(width("Latest")) } else { 0 };
        (cols, latest, latest_w, total)
    };
    let mut words = o.width >= WORDS_MIN_WIDTH;
    let mut lay = layout(words, name_w);
    if words && lay.3 > o.width {
        words = false;
        lay = layout(words, name_w);
    }
    if lay.3 > o.width {
        name_w = name_w.saturating_sub(lay.3 - o.width).max(12);
        lay = layout(words, name_w);
    }
    let (cols, latest, latest_w, _) = lay;

    // Header.
    o.spaces(2);
    o.put(DIM, "Package");
    o.pad_to(2 + name_w + 2, 2);
    o.put(DIM, "Version");
    let gap = col_gap(words);
    let mut x = 2 + name_w + 2 + ver_w + (2 - gap);
    for (h, w) in &cols {
        o.pad_to(x + gap, gap);
        o.put(DIM, h);
        x += gap + w;
    }
    if latest_w > 0 {
        o.pad_to(x + 2, 2);
        o.put(DIM, "Latest");
    }
    o.nl();

    let ell = o.t.ellipsis();
    for (i, p) in rows.iter().enumerate() {
        o.spaces(2);
        let name = truncate(&names[i], name_w, ell);
        if is_app(p) {
            let base = clean(&p.name, o.t.ascii);
            if name.len() > base.len() && name.starts_with(base.as_ref()) {
                o.put(BOLD, &base);
                o.put(DIM, &name[base.len()..]);
            } else {
                o.put(BOLD, &name);
            }
        } else {
            o.put(PLAIN, &name);
        }
        o.pad_to(2 + name_w + 2, 2);
        let v = truncate(&versions[i], ver_w, ell);
        o.put(if ships(p) { PLAIN } else { DIM }, &v);
        let mut x = 2 + name_w + 2 + ver_w + (2 - gap);
        for (m, (_, w)) in Migration::ALL.iter().zip(&cols) {
            o.pad_to(x + gap, gap);
            let s = p.status(*m);
            let g = o.t.glyph(s);
            if words && s != Status::NotApplicable {
                o.put(status_style(s), &format!("{g} {}", s.label()));
            } else {
                o.put(status_style(s), g);
            }
            x += gap + w;
        }
        if let Some((text, style)) = &latest[i] {
            o.pad_to(x + 2, 2);
            o.line_cut(*style, text);
        }
        o.nl();
    }

    // Legend.
    let mut items = Vec::new();
    for s in [Status::Ready, Status::Warning, Status::Blocker, Status::Unknown, Status::NotApplicable] {
        let word = if s == Status::NotApplicable { "not concerned" } else { s.label() };
        items.push(Item::new(format!("{} {word}", o.t.glyph(s)), DIM));
    }
    if !words {
        items.push(Item::new("SPM = Swift Package Manager", DIM));
        items.push(Item::new("MUI = material_ui", DIM));
    }
    o.spaces(2);
    o.flow_gap(&items, 2, 2);
    o.nl();
    if hidden > 0 {
        o.spaces(2);
        let text = format!(
            "{} with nothing native to report {} hidden (--all shows them)",
            plural(hidden, "package", "packages"),
            if hidden == 1 { "is" } else { "are" }
        );
        o.prose(DIM, &text, 2);
        o.nl();
    }
}
