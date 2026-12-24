//! Terminal text views: the scan report, the plan, one package (`ready check`)
//! and a build verification. All of them share the same layout helpers.

use super::facts::{self, all_reports, fixed_by_upgrade, is_app, label, newer, plural, ships};
use super::layout::{Item, Out, truncate, width};
use super::style::{BOLD, CYAN, DIM, GREEN, MAGENTA, PLAIN, RED, Theme, YELLOW, status_style};
use super::{TextOptions, clean};
use crate::model::{
    Finding, Migration, PackageReport, PackageUpgrade, PlanStep, ScanReport, SourceKind, Status, StepKind,
};
use crate::verify::VerifyResult;
use std::borrow::Cow;
use std::iter;

/// Evidence lines per finding, by default and with `--verbose`.
const EVIDENCE_SHORT: usize = 2;
const EVIDENCE_CHECK: usize = 3;
const EVIDENCE_VERBOSE: usize = 10;
/// Widest package name and version in the table before they are cut.
const NAME_MAX: usize = 32;
const VERSION_MAX: usize = 16;
/// Below this width the table shows glyphs only.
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

// ---------------------------------------------------------------- scan report

/// Renders a scan report for the terminal.
pub fn render_text(r: &ScanReport, opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    header(&mut o, &r.tool_version, &r.rules_version);
    project(&mut o, r);
    summary(&mut o, r);
    table(&mut o, r, opts.all);
    blockers(&mut o, r);
    warnings(&mut o, r);
    material(&mut o, r);
    problems(&mut o, all_reports(r));
    if opts.verbose {
        all_findings(&mut o, all_reports(r));
    }
    if !r.plan.is_empty() {
        let n = plural(r.plan.len(), "step", "steps");
        o.section("Plan", Some(&n));
        plan_steps(&mut o, &r.plan);
    }
    notes(&mut o, &r.notes);
    o.finish()
}

fn project(o: &mut Out, r: &ScanReport) {
    let pi = &r.project;
    o.nl();
    o.spaces(1);
    o.put_clean(BOLD, &pi.name);
    if !r.app.version.is_empty() {
        o.spaces(1);
        o.put_clean(PLAIN, &r.app.version);
    }
    o.nl();
    if !pi.path.is_empty() {
        o.spaces(1);
        o.prose(DIM, &pi.path, 1);
        o.nl();
    }
    let facts = facts::project_facts(pi);
    if facts.is_empty() {
        return;
    }
    let mut items = Vec::with_capacity(facts.len() * 2);
    for f in facts {
        let f = clean(&f, o.t.ascii).into_owned();
        push_sep(&mut items, o.t, Item::new(f, PLAIN));
    }
    o.spaces(1);
    o.flow(&items, 1);
    o.nl();
}

fn summary(o: &mut Out, r: &ScanReport) {
    o.section("Summary", None);
    for m in Migration::ALL {
        let line = facts::summary_line(r, m);
        let g = o.t.glyph(line.status);
        let text_col = summary_row_start(o, g, status_style(line.status), label(m));
        let mut items = Vec::with_capacity(line.parts.len() * 2);
        for (text, s) in &line.parts {
            let style =
                if *s == Status::NotApplicable && line.status > Status::Ready { PLAIN } else { status_style(*s) };
            push_sep(&mut items, o.t, Item::new(clean(text, o.t.ascii), style));
        }
        o.flow(&items, text_col);
        o.nl();
    }
    if let Some(step) = r.plan.first() {
        o.spaces(2);
        o.put(CYAN, o.t.arrow());
        o.pad_to(2 + o.t.glyph_width() + 2, 1);
        o.put(BOLD, "Next step: ");
        let hang = o.col();
        o.prose(PLAIN, &step.title, hang);
        o.nl();
    }
}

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

fn table(o: &mut Out, r: &ScanReport, all: bool) {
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

fn blockers(o: &mut Out, r: &ScanReport) {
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

fn warnings(o: &mut Out, r: &ScanReport) {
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

fn material(o: &mut Out, r: &ScanReport) {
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

fn problems<'a>(o: &mut Out, reports: impl Iterator<Item = &'a PackageReport>) {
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
fn all_findings<'a>(o: &mut Out, reports: impl Iterator<Item = &'a PackageReport>) {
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

fn notes(o: &mut Out, notes: &[String]) {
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

// ---------------------------------------------------------------- plan

fn step_tag(s: &PlanStep) -> &'static str {
    match (s.kind, s.migration) {
        (StepKind::Flutter, _) => "Flutter",
        (StepKind::Upgrade, _) => "Packages",
        (_, Some(m)) => m.short(),
        (_, None) => "Flutter",
    }
}

fn digits(n: usize) -> usize {
    n.checked_ilog10().map_or(1, |d| d as usize + 1)
}

fn plan_steps(o: &mut Out, steps: &[PlanStep]) {
    let num_w = steps.iter().map(|s| digits(s.order)).max().unwrap_or(1);
    let tag_w = steps.iter().map(|s| width(step_tag(s)) + 2).max().unwrap_or(0);
    // Wide: tags in their own column. Narrow: the tag starts the title and
    // the rest of the step hangs under the number, to keep room for text.
    let compact = o.width < WORDS_MIN_WIDTH;
    let text_col = 2 + num_w + 2 + if compact { 0 } else { tag_w + 2 };
    for s in steps {
        let n = s.order.to_string();
        o.spaces(2 + num_w - n.len());
        o.put(BOLD, &n);
        o.spaces(2);
        o.put(if s.blocking { PLAIN } else { DIM }, &format!("[{}]", step_tag(s)));
        if compact {
            o.spaces(1);
        } else {
            o.pad_to(text_col, 2);
        }
        let hang = text_col;
        o.prose(BOLD, &s.title, hang);
        o.nl();
        if !s.upgrades.is_empty() {
            for c in &s.commands {
                o.spaces(hang);
                o.put(DIM, "$ ");
                o.put_clean(CYAN, c);
                o.nl();
            }
            upgrade_rows(o, &s.upgrades, hang);
            detail(o, &s.detail, hang);
            continue;
        }
        if !s.packages.is_empty() {
            o.spaces(hang);
            let n = s.packages.len();
            let items: Vec<Item<'_>> = s
                .packages
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut p = clean(p, o.t.ascii).into_owned();
                    if i + 1 < n {
                        p.push(',');
                    }
                    Item::new(p, YELLOW)
                })
                .collect();
            o.flow(&items, hang);
            o.nl();
        }
        for c in &s.commands {
            o.spaces(hang);
            o.put(DIM, "$ ");
            // Commands are never wrapped or cut, so they can be copied whole.
            o.put_clean(CYAN, c);
            o.nl();
        }
        detail(o, &s.detail, hang);
    }
}

/// One line per package of an upgrade step: name, versions, what it fixes,
/// and the direct dependency a transitive package comes through.
fn upgrade_rows(o: &mut Out, ups: &[PackageUpgrade], hang: usize) {
    let arrow = o.t.arrow();
    let names: Vec<String> = ups.iter().map(|u| clean(&u.package, o.t.ascii).into_owned()).collect();
    let vers: Vec<String> =
        ups.iter().map(|u| format!("{} {arrow} {}", clean(&u.from, o.t.ascii), clean(&u.to, o.t.ascii))).collect();
    let name_w = names.iter().map(|n| width(n)).max().unwrap_or(0);
    let ver_w = vers.iter().map(|v| width(v)).max().unwrap_or(0);
    let detail_col = hang + name_w + 2 + ver_w + 2;
    // Wide: one aligned row per package. Narrow: name and versions on one
    // line, what the upgrade fixes on the next.
    let wide = detail_col + 28 <= o.width;
    let sep = o.t.sep().trim();
    let ell = o.t.ellipsis();
    for ((u, name), ver) in ups.iter().zip(&names).zip(&vers) {
        o.spaces(hang);
        if wide {
            o.put(YELLOW, name);
            o.pad_to(hang + name_w + 2, 2);
            o.put(PLAIN, ver);
            o.pad_to(detail_col, 2);
        } else {
            let room = o.width.saturating_sub(hang + 2 + width(ver)).max(8);
            o.put(YELLOW, &truncate(name, room, ell));
            o.spaces(2);
            o.put(PLAIN, ver);
            o.nl();
            o.spaces(hang + 2);
        }
        let col = o.col();
        let fixes: Vec<&str> = u.fixes.iter().map(|m| m.short()).collect();
        let mut pieces = vec![(format!("fixes {}", fixes.join(", ")), GREEN)];
        if !u.still_open.is_empty() {
            let open: Vec<&str> = u.still_open.iter().map(|m| m.short()).collect();
            pieces.push((format!("{} still open", open.join(", ")), YELLOW));
        }
        if !u.via.is_empty() {
            pieces.push((format!("via {}", u.via.join(", ")), DIM));
        }
        // A piece that does not fit goes on the next line, under the first,
        // without a leading separator.
        for (i, (text, style)) in pieces.iter().enumerate() {
            if i > 0 {
                if o.col() + width(sep) + 2 + width(text) <= o.width {
                    o.spaces(1);
                    o.put(DIM, sep);
                    o.spaces(1);
                } else {
                    o.nl();
                    o.spaces(col);
                }
            }
            o.prose(*style, text, col);
        }
        o.nl();
    }
}

/// Renders the migration plan alone (`ready plan`).
pub fn render_plan(plan: &[PlanStep], opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    let n = plural(plan.len(), "step", "steps");
    o.section("Plan", Some(&n));
    if plan.is_empty() {
        o.spaces(2);
        o.put(GREEN, "Nothing to do: no migration step found.");
        o.nl();
    } else {
        plan_steps(&mut o, plan);
    }
    o.finish()
}

// ---------------------------------------------------------------- ready check

/// Renders the analysis of one package (`ready check`).
pub fn render_package(p: &PackageReport, opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    header(&mut o, crate::TOOL_VERSION, crate::RULES_VERSION);
    o.nl();
    o.spaces(1);
    package_name(&mut o, p);
    o.nl();
    o.spaces(1);
    if p.native_platforms.is_empty() {
        o.put(DIM, "Pure Dart: no native code");
    } else {
        let platforms = p.native_platforms.join(", ");
        o.prose(DIM, &format!("Native code: {platforms}"), 1);
    }
    o.nl();

    o.section("Summary", None);
    for m in Migration::ALL {
        let s = p.status(m);
        let g = o.t.glyph(s);
        summary_row_start(&mut o, g, status_style(s), label(m));
        let word = if s == Status::NotApplicable { "not concerned" } else { s.label() };
        o.put(status_style(s), word);
        if fixed_by_upgrade(p, m) {
            let v = newer(p).map(|l| clean(&l.version, o.t.ascii).into_owned()).unwrap_or_default();
            let sep = o.t.sep();
            o.line_cut(GREEN, &format!("{sep}{} {v} fixes it", o.t.arrow()));
        }
        o.nl();
    }

    if !p.findings.is_empty() {
        o.section("Findings", None);
        let mut sorted: Vec<&Finding> = p.findings.iter().collect();
        sorted.sort_by_key(|f| std::cmp::Reverse(f.status));
        let max = if opts.verbose { EVIDENCE_VERBOSE } else { EVIDENCE_CHECK };
        for f in &sorted {
            finding_line(&mut o, f, 2);
            if f.status > Status::Ready || opts.verbose {
                let indent = 2 + o.t.glyph_width() + 1;
                detail(&mut o, &f.detail, indent);
                evidence(&mut o, f, indent, max);
            }
        }
        if let Some(f) = sorted.first().filter(|f| f.status >= Status::Warning) {
            o.nl();
            explain_tip(&mut o, &f.rule);
        }
    }
    problems(&mut o, iter::once(p));
    o.finish()
}

// ---------------------------------------------------------------- verify-build

/// Renders a `ready verify-build` result: the build tail dimmed, then a verdict.
pub fn render_verify(r: &VerifyResult, opts: &TextOptions) -> String {
    let mut o = out_for(opts);
    for l in &r.tail {
        let l = clean(l, o.t.ascii);
        o.put(DIM, l.trim_end());
        o.nl();
    }
    if !r.tail.is_empty() {
        o.nl();
    }
    let (status, verdict) = if r.success {
        (Status::Ready, "BUILD OK")
    } else if r.timed_out {
        (Status::Warning, "TIMED OUT")
    } else {
        (Status::Blocker, "BUILD FAILED")
    };
    let style = status_style(status).bold();
    o.spaces(1);
    o.put(style, &format!("{} {verdict}", o.t.glyph(status)));
    o.spaces(2);
    o.put_clean(CYAN, &r.command);
    let sep = o.t.sep();
    let mut tail = format!("{sep}{} s", r.duration_secs);
    if let (false, Some(code)) = (r.success, r.exit_code) {
        tail.push_str(&format!("{sep}exit code {code}"));
    }
    o.line_cut(DIM, &tail);
    o.nl();

    if !r.diagnoses.is_empty() {
        o.section("Matched rules", None);
        for d in &r.diagnoses {
            o.spaces(2);
            o.put(RED, o.t.glyph(Status::Blocker));
            o.spaces(1);
            o.put_clean(BOLD, &d.rule);
            o.spaces(2);
            o.line_cut(DIM, d.line.trim());
            o.nl();
            o.spaces(4);
            o.put(DIM, "$ ");
            o.put_clean(CYAN, &format!("ready explain {}", d.rule));
            o.nl();
        }
    } else if !r.success {
        o.spaces(1);
        o.prose(DIM, "No known error matched: read the end of the log above.", 1);
        o.nl();
    }
    o.finish()
}
