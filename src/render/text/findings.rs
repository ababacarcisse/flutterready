//! The detail sections of the scan report: blockers with their evidence,
//! warnings and unknowns, the material_ui section, packages that could not be
//! analysed, every finding with `--verbose`, and the closing notes.

use super::{EVIDENCE_SHORT, EVIDENCE_VERBOSE, detail, evidence, explain_tip, finding_line, package_name, push_sep};
use crate::model::{PackageReport, ScanReport, Status};
use crate::render::clean;
use crate::render::facts::{self, fixed_by_upgrade, newer};
use crate::render::layout::{Item, Out, truncate, width};
use crate::render::style::{DIM, GREEN, MAGENTA, PLAIN, YELLOW, status_style};

/// Packages with a blocker, each blocker with its evidence, then a tip.
pub(super) fn blockers(o: &mut Out, r: &ScanReport) {
    let blocked = facts::blocked(r);
    if blocked.is_empty() {
        return;
    }
    o.section("Blockers", None);
    let mut first_rule: Option<&str> = None;
    for p in blocked {
        o.spaces(2);
        package_name(o, p);
        if let Some((hint, tone)) = facts::upgrade_hint(p, o.t.ascii) {
            let style = status_style(tone);
            if o.col() + 2 + width(&hint) <= o.width {
                o.spaces(2);
                o.put(style, &hint);
            } else {
                o.nl();
                o.spaces(4);
                o.prose(style, &hint, 4);
            }
        }
        o.nl();
        for f in p.findings.iter().filter(|f| f.status == Status::Blocker) {
            first_rule.get_or_insert(&f.rule);
            finding_line(o, f, 4);
            evidence(o, f, 4 + o.t.glyph_width() + 1, EVIDENCE_SHORT);
        }
    }
    if let Some(rule) = first_rule {
        explain_tip(o, rule);
    }
}

/// One aligned line per warning or unknown finding.
pub(super) fn warnings(o: &mut Out, r: &ScanReport) {
    let rows = facts::warning_rows(r);
    if rows.is_empty() {
        return;
    }
    let any_unknown = rows.iter().any(|(_, f, _)| f.status == Status::Unknown);
    o.section(if any_unknown { "Warnings and unknowns" } else { "Warnings" }, None);
    let leads: Vec<String> = rows
        .iter()
        .map(|(p, _, _)| {
            let mut s = clean(&p.name, o.t.ascii).into_owned();
            if !p.version.is_empty() {
                s.push(' ');
                s.push_str(&clean(&p.version, o.t.ascii));
            }
            s
        })
        .collect();
    let gw = o.t.glyph_width();
    let lead_w = leads.iter().map(|l| width(l)).max().unwrap_or(0).min(o.width / 3);
    let tag_w = rows.iter().map(|(_, f, _)| width(f.migration.short())).max().unwrap_or(0);
    let lead_col = 2 + gw + 1;
    let tag_col = lead_col + lead_w + 2;
    let title_col = tag_col + tag_w + 2;
    let hang = if title_col <= o.width * 3 / 5 { title_col } else { lead_col + 2 };
    let ell = o.t.ellipsis();
    for ((p, f, title), lead) in rows.iter().zip(&leads) {
        o.spaces(2);
        o.put(status_style(f.status), o.t.glyph(f.status));
        o.pad_to(lead_col, 1);
        o.put(PLAIN, &truncate(lead, lead_w, ell));
        o.pad_to(tag_col, 2);
        o.put(DIM, f.migration.short());
        o.pad_to(title_col, 2);
        o.prose(PLAIN, title, hang);
        if fixed_by_upgrade(p, f.migration) {
            let v = newer(p).map(|l| clean(&l.version, o.t.ascii).into_owned()).unwrap_or_default();
            let hint = format!("{} {v} fixes it", o.t.arrow());
            if o.col() + 2 + width(&hint) <= o.width {
                o.spaces(2);
            } else {
                o.nl();
                o.spaces(hang);
            }
            o.line_cut(GREEN, &hint);
        }
        o.nl();
    }
}

/// What the app and its packages need for material_ui / cupertino_ui.
pub(super) fn material(o: &mut Out, r: &ScanReport) {
    let Some(m) = facts::material(r) else { return };
    let since = facts::MATERIAL_SINCE;
    let extra = if m.breaks { format!("({since})") } else { format!("({since}, still builds)") };
    o.section("material_ui", Some(&extra));
    let label_col = 2 + 11;
    if !m.app.is_empty() {
        o.spaces(2);
        o.put(PLAIN, "Your app");
        o.pad_to(label_col, 2);
        o.prose(YELLOW, &m.app, label_col);
        o.nl();
    }
    if m.upgrade.is_empty() && m.waiting.is_empty() && m.unchecked.is_empty() {
        return;
    }
    let a = o.t.arrow();
    let mut items: Vec<Item<'_>> = Vec::new();
    let n = m.upgrade.len();
    for (i, (p, l)) in m.upgrade.iter().enumerate() {
        let mut s = format!("{} {a} {}", clean(&p.name, o.t.ascii), clean(&l.version, o.t.ascii));
        if i + 1 < n {
            s.push(',');
        }
        items.push(Item::new(s, GREEN));
    }
    for (label, group) in [("waiting:", &m.waiting), ("not checked:", &m.unchecked)] {
        if group.is_empty() {
            continue;
        }
        push_sep(&mut items, o.t, Item::new(label, DIM));
        for (i, p) in group.iter().enumerate() {
            let mut s = clean(&p.name, o.t.ascii).into_owned();
            if i + 1 < group.len() {
                s.push(',');
            }
            items.push(Item::new(s, PLAIN));
        }
    }
    if !m.unchecked.is_empty() {
        items.push(Item::new("(--online checks them)", DIM));
    }
    o.spaces(2);
    o.put(PLAIN, "Packages");
    o.pad_to(label_col, 2);
    o.flow(&items, label_col);
    o.nl();
}

/// Packages that could not be analysed, with the reason.
pub(super) fn problems<'a>(o: &mut Out, reports: impl Iterator<Item = &'a PackageReport>) {
    let mut first = true;
    for p in reports {
        let Some(e) = &p.error else { continue };
        if first {
            o.section("Problems", None);
            first = false;
        }
        o.spaces(2);
        o.put(MAGENTA, o.t.glyph(Status::Unknown));
        o.spaces(1);
        package_name(o, p);
        o.spaces(2);
        let hang = if o.col() <= o.width / 2 { o.col() } else { 4 };
        o.prose(PLAIN, e, hang);
        o.nl();
    }
}

/// `--verbose`: every finding of every package, ready ones included.
pub(super) fn all_findings<'a>(o: &mut Out, reports: impl Iterator<Item = &'a PackageReport>) {
    let mut first = true;
    for p in reports.filter(|p| !p.findings.is_empty()) {
        if first {
            o.section("All findings", None);
            first = false;
        }
        o.spaces(2);
        package_name(o, p);
        o.nl();
        for f in &p.findings {
            finding_line(o, f, 4);
            let indent = 4 + o.t.glyph_width() + 1;
            detail(o, &f.detail, indent);
            evidence(o, f, indent, EVIDENCE_VERBOSE);
        }
    }
}

/// The notes of the report, one bullet each.
pub(super) fn notes(o: &mut Out, notes: &[String]) {
    if notes.is_empty() {
        return;
    }
    o.section("Notes", None);
    for n in notes {
        o.spaces(2);
        o.put(DIM, o.t.bullet());
        o.spaces(1);
        o.prose(PLAIN, n, 4);
        o.nl();
    }
}
