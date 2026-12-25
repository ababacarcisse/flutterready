//! What the views say about a report, independent of how it is drawn. Text
//! and Markdown share these so they never disagree. Nothing here writes output.

use super::clean;
use crate::model::{
    DependencyKind, Finding, Latest, Migration, PackageReport, ProjectInfo, ScanReport, SourceKind, Status,
};
use std::iter;

pub(super) const MATERIAL_SINCE: &str = "deprecated since Flutter 3.50";

/// The migration name as summaries show it.
pub(super) fn label(m: Migration) -> &'static str {
    match m {
        Migration::PageSize16k => "16 KB pages",
        Migration::Agp9 => "AGP 9 / built-in Kotlin",
        Migration::SwiftPm => "Swift Package Manager",
        Migration::UiScene => "UIScene lifecycle",
        Migration::MaterialUi => "material_ui",
    }
}

/// `n` and the singular or plural word: "1 step", "3 steps".
pub(super) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// True for the report of the app itself.
pub(super) fn is_app(p: &PackageReport) -> bool {
    p.source == SourceKind::App
}

/// False for packages reachable only through dev_dependencies.
pub(super) fn ships(p: &PackageReport) -> bool {
    p.dependency != DependencyKind::DevOnly
}

/// A newer version than the one in use, when one was analysed.
pub(super) fn newer(p: &PackageReport) -> Option<&Latest> {
    p.latest.as_ref().filter(|l| l.version != p.version)
}

/// True when upgrading makes `p` ready for `m`.
pub(super) fn fixed_by_upgrade(p: &PackageReport, m: Migration) -> bool {
    p.status(m) > Status::Ready && newer(p).is_some_and(|l| l.status(m) <= Status::Ready)
}

/// The app report, then every package report.
pub(super) fn all_reports(r: &ScanReport) -> impl Iterator<Item = &PackageReport> {
    iter::once(&r.app).chain(r.packages.iter())
}

/// Facts about the project for the header line.
pub(super) fn project_facts(pi: &ProjectInfo) -> Vec<String> {
    let mut facts = Vec::new();
    match (&pi.flutter_version, &pi.flutter_constraint) {
        (Some(v), _) => facts.push(format!("Flutter {v}")),
        (None, Some(c)) => facts.push(format!("Flutter {c} (pubspec)")),
        (None, None) => {}
    }
    if let Some(v) = &pi.agp_version {
        facts.push(format!("AGP {v}"));
    }
    if let Some(v) = &pi.gradle_version {
        facts.push(format!("Gradle {v}"));
    }
    if let Some(v) = pi.builtin_kotlin {
        facts.push(format!("built-in Kotlin: {}", if v { "on" } else { "off" }));
    }
    if let Some(v) = &pi.ios_deployment_target {
        facts.push(format!("iOS {v}"));
    }
    if let Some(v) = pi.swift_pm_integrated {
        facts.push(format!("SwiftPM in Xcode: {}", if v { "yes" } else { "no" }));
    }
    if pi.swift_pm_disabled_in_pubspec == Some(true) {
        facts.push("SwiftPM disabled in pubspec".into());
    }
    facts
}

/// Counts for one migration, over the app and the packages that ship.
#[derive(Default)]
struct Tally {
    worst: Option<Status>,
    blocker: usize,
    warning: usize,
    unknown: usize,
    upgradable: usize,
    app_affected: bool,
    packages_affected: usize,
}

fn tally(r: &ScanReport, m: Migration) -> Tally {
    let mut t = Tally::default();
    for p in all_reports(r).filter(|p| p.error.is_none() && ships(p)) {
        let s = p.status(m);
        t.worst = Some(t.worst.map_or(s, |w| w.max(s)));
        match s {
            Status::Blocker => t.blocker += 1,
            Status::Warning => t.warning += 1,
            Status::Unknown => t.unknown += 1,
            _ => {}
        }
        if s >= Status::Warning {
            if is_app(p) {
                t.app_affected = true;
            } else {
                t.packages_affected += 1;
            }
        }
        if fixed_by_upgrade(p, m) {
            t.upgradable += 1;
        }
    }
    t
}

/// One summary line: the overall status and the words that explain it, each
/// with the status that colors it.
pub(super) struct SummaryLine {
    pub status: Status,
    pub parts: Vec<(String, Status)>,
}

/// The summary row of one migration: its worst status and its counts.
pub(super) fn summary_line(r: &ScanReport, m: Migration) -> SummaryLine {
    let t = tally(r, m);
    let status = t.worst.unwrap_or(Status::NotApplicable);
    let mut parts = Vec::new();
    if m == Migration::MaterialUi && t.blocker == 0 && (t.app_affected || t.packages_affected > 0) {
        let who = match (t.app_affected, t.packages_affected) {
            (true, 0) => "the app uses".to_string(),
            (true, n) => format!("app + {} use", plural(n, "package", "packages")),
            (false, 1) => "1 package uses".to_string(),
            (false, n) => format!("{n} packages use"),
        };
        parts.push((format!("{who} SDK Material (deprecated)"), Status::NotApplicable));
    } else {
        if t.blocker > 0 {
            parts.push((plural(t.blocker, "blocker", "blockers"), Status::Blocker));
        }
        if t.warning > 0 {
            parts.push((plural(t.warning, "warning", "warnings"), Status::Warning));
        }
        if t.unknown > 0 {
            parts.push((format!("{} unknown", t.unknown), Status::Unknown));
        }
    }
    if t.upgradable > 0 {
        parts.push((format!("{} fixed by upgrading", t.upgradable), Status::Ready));
    }
    if parts.is_empty() {
        let word = if status == Status::Ready { "ready" } else { "not concerned" };
        parts.push((word.to_string(), status));
    }
    SummaryLine { status, parts }
}

/// The table keeps the app, plugins with something checked on their native
/// side (16 KB, AGP 9, SwiftPM) and anything blocked. Rows that would show
/// only "not concerned" (a Linux-only or web-only plugin) and packages with
/// only material_ui warnings (they have their own section) are left out.
pub(super) fn in_table(p: &PackageReport, all: bool) -> bool {
    if all || is_app(p) {
        return true;
    }
    if p.error.is_some() {
        return false;
    }
    Migration::ALL.iter().any(|&m| p.status(m) == Status::Blocker)
        || [Migration::PageSize16k, Migration::Agp9, Migration::SwiftPm].iter().any(|&m| p.status(m) >= Status::Ready)
}

/// What upgrading a blocked package would do, with the status that colors it
/// (`not_applicable` for a neutral remark).
pub(super) fn upgrade_hint(p: &PackageReport, ascii: bool) -> Option<(String, Status)> {
    if is_app(p) {
        return None;
    }
    let a = if ascii { "->" } else { "→" };
    // A minimum iOS version above the app's is fixed in the app, not by upgrading.
    let blockers = || p.findings.iter().filter(|f| f.status == Status::Blocker);
    if blockers().next().is_some() && blockers().all(|f| f.rule == "SPM-MIN-ABOVE-APP") {
        return Some((format!("{a} raise the app's iOS deployment target"), Status::NotApplicable));
    }
    match (newer(p), &p.latest) {
        (Some(l), _) => {
            let v = clean(&l.version, ascii);
            let fixed = Migration::ALL
                .into_iter()
                .filter(|&m| p.status(m) == Status::Blocker)
                .all(|m| l.status(m) <= Status::Ready);
            if fixed {
                let state = if l.worst() == Status::Ready { "ready" } else { "fixes these" };
                Some((format!("{a} upgrade to {v} ({state})"), Status::Ready))
            } else {
                Some((format!("{a} {v} is not ready either"), Status::Warning))
            }
        }
        (None, Some(_)) => Some((format!("{a} no ready version yet"), Status::Warning)),
        (None, None) if p.source == SourceKind::Hosted => {
            Some((format!("{a} newer versions not checked (--online)"), Status::NotApplicable))
        }
        (None, None) => None,
    }
}

/// `(files, count)` from a title such as `... (5 imports in 4 files)` or
/// `... (2 exports in 2 files)`; `word` is `import` or `export`.
pub(super) fn directive_counts(title: &str, word: &str) -> Option<(usize, usize)> {
    let inner = title.trim_end().rsplit_once(" (")?.1.strip_suffix(')')?;
    let (count, files) = inner.split_once(" in ")?;
    let num = |s: &str, word: &str| -> Option<usize> {
        let (n, rest) = s.trim().split_once(' ')?;
        rest.starts_with(word).then_some(())?;
        n.parse().ok()
    };
    Some((num(files, "file")?, num(count, word)?))
}

/// The material_ui section: the app's own imports in one phrase, and the
/// packages grouped by what can be done.
pub(super) struct Material<'a> {
    /// For example `467 imports in 467 files, 3 re-exports`; empty when the app is migrated.
    pub app: String,
    /// Packages whose newer version is ready, with that version.
    pub upgrade: Vec<(&'a PackageReport, &'a Latest)>,
    /// Packages with no ready version known.
    pub waiting: Vec<&'a PackageReport>,
    /// Hosted packages whose newer versions were not looked up.
    pub unchecked: Vec<&'a PackageReport>,
    /// True when something in this section breaks the build.
    pub breaks: bool,
}

/// The material_ui section, or `None` when nothing needs it.
pub(super) fn material(r: &ScanReport) -> Option<Material<'_>> {
    let is_mui = |f: &&Finding| f.migration == Migration::MaterialUi && f.status >= Status::Warning;
    let mut app: Vec<&Finding> = r.app.findings.iter().filter(is_mui).collect();
    // Imports first, then re-exports.
    app.sort_by(|a, b| b.rule.cmp(&a.rule));
    let pkgs: Vec<&PackageReport> =
        r.packages.iter().filter(|p| p.error.is_none() && p.status(Migration::MaterialUi) >= Status::Warning).collect();
    if app.is_empty() && pkgs.is_empty() {
        return None;
    }
    let breaks = app.iter().any(|f| f.status == Status::Blocker)
        || pkgs.iter().any(|p| p.status(Migration::MaterialUi) == Status::Blocker);
    let mut parts: Vec<String> = Vec::new();
    for f in &app {
        match (f.rule.as_str(), directive_counts(&f.title, "import")) {
            ("MUI-LEGACY-IMPORT", Some((files, imports))) => {
                parts.push(format!("{} in {}", plural(imports, "import", "imports"), plural(files, "file", "files")))
            }
            ("MUI-LEGACY-EXPORT", _) => {
                let n = directive_counts(&f.title, "export").map_or(f.evidence.len().max(1), |(_, n)| n);
                parts.push(plural(n, "re-export", "re-exports"))
            }
            _ => parts.push(f.title.clone()),
        }
    }
    let mut m = Material { app: parts.join(", "), upgrade: vec![], waiting: vec![], unchecked: vec![], breaks };
    for p in pkgs {
        match newer(p) {
            Some(l) if l.status(Migration::MaterialUi) <= Status::Ready => m.upgrade.push((p, l)),
            _ if p.latest.is_none() && p.source == SourceKind::Hosted => m.unchecked.push(p),
            _ => m.waiting.push(p),
        }
    }
    Some(m)
}

/// Findings listed one per line under "Warnings": warnings and unknowns,
/// material_ui excepted (it has its own section).
pub(super) fn warning_rows(r: &ScanReport) -> Vec<(&PackageReport, &Finding, String)> {
    let mut rows: Vec<(&PackageReport, &Finding, String)> = Vec::new();
    for p in all_reports(r).filter(|p| p.error.is_none()) {
        for f in p
            .findings
            .iter()
            .filter(|f| matches!(f.status, Status::Warning | Status::Unknown) && f.migration != Migration::MaterialUi)
        {
            // `ios: X` and `macos: X` from the same rule become `ios, macos: X`.
            if let Some((platform, rest)) = f.title.split_once(": ")
                && let Some(last) = rows.last_mut()
                && std::ptr::eq(last.0, p)
                && last.1.rule == f.rule
                && let Some((platforms, last_rest)) = last.2.split_once(": ")
                && last_rest == rest
                && !platform.contains(' ')
            {
                last.2 = format!("{platforms}, {platform}: {rest}");
                continue;
            }
            rows.push((p, f, f.title.clone()));
        }
    }
    rows
}

/// Packages with at least one blocker, the app first.
pub(super) fn blocked(r: &ScanReport) -> Vec<&PackageReport> {
    all_reports(r).filter(|p| p.findings.iter().any(|f| f.status == Status::Blocker)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_directive_counts() {
        assert_eq!(
            directive_counts("Imports Material/Cupertino from the SDK (5 imports in 4 files)", "import"),
            Some((4, 5))
        );
        assert_eq!(
            directive_counts("Re-exports Material/Cupertino from the SDK (1 export in 1 file)", "export"),
            Some((1, 1))
        );
        assert_eq!(directive_counts("Imports something", "import"), None);
        assert_eq!(directive_counts("x (a imports in 2 files)", "import"), None);
        assert_eq!(directive_counts("x (2 exports in 2 files)", "import"), None);
    }
}
