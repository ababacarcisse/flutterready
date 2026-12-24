//! GitHub Markdown report.

use super::facts::{all_reports, in_table};
use super::sanitize;
use crate::model::{Migration, ScanReport, Status};
use std::fmt::Write;

fn md_escape(s: &str) -> String {
    sanitize(s).replace('|', "\\|").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn markdown(r: &ScanReport) -> String {
    let mut o = String::new();
    let _ = writeln!(o, "## FlutterReady report for `{}`\n", md_escape(&r.project.name));
    let _ = write!(o, "| Package | Version |");
    for m in Migration::ALL {
        let _ = write!(o, " {} |", m.short());
    }
    let _ = writeln!(o);
    let _ = writeln!(o, "|---|---|{}", "---|".repeat(Migration::ALL.len()));
    for p in all_reports(r).filter(|p| in_table(p, false)) {
        let _ = write!(o, "| {} | {} |", md_escape(&p.name), md_escape(&p.version));
        for m in Migration::ALL {
            let e = match p.status(m) {
                Status::NotApplicable => "",
                Status::Ready => "✅",
                Status::Unknown => "❔",
                Status::Warning => "⚠️",
                Status::Blocker => "❌",
            };
            let _ = write!(o, " {e} |");
        }
        let _ = writeln!(o);
    }
    let findings: Vec<_> = all_reports(r)
        .flat_map(|p| p.findings.iter().filter(|f| f.status >= Status::Warning).map(move |f| (p, f)))
        .collect();
    if !findings.is_empty() {
        let _ = writeln!(o, "\n### Findings\n");
        for (p, f) in findings {
            let _ = writeln!(o, "- **{}** `{}` {}: {}", md_escape(&p.name), f.rule, f.status, md_escape(&f.title));
        }
    }
    if !r.plan.is_empty() {
        let _ = writeln!(o, "\n### Plan\n");
        for s in &r.plan {
            let tag = s.migration.map_or("Flutter", |m| m.short());
            let _ = writeln!(o, "{}. **[{}]** {}", s.order, tag, md_escape(&s.title));
            if !s.packages.is_empty() {
                let _ = writeln!(o, "   - Packages: {}", md_escape(&s.packages.join(", ")));
            }
            for cmd in &s.commands {
                let _ = writeln!(o, "   - `{}`", cmd);
            }
            if !s.detail.is_empty() {
                let _ = writeln!(o, "   - {}", md_escape(&s.detail));
            }
        }
    }
    for n in &r.notes {
        let _ = writeln!(o, "\n> {}", md_escape(n));
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_markdown() {
        assert_eq!(md_escape("a|<b>"), "a\\|&lt;b&gt;");
    }
}
