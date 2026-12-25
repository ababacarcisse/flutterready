//! Data model shared by the scanner, renderers, index and MCP server. Plain
//! serializable types: the JSON field names are a public format, so renaming one
//! is a breaking change. No I/O here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Readiness of one package for one migration. Ordered from best to worst so
/// `max()` gives the overall status.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// The migration does not concern this package (for example a pure Dart package).
    NotApplicable,
    /// Ready.
    Ready,
    /// The tool could not decide (files missing, unusual layout).
    Unknown,
    /// Works today, with a caveat or a deprecation.
    Warning,
    /// Not ready: breaks the build or keeps the app on the legacy path.
    Blocker,
}

impl Status {
    /// Lower-case word for the status, as shown in tables.
    pub fn label(self) -> &'static str {
        match self {
            Status::NotApplicable => "n/a",
            Status::Ready => "ready",
            Status::Unknown => "unknown",
            Status::Warning => "warning",
            Status::Blocker => "blocker",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// The migrations FlutterReady checks.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Migration {
    /// Android: 16 KB memory pages (Google Play, 64-bit ABIs).
    #[serde(rename = "page_size_16k")]
    PageSize16k,
    /// Android Gradle Plugin 9 and built-in Kotlin.
    Agp9,
    /// iOS/macOS: Swift Package Manager instead of CocoaPods.
    SwiftPm,
    /// iOS: the UIScene lifecycle, required by Xcode 27.
    #[serde(rename = "uiscene")]
    UiScene,
    /// Material and Cupertino moved to material_ui / cupertino_ui.
    MaterialUi,
}

impl Migration {
    /// Every migration, in plan order.
    pub const ALL: [Migration; 5] =
        [Migration::PageSize16k, Migration::Agp9, Migration::SwiftPm, Migration::UiScene, Migration::MaterialUi];

    /// Stable snake_case id, as used in JSON.
    pub fn id(self) -> &'static str {
        match self {
            Migration::PageSize16k => "page_size_16k",
            Migration::Agp9 => "agp9",
            Migration::SwiftPm => "swift_pm",
            Migration::UiScene => "uiscene",
            Migration::MaterialUi => "material_ui",
        }
    }

    /// Full name, for headings.
    pub fn title(self) -> &'static str {
        match self {
            Migration::PageSize16k => "16 KB pages",
            Migration::Agp9 => "AGP 9 / built-in Kotlin",
            Migration::SwiftPm => "Swift Package Manager",
            Migration::UiScene => "UIScene lifecycle",
            Migration::MaterialUi => "material_ui / cupertino_ui",
        }
    }

    /// Short name, for table columns and plan tags.
    pub fn short(self) -> &'static str {
        match self {
            Migration::PageSize16k => "16KB",
            Migration::Agp9 => "AGP9",
            Migration::SwiftPm => "SwiftPM",
            Migration::UiScene => "UIScene",
            Migration::MaterialUi => "material_ui",
        }
    }

    /// The migration with this `id`, if any.
    pub fn from_id(s: &str) -> Option<Migration> {
        Migration::ALL.into_iter().find(|m| m.id() == s)
    }
}

/// A place in a package where a rule found something.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    /// Path relative to the package root, with `/` separators.
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

impl Evidence {
    /// Evidence that points at a whole file.
    pub fn file(file: impl Into<String>) -> Self {
        Evidence { file: file.into(), line: None, snippet: None }
    }
    /// Evidence at one line, with the line text cut to 160 characters.
    pub fn at(file: impl Into<String>, line: u32, snippet: impl Into<String>) -> Self {
        let mut s: String = snippet.into();
        truncate_chars(&mut s, 160);
        Evidence { file: file.into(), line: Some(line), snippet: Some(s) }
    }
}

/// Truncates a string to at most `max` characters, on a char boundary.
pub fn truncate_chars(s: &mut String, max: usize) {
    if let Some((idx, _)) = s.char_indices().nth(max) {
        s.truncate(idx);
        s.push('…');
    }
}

/// One rule result for one package.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Stable rule id, for example `AGP9-KGP-APPLIED`. See `ready explain`.
    pub rule: String,
    pub migration: Migration,
    pub status: Status,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<Evidence>,
}

/// Where a dependency comes from, as written in pubspec.lock.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Hosted,
    Git,
    Path,
    Sdk,
    Archive,
    App,
}

/// The kind of dependency, from pubspec.lock.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DependencyKind {
    DirectMain,
    DirectDev,
    DirectOverridden,
    Transitive,
    /// Reachable only through dev_dependencies: it does not ship in the app.
    DevOnly,
    /// Reachable only through Flutter SDK packages (for example
    /// leak_tracker_flutter_testing, through flutter_test): the SDK pins its
    /// version, so upgrading Flutter is the only way to change it.
    WithFlutter,
    Root,
}

/// Analysis of a newer version of the same package (from pub.dev or an index).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    pub version: String,
    pub summary: BTreeMap<Migration, Status>,
}

/// Everything known about one package.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PackageReport {
    pub name: String,
    pub version: String,
    pub source: SourceKind,
    pub dependency: DependencyKind,
    pub is_plugin: bool,
    /// Platforms with native code in this package (android, ios, macos...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub native_platforms: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root: Option<String>,
    pub summary: BTreeMap<Migration, Status>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<Finding>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest: Option<Latest>,
    /// A problem that stopped the analysis of this package (not found, unreadable).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// For a transitive package: the app's direct dependencies that pull it
    /// in, so the parent to upgrade is known.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<String>,
}

impl Latest {
    /// Worst status of the newer version. A version with nothing to report
    /// (`not_applicable` everywhere) counts as ready.
    pub fn worst(&self) -> Status {
        self.summary.values().copied().max().unwrap_or(Status::NotApplicable).max(Status::Ready)
    }

    /// Status of the newer version for one migration, `not_applicable` counted
    /// as ready. A migration missing from the summary (an index built with
    /// older rules) is unknown, so an upgrade is never credited with fixing it.
    pub fn status(&self, m: Migration) -> Status {
        self.summary.get(&m).copied().unwrap_or(Status::Unknown).max(Status::Ready)
    }
}

impl PackageReport {
    /// Status of this package for one migration (`NotApplicable` when absent).
    pub fn status(&self, m: Migration) -> Status {
        self.summary.get(&m).copied().unwrap_or(Status::NotApplicable)
    }

    /// Worst status over every migration.
    pub fn worst(&self) -> Status {
        self.summary.values().copied().max().unwrap_or(Status::NotApplicable)
    }
}

/// Builds the per-migration summary from findings: the worst status per migration.
pub fn summarize(findings: &[Finding]) -> BTreeMap<Migration, Status> {
    let mut out = BTreeMap::new();
    for m in Migration::ALL {
        out.insert(m, Status::NotApplicable);
    }
    for f in findings {
        let e = out.entry(f.migration).or_insert(Status::NotApplicable);
        if f.status > *e {
            *e = f.status;
        }
    }
    out
}

/// Facts about the app project itself.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ProjectInfo {
    pub name: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flutter_constraint: Option<String>,
    /// Installed Flutter SDK version used by the project, when it can be read
    /// from the SDK (`bin/cache/flutter.version.json` or `version`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flutter_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dart_constraint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agp_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradle_version: Option<String>,
    /// Kotlin Gradle Plugin version the app declares, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kgp_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builtin_kotlin: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_dsl: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ios_deployment_target: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swift_pm_integrated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swift_pm_disabled_in_pubspec: Option<bool>,
    /// Dependencies that pubspec.yaml pins to one exact version: they often
    /// stop `flutter pub upgrade` from resolving.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pinned_dependencies: BTreeMap<String, String>,
}

/// Counts of packages per status, per migration.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Totals {
    pub packages: usize,
    pub plugins: usize,
    pub per_migration: BTreeMap<Migration, BTreeMap<Status, usize>>,
}

/// What a plan step is about.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// Upgrading the Flutter SDK itself.
    Flutter,
    /// Upgrading packages to versions that fix findings (see `upgrades`).
    Upgrade,
    /// A step of one migration (see `migration`).
    #[default]
    Migration,
}

/// One package to upgrade, with what the newer version fixes.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PackageUpgrade {
    pub package: String,
    pub from: String,
    pub to: String,
    /// True for a dependency listed in the app's pubspec.yaml.
    pub direct: bool,
    /// Migrations that the newer version makes ready.
    pub fixes: Vec<Migration>,
    /// Migrations still not ready in the newer version.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub still_open: Vec<Migration>,
    /// For a transitive package: the direct dependencies that pull it in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub via: Vec<String>,
}

/// One step of the migration plan.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlanStep {
    pub order: usize,
    #[serde(default)]
    pub kind: StepKind,
    /// The migration this step belongs to; `None` for general steps such as
    /// upgrading Flutter itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration: Option<Migration>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commands: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// True when the step is required before the migration can be switched on.
    pub blocking: bool,
    /// For an `upgrade` step: each package, its target version and what it fixes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub upgrades: Vec<PackageUpgrade>,
}

/// Current version of the `ready scan --format json` layout.
pub const SCHEMA_VERSION: u32 = 2;

fn schema_version() -> u32 {
    SCHEMA_VERSION
}

/// The full result of `ready scan`.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScanReport {
    /// Version of this JSON layout. It changes only when a field is removed,
    /// renamed or changes meaning; new fields can appear at any time.
    #[serde(default = "schema_version")]
    pub schema_version: u32,
    pub tool: String,
    pub tool_version: String,
    pub rules_version: String,
    pub project: ProjectInfo,
    /// Findings about the app's own files.
    pub app: PackageReport,
    pub packages: Vec<PackageReport>,
    pub totals: Totals,
    pub plan: Vec<PlanStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_names_match_ids() {
        for m in Migration::ALL {
            assert_eq!(serde_json::to_value(m).unwrap(), serde_json::Value::String(m.id().into()));
        }
    }
}
