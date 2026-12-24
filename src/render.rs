//! Output: terminal text, Markdown and JSON.

use crate::model::{Migration, PackageReport, ScanReport, Status};
use std::fmt::Write;

#[derive(Debug, Clone, Copy)]
pub struct TextStyle {
    pub color: bool,
    pub all: bool,
    pub verbose: bool,
}

fn glyph(s: Status) -> &'static str {
    match s {
        Status::NotApplicable => "·",
        Status::Ready => "●",
        Status::Unknown => "?",
        Status::Warning => "▲",
        Status::Blocker => "✖",
    }
}

fn paint(s: Status, text: &str, color: bool) -> String {
    if !color {
        return text.to_string();
    }
    let code = match s {
        Status::NotApplicable => "2",
        Status::Ready => "32",
        Status::Unknown => "35",
        Status::Warning => "33",
        Status::Blocker => "31",
    };
    format!("\x1b[{code}m{text}\x1b[0m")
}

fn bold(text: &str, color: bool) -> String {
    if color { format!("\x1b[1m{text}\x1b[0m") } else { text.to_string() }
}

/// Removes control characters from text that came from package files, so a
/// hostile package cannot inject terminal escape sequences.
pub fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_control() && c != '\n' { ' ' } else { c }).collect()
}

fn shown(p: &PackageReport, all: bool) -> bool {
    all || !p.native_platforms.is_empty() || p.worst() >= Status::Unknown || p.error.is_some()
}

pub fn text(r: &ScanReport, st: TextStyle) -> String {
    let c = st.color;
    let mut o = String::new();
    let _ = writeln!(o, "{} {} · rules {}", bold("FlutterReady", c), r.tool_version, r.rules_version);
    let pi = &r.project;
    let _ = writeln!(o, "Project: {} ({})", bold(&sanitize(&pi.name), c), sanitize(&pi.path));
    let mut facts = Vec::new();
    if let Some(v) = &pi.flutter_constraint {
        facts.push(format!("Flutter {v}"));
    }
    if let Some(v) = &pi.agp_version {
        facts.push(format!("AGP {v}"));
    }
    if let Some(v) = &pi.gradle_version {
        facts.push(format!("Gradle {v}"));
    }
    if let Some(v) = pi.builtin_kotlin {
        facts.push(format!("builtInKotlin={v}"));
    }
    if let Some(v) = &pi.ios_deployment_target {
        facts.push(format!("iOS {v}"));
    }
    if let Some(v) = pi.swift_pm_integrated {
        facts.push(format!("SwiftPM in Xcode project: {}", if v { "yes" } else { "no" }));
    }
    if !facts.is_empty() {
        let _ = writeln!(o, "  {}", facts.join(" · "));
    }
    let _ = writeln!(o);

    let rows: Vec<&PackageReport> =
        std::iter::once(&r.app).chain(r.packages.iter().filter(|p| shown(p, st.all))).collect();
    let name_w = rows.iter().map(|p| p.name.chars().count()).max().unwrap_or(10).clamp(16, 40) + 2;
    let _ = write!(o, "{:<name_w$}{:<14}", "Package", "Version");
    for m in Migration::ALL {
        let _ = write!(o, "{:<13}", m.short());
    }
    let _ = writeln!(o);
    for p in &rows {
        let label =
            if p.source == crate::model::SourceKind::App { format!("{} (app)", p.name) } else { p.name.clone() };
        let mut label = sanitize(&label);
        crate::model::truncate_chars(&mut label, name_w - 2);
        let version = if p.error.is_some() { format!("{} !", p.version) } else { p.version.clone() };
        let _ = write!(o, "{:<name_w$}{:<14}", label, sanitize(&version));
        for m in Migration::ALL {
            let s = p.status(m);
            let cell =
                format!("{:<13}", format!("{} {}", glyph(s), if s == Status::NotApplicable { "" } else { s.label() }));
            let _ = write!(o, "{}", paint(s, &cell, c));
        }
        let _ = writeln!(o);
    }
    let hidden = r.packages.iter().filter(|p| !shown(p, st.all)).count();
    let _ = writeln!(o, "Legend: ● ready  ▲ warning  ✖ blocker  ? unknown  · not concerned");
    if hidden > 0 {
        let _ = writeln!(o, "{hidden} pure Dart package(s) with nothing to report are hidden (--all shows them).");
    }

    let detailed: Vec<&PackageReport> = std::iter::once(&r.app)
        .chain(r.packages.iter())
        .filter(|p| p.error.is_some() || p.findings.iter().any(|f| st.verbose || f.status >= Status::Unknown))
        .collect();
    if !detailed.is_empty() {
        let _ = writeln!(o, "\n{}", bold("Details", c));
    }
    for p in detailed {
        let _ = writeln!(o, "  {} {}", bold(&sanitize(&p.name), c), sanitize(&p.version));
        if let Some(e) = &p.error {
            let _ = writeln!(o, "    {} {}", paint(Status::Unknown, "!", c), sanitize(e));
        }
        for f in p.findings.iter().filter(|f| st.verbose || f.status >= Status::Unknown) {
            let _ = writeln!(o, "    {} {}  {}", paint(f.status, glyph(f.status), c), f.rule, sanitize(&f.title));
            for e in f.evidence.iter().take(if st.verbose { 10 } else { 3 }) {
                let loc = match e.line {
                    Some(l) => format!("{}:{l}", e.file),
                    None => e.file.clone(),
                };
                match &e.snippet {
                    Some(s) => {
                        let _ = writeln!(o, "        {}  {}", sanitize(&loc), sanitize(s));
                    }
                    None => {
                        let _ = writeln!(o, "        {}", sanitize(&loc));
                    }
                }
            }
        }
        if let Some(l) = &p.latest {
            let worst = l.summary.values().copied().max().unwrap_or(Status::NotApplicable);
            let verdict = if l.version == p.version {
                "this is the latest version".to_string()
            } else {
                format!("latest {} is {}", l.version, worst.label())
            };
            let _ = writeln!(o, "    → {}", sanitize(&verdict));
        }
    }

    if !r.plan.is_empty() {
        let _ = writeln!(o, "\n{}", bold("Plan", c));
        for s in &r.plan {
            let tag = format!("[{}]", s.migration.map_or("Flutter", |m| m.short()));
            let _ = writeln!(o, "  {:>2}. {} {}", s.order, tag, s.title);
            if !s.packages.is_empty() {
                let _ = writeln!(o, "      {}", s.packages.join(", "));
            }
            for cmd in &s.commands {
                let _ = writeln!(o, "      $ {cmd}");
            }
            if !s.detail.is_empty() {
                let _ = writeln!(o, "      {}", sanitize(&s.detail));
            }
        }
    }
    if !r.notes.is_empty() {
        let _ = writeln!(o);
        for n in &r.notes {
            let _ = writeln!(o, "Note: {n}");
        }
    }
    o
}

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
    for p in std::iter::once(&r.app).chain(r.packages.iter().filter(|p| shown(p, false))) {
        let _ = write!(o, "| {} | {} |", md_escape(&p.name), md_escape(&p.version));
        for m in Migration::ALL {
            let s = p.status(m);
            let e = match s {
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
    let blockers: Vec<_> = std::iter::once(&r.app)
        .chain(r.packages.iter())
        .flat_map(|p| p.findings.iter().filter(|f| f.status >= Status::Warning).map(move |f| (p, f)))
        .collect();
    if !blockers.is_empty() {
        let _ = writeln!(o, "\n### Findings\n");
        for (p, f) in blockers {
            let _ = writeln!(o, "- **{}** `{}` {}: {}", md_escape(&p.name), f.rule, f.status, md_escape(&f.title));
        }
    }
    if !r.plan.is_empty() {
        let _ = writeln!(o, "\n### Plan\n");
        for s in &r.plan {
            let _ = writeln!(
                o,
                "{}. **[{}]** {}",
                s.order,
                s.migration.map_or("Flutter", |m| m.short()),
                md_escape(&s.title)
            );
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
    fn strips_escape_sequences() {
        assert_eq!(sanitize("a\x1b[31mb\x07"), "a [31mb ");
        assert_eq!(md_escape("a|<b>"), "a\\|&lt;b&gt;");
    }
}
