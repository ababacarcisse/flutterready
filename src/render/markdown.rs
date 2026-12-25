//! GitHub Markdown report, for pull request comments and CI job summaries.
//! Same sections as the terminal view; every package-provided string is
//! escaped so it cannot add links, HTML or table cells.

use super::facts::{self, all_reports, fixed_by_upgrade, is_app, label, newer, ships};
use super::sanitize;
use crate::model::{Finding, Migration, PackageReport, ScanReport, SourceKind, Status, StepKind};
use std::fmt::Write;

const EVIDENCE_PER_FINDING: usize = 2;

fn emoji(s: Status) -> &'static str {
    match s {
        Status::NotApplicable => "·",
        Status::Ready => "✅",
        Status::Unknown => "❔",
        Status::Warning => "⚠️",
        Status::Blocker => "❌",
    }
}

/// Escapes text for Markdown prose and table cells: no newline, no HTML, no
/// link or emphasis syntax, no cell separator.
pub(super) fn md_escape(s: &str) -> String {
    let s = sanitize(s);
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\n' => out.push(' '),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '|' | '\\' | '`' | '*' | '[' | ']' | '~' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// Text in a code span. Backticks would end the span, so they are replaced.
fn md_code(s: &str) -> String {
    let s = sanitize(s).replace(['\n', '\r'], " ").replace('`', "'");
    format!("`{s}`")
}

fn package_label(p: &PackageReport) -> String {
    let mut s = format!("**{}** {}", md_escape(&p.name), md_escape(&p.version));
    match p.source {
        SourceKind::Git => s.push_str(" (git)"),
        SourceKind::Path => s.push_str(" (path)"),
        _ => {}
    }
    if !ships(p) {
        s.push_str(" (dev only)");
    }
    s
}

fn finding_item(o: &mut String, f: &Finding, indent: &str) {
    let _ = write!(o, "{indent}- {} {} {}", emoji(f.status), md_code(&f.rule), md_escape(&f.title));
    let locs: Vec<String> = f
        .evidence
        .iter()
        .take(EVIDENCE_PER_FINDING)
        .map(|e| match e.line {
            Some(l) => md_code(&format!("{}:{l}", e.file)),
            None => md_code(&e.file),
        })
        .collect();
    if !locs.is_empty() {
        let _ = write!(o, " ({})", locs.join(", "));
    }
    let _ = writeln!(o);
}

/// Renders a scan report as GitHub Markdown.
pub fn markdown(r: &ScanReport) -> String {
    let mut o = String::with_capacity(8 * 1024);
    let _ = writeln!(o, "## FlutterReady report for {}\n", md_code(&r.project.name));
    let mut facts_line =
        vec![format!("FlutterReady {} · rules {}", md_escape(&r.tool_version), md_escape(&r.rules_version))];
    facts_line.extend(facts::project_facts(&r.project).iter().map(|f| md_escape(f)));
    let _ = writeln!(o, "{}\n", facts_line.join(" · "));

    // Summary.
    let _ = writeln!(o, "### Summary\n");
    let _ = writeln!(o, "| | Migration | Status |");
    let _ = writeln!(o, "|:-:|---|---|");
    for m in Migration::ALL {
        let line = facts::summary_line(r, m);
        let parts: Vec<String> = line.parts.iter().map(|(t, _)| md_escape(t)).collect();
        let _ = writeln!(o, "| {} | {} | {} |", emoji(line.status), label(m), parts.join(" · "));
    }
    if let Some(step) = r.plan.first() {
        let _ = writeln!(o, "\n**Next step:** {}", md_escape(&step.title));
    }

    // Table.
    let rows: Vec<&PackageReport> = all_reports(r).filter(|p| facts::in_table(p, false)).collect();
    let _ = writeln!(o, "\n### Plugins with native code\n");
    let _ = write!(o, "| Package | Version |");
    for m in Migration::ALL {
        let _ = write!(o, " {} |", m.short());
    }
    let _ = writeln!(o, " Latest |");
    let _ = writeln!(o, "|---|---|{}---|", ":-:|".repeat(Migration::ALL.len()));
    for p in &rows {
        let name = if is_app(p) { format!("{} (app)", md_escape(&p.name)) } else { md_escape(&p.name) };
        let _ = write!(o, "| {name} | {} |", md_escape(&p.version));
        for m in Migration::ALL {
            let s = p.status(m);
            let _ = write!(o, " {} |", if s == Status::NotApplicable { "" } else { emoji(s) });
        }
        let latest = match &p.latest {
            Some(l) if l.version == p.version => "up to date".to_string(),
            Some(l) => format!("→ {} {}", md_escape(&l.version), emoji(l.worst())),
            None => String::new(),
        };
        let _ = writeln!(o, " {latest} |");
    }
    let hidden = r.packages.iter().filter(|p| !facts::in_table(p, false) && p.error.is_none()).count();
    if hidden > 0 {
        let _ = writeln!(
            o,
            "\n{} with nothing native to report {} not listed.",
            if hidden == 1 { "1 package".to_string() } else { format!("{hidden} packages") },
            if hidden == 1 { "is" } else { "are" }
        );
    }

    // Blockers.
    let blocked = facts::blocked(r);
    if !blocked.is_empty() {
        let _ = writeln!(o, "\n### Blockers\n");
        for p in blocked {
            let _ = write!(o, "- {}", package_label(p));
            if let Some((hint, _)) = facts::upgrade_hint(p, false) {
                let _ = write!(o, " {}", md_escape(&hint));
            }
            let _ = writeln!(o);
            for f in p.findings.iter().filter(|f| f.status == Status::Blocker) {
                finding_item(&mut o, f, "  ");
            }
        }
    }

    // Warnings.
    let rows = facts::warning_rows(r);
    if !rows.is_empty() {
        let _ = writeln!(o, "\n### Warnings\n");
        for (p, f, title) in rows {
            let _ = write!(
                o,
                "- {} {} · {} · {} {}",
                emoji(f.status),
                package_label(p),
                f.migration.short(),
                md_code(&f.rule),
                md_escape(&title)
            );
            if fixed_by_upgrade(p, f.migration)
                && let Some(l) = newer(p)
            {
                let _ = write!(o, " → {} fixes it", md_escape(&l.version));
            }
            let _ = writeln!(o);
        }
    }

    // material_ui.
    if let Some(m) = facts::material(r) {
        let since = facts::MATERIAL_SINCE;
        let extra = if m.breaks { since.to_string() } else { format!("{since}, still builds") };
        let _ = writeln!(o, "\n### material_ui ({extra})\n");
        if !m.app.is_empty() {
            let _ = writeln!(o, "- Your app: {}", md_escape(&m.app));
        }
        if !m.upgrade.is_empty() {
            let list: Vec<String> =
                m.upgrade.iter().map(|(p, l)| format!("{} → {}", md_escape(&p.name), md_escape(&l.version))).collect();
            let _ = writeln!(o, "- Upgrade: {}", list.join(", "));
        }
        for (what, group) in [("Waiting for a fix", &m.waiting), ("Not checked (`--online`)", &m.unchecked)] {
            if !group.is_empty() {
                let list: Vec<String> = group.iter().map(|p| md_escape(&p.name)).collect();
                let _ = writeln!(o, "- {what}: {}", list.join(", "));
            }
        }
    }

    // Problems.
    let problems: Vec<&PackageReport> = all_reports(r).filter(|p| p.error.is_some()).collect();
    if !problems.is_empty() {
        let _ = writeln!(o, "\n### Problems\n");
        for p in problems {
            let _ = writeln!(o, "- ❔ {}: {}", package_label(p), md_escape(p.error.as_deref().unwrap_or_default()));
        }
    }

    // Plan.
    if !r.plan.is_empty() {
        let _ = writeln!(o, "\n### Plan\n");
        for s in &r.plan {
            let tag = match (s.kind, s.migration) {
                (StepKind::Flutter, _) => "Flutter",
                (StepKind::Upgrade, _) => "Packages",
                (_, Some(m)) => m.short(),
                (_, None) => "Flutter",
            };
            let _ = writeln!(o, "{}. **[{}]** {}", s.order, tag, md_escape(&s.title));
            if !s.packages.is_empty() && s.upgrades.is_empty() {
                let list: Vec<String> = s.packages.iter().map(|p| md_escape(p)).collect();
                let _ = writeln!(o, "    - Packages: {}", list.join(", "));
            }
            for cmd in &s.commands {
                let _ = writeln!(o, "    - {}", md_code(cmd));
            }
            for u in &s.upgrades {
                let fixes: Vec<&str> = u.fixes.iter().map(|m| m.short()).collect();
                let _ = write!(
                    o,
                    "    - {} {} → {}: fixes {}",
                    md_code(&u.package),
                    md_escape(&u.from),
                    md_escape(&u.to),
                    fixes.join(", ")
                );
                if !u.still_open.is_empty() {
                    let open: Vec<&str> = u.still_open.iter().map(|m| m.short()).collect();
                    let _ = write!(o, " ({} still open)", open.join(", "));
                }
                if !u.via.is_empty() {
                    let via: Vec<String> = u.via.iter().map(|v| md_escape(v)).collect();
                    let _ = write!(o, " · via {}", via.join(", "));
                }
                let _ = writeln!(o);
            }
            if !s.detail.is_empty() {
                let _ = writeln!(o, "    - {}", md_escape(&s.detail));
            }
        }
    }
    if !r.notes.is_empty() {
        let _ = writeln!(o);
        for n in &r.notes {
            let _ = writeln!(o, "> {}\n>", md_escape(n));
        }
        // Drop the last continuation marker.
        if o.ends_with(">\n") {
            o.truncate(o.len() - 2);
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markdown() {
        assert_eq!(md_escape("a|<b>"), "a\\|&lt;b&gt;");
        assert_eq!(md_escape("[x](http://e)\n*y*"), "\\[x\\](http://e) \\*y\\*");
        assert_eq!(md_escape("camera_legacy"), "camera_legacy");
        assert_eq!(md_code("a`b\x1b"), "`a'b `");
    }
}
