//! `ready scan`: lockfile + local packages -> ScanReport.

use crate::files::{DirFiles, PackageFiles};
use crate::index::IndexFile;
use crate::locate;
use crate::lockfile::{Description, LockedPackage, Lockfile};
use crate::model::*;
use crate::plan;
use crate::project;
use crate::pubdev::Client;
use crate::pubspec::Pubspec;
use crate::rules::{self, RuleContext};
use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub project: PathBuf,
    /// Also analyse packages that do not ship in the app (dev dependencies)
    /// or that come pinned with the Flutter SDK.
    pub include_dev: bool,
    /// Query pub.dev for newer versions of packages that are not ready.
    pub online: bool,
    /// A FlutterReady index (file path or https URL) to look up newer versions.
    pub index: Option<String>,
    /// Override of the pub cache location.
    pub pub_cache: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
}

/// Builds a report for one package from its files.
pub fn report_for(
    files: &dyn PackageFiles,
    pubspec: &Pubspec,
    ctx: &RuleContext,
    version: &str,
    source: SourceKind,
    dependency: DependencyKind,
    root: Option<String>,
) -> PackageReport {
    let findings = rules::analyze(files, pubspec, ctx);
    PackageReport {
        name: pubspec.name.clone(),
        version: version.to_string(),
        source,
        dependency,
        is_plugin: pubspec.is_plugin,
        native_platforms: pubspec.native_platforms(),
        root,
        summary: summarize(&findings),
        findings,
        latest: None,
        error: None,
        via: vec![],
    }
}

fn error_report(p: &LockedPackage, msg: String) -> PackageReport {
    PackageReport {
        name: p.name.clone(),
        version: p.version.clone(),
        source: p.source.clone(),
        dependency: p.dependency.clone(),
        is_plugin: false,
        native_platforms: vec![],
        root: None,
        summary: summarize(&[]),
        findings: vec![],
        latest: None,
        error: Some(msg),
        via: vec![],
    }
}

/// A locked package after phase 1: its root and parsed pubspec, or why it
/// could not be read.
enum Located {
    Found { root: PathBuf, pubspec: Box<Pubspec> },
    Missing(String),
}

impl Located {
    fn pubspec(&self) -> Option<&Pubspec> {
        match self {
            Located::Found { pubspec, .. } => Some(pubspec),
            Located::Missing(_) => None,
        }
    }
}

/// Reads a package's pubspec.yaml once: no symlink, size-capped.
fn read_pubspec(root: &Path) -> Result<Pubspec, String> {
    let path = root.join("pubspec.yaml");
    let meta = std::fs::symlink_metadata(&path).map_err(|_| "pubspec.yaml unreadable".to_string())?;
    if !meta.is_file() || meta.len() > crate::yaml::MAX_YAML_BYTES as u64 {
        return Err("pubspec.yaml unreadable".into());
    }
    let bytes = std::fs::read(&path).map_err(|_| "pubspec.yaml unreadable".to_string())?;
    Pubspec::parse(&String::from_utf8_lossy(&bytes)).map_err(|e| format!("invalid pubspec.yaml: {e:#}"))
}

/// Phase 1: finds the root of a locked package and parses its pubspec.
/// SDK packages are found only through package_config.json.
fn locate_locked(
    p: &LockedPackage,
    config: Option<&HashMap<String, PathBuf>>,
    cache: Option<&Path>,
    project: &Path,
) -> Located {
    let mut candidates = Vec::new();
    if let Some(root) = config.and_then(|c| c.get(&p.name)) {
        candidates.push(root.clone());
    }
    if p.source != SourceKind::Sdk {
        if let Some(cache) = cache {
            candidates.extend(locate::cache_candidates(p, cache, project));
        } else if matches!(p.description, Description::Path { .. }) {
            candidates.extend(locate::cache_candidates(p, Path::new(""), project));
        }
    }
    let Some(root) = candidates.into_iter().find(|c| c.join("pubspec.yaml").is_file()) else {
        return Located::Missing("not found locally: run `flutter pub get` first".into());
    };
    match read_pubspec(&root) {
        Ok(pubspec) => Located::Found { root, pubspec: Box::new(pubspec) },
        Err(e) => Located::Missing(e),
    }
}

/// Phase 2: runs the rules on a located package, reusing the parsed pubspec.
fn analyze_located(
    p: &LockedPackage,
    located: &Located,
    dependency: DependencyKind,
    ctx: &RuleContext,
) -> PackageReport {
    let (root, pubspec) = match located {
        Located::Found { root, pubspec } => (root, pubspec),
        Located::Missing(msg) => return PackageReport { dependency, ..error_report(p, msg.clone()) },
    };
    let files = match DirFiles::open(root) {
        Ok(f) => f,
        Err(e) => return PackageReport { dependency, ..error_report(p, format!("{e:#}")) },
    };
    let mut r =
        report_for(&files, pubspec, ctx, &p.version, p.source.clone(), dependency, Some(root.display().to_string()));
    r.name = p.name.clone();
    if files.truncated {
        r.error = Some(format!("only the first {} files were analysed", crate::files::MAX_FILES));
    }
    r
}

/// Which locked packages ship in the app, from the dependency graph.
#[derive(Debug, PartialEq, Eq)]
enum Shipping {
    /// Names of the packages reachable from the app's `dependencies`.
    Known(HashSet<String>),
    /// The graph is incomplete: these reachable packages have no readable
    /// pubspec (or are not in the lockfile), so nothing is called dev-only.
    Unknown(Vec<String>),
}

/// Walks the graph of `dependencies` (never `dev_dependencies`) from the
/// app's own `dependencies`. `deps_of` returns `None` for a package whose
/// pubspec could not be read.
fn shipping<'a>(roots: &'a [String], deps_of: impl Fn(&str) -> Option<Option<&'a [String]>>) -> Shipping {
    let mut seen: HashSet<String> = HashSet::new();
    let mut unreadable = Vec::new();
    let mut todo: Vec<&str> = roots.iter().map(String::as_str).collect();
    while let Some(name) = todo.pop() {
        if !seen.insert(name.to_string()) {
            continue;
        }
        match deps_of(name) {
            Some(Some(deps)) => todo.extend(deps.iter().map(String::as_str)),
            // Locked but unreadable, or reachable and not locked at all.
            Some(None) | None => unreadable.push(name.to_string()),
        }
    }
    if unreadable.is_empty() {
        Shipping::Known(seen)
    } else {
        unreadable.sort();
        Shipping::Unknown(unreadable)
    }
}

/// Packages reachable from `roots` through `dependencies`, never entering a
/// package in `skip` (the Flutter SDK packages).
fn reachable<'a>(
    roots: impl IntoIterator<Item = &'a str>,
    skip: &HashSet<&str>,
    deps_of: &impl Fn(&str) -> Option<&'a [String]>,
) -> HashSet<&'a str> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut todo: Vec<&str> = roots.into_iter().filter(|n| !skip.contains(n)).collect();
    while let Some(name) = todo.pop() {
        if !seen.insert(name) {
            continue;
        }
        if let Some(deps) = deps_of(name) {
            todo.extend(deps.iter().map(String::as_str).filter(|n| !skip.contains(n)));
        }
    }
    seen
}

/// Why a package skipped as `with_flutter` is in the graph, for example
/// `leak_tracker_flutter_testing (through flutter_test, which flutter_riverpod depends on)`.
fn with_flutter_reason<'a>(
    name: &str,
    sdk: &HashSet<&str>,
    shipping_no_sdk: &HashSet<&str>,
    deps_of: &impl Fn(&str) -> Option<&'a [String]>,
) -> String {
    let mut sdk_parents: Vec<&str> =
        sdk.iter().copied().filter(|s| deps_of(s).is_some_and(|d| d.iter().any(|x| x == name))).collect();
    sdk_parents.sort();
    let Some(parent) = sdk_parents.iter().find(|s| **s != "flutter").or(sdk_parents.first()) else {
        return name.to_string();
    };
    let mut users: Vec<&str> =
        shipping_no_sdk.iter().copied().filter(|u| deps_of(u).is_some_and(|d| d.iter().any(|x| x == parent))).collect();
    users.sort();
    match users.first() {
        Some(u) => format!("{name} (through {parent}, which {u} depends on)"),
        None => format!("{name} (through {parent})"),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn scan(opts: &ScanOptions) -> Result<ScanReport> {
    let project =
        dunce::canonicalize(&opts.project).with_context(|| format!("cannot open {}", opts.project.display()))?;
    let pubspec_path = project.join("pubspec.yaml");
    if !pubspec_path.is_file() {
        bail!("{} has no pubspec.yaml: point --project at a Flutter app", project.display());
    }
    let app_pubspec =
        Pubspec::parse(&crate::lockfile::read_yaml_file(&pubspec_path)?).context("invalid pubspec.yaml")?;
    let lock_path = locate::find_upwards(&project, "pubspec.lock", 4)
        .context("no pubspec.lock found: run `flutter pub get` first")?;
    let lock = Lockfile::read(&lock_path)?;
    let config = locate::find_upwards(&project, ".dart_tool/package_config.json", 4)
        .and_then(|p| locate::read_package_config(&p));
    let cache = opts.pub_cache.clone().or_else(locate::pub_cache_dir);

    let flutter_root = config.as_ref().and_then(|c| c.get("flutter")).map(PathBuf::as_path);
    let app = project::analyze(&project, &app_pubspec, lock.flutter_sdk.clone(), lock.dart_sdk.clone(), flutter_root);
    let ctx = app.ctx.clone();

    // Phase 1 (parallel): locate every locked package, SDK ones included, and
    // parse its pubspec once.
    let locked: Vec<&LockedPackage> = lock.packages.iter().filter(|p| p.name != app_pubspec.name).collect();
    let located: Vec<Located> =
        locked.par_iter().map(|p| locate_locked(p, config.as_ref(), cache.as_deref(), &project)).collect();
    let by_name: HashMap<&str, &Located> = locked.iter().map(|p| p.name.as_str()).zip(located.iter()).collect();

    // Everything reachable from the app's `dependencies` ships.
    let ship = shipping(&app_pubspec.dependencies, |name| {
        by_name.get(name).map(|l| l.pubspec().map(|ps| ps.dependencies.as_slice()))
    });

    // Packages that ship only because a Flutter SDK package (flutter_test,
    // flutter_localizations...) depends on them: the SDK pins their version.
    let deps_of = |name: &str| by_name.get(name).and_then(|l| l.pubspec()).map(|ps| ps.dependencies.as_slice());
    let sdk: HashSet<&str> = locked.iter().filter(|p| p.source == SourceKind::Sdk).map(|p| p.name.as_str()).collect();
    let roots: Vec<&str> = app_pubspec.dependencies.iter().map(String::as_str).collect();
    let shipping_no_sdk = reachable(roots.iter().copied(), &sdk, &deps_of);
    // Direct dependencies that pull in each transitive package.
    let mut via: HashMap<&str, Vec<String>> = HashMap::new();
    for root in roots.iter().copied().filter(|r| !sdk.contains(r)) {
        for reached in reachable([root], &sdk, &deps_of) {
            if reached != root {
                via.entry(reached).or_default().push(root.to_string());
            }
        }
    }
    for v in via.values_mut() {
        v.sort();
    }

    // Phase 2 (parallel): analyse the packages that ship, or all with --include-dev.
    let mut skipped = 0usize;
    let mut selected: Vec<(&LockedPackage, &Located, DependencyKind)> = Vec::new();
    for (p, l) in locked.iter().zip(located.iter()) {
        if p.source == SourceKind::Sdk {
            continue;
        }
        let dependency = match (&ship, &p.dependency) {
            // A dev dependency that a shipping package also depends on ships too.
            (Shipping::Known(s), DependencyKind::DirectDev) if s.contains(&p.name) => DependencyKind::Transitive,
            (_, DependencyKind::DirectDev) => DependencyKind::DirectDev,
            (Shipping::Known(s), _) if !s.contains(&p.name) => DependencyKind::DevOnly,
            (Shipping::Known(_), DependencyKind::Transitive) if !shipping_no_sdk.contains(p.name.as_str()) => {
                DependencyKind::WithFlutter
            }
            (_, d) => d.clone(),
        };

        let dev = matches!(dependency, DependencyKind::DirectDev | DependencyKind::DevOnly);
        if dev && !opts.include_dev {
            skipped += 1;
            continue;
        }
        selected.push((p, l, dependency));
    }
    let mut packages: Vec<PackageReport> =
        selected.par_iter().map(|(p, l, dep)| analyze_located(p, l, dep.clone(), &ctx)).collect();
    for p in packages.iter_mut().filter(|p| p.dependency == DependencyKind::Transitive) {
        p.via = via.get(p.name.as_str()).cloned().unwrap_or_default();
    }
    // Packages pinned by the Flutter SDK are analysed (cheap) but only listed
    // with --include-dev: the app cannot change their version.
    let mut with_flutter: Vec<PackageReport> = Vec::new();
    if !opts.include_dev {
        let (pinned, rest): (Vec<_>, Vec<_>) =
            packages.into_iter().partition(|p| p.dependency == DependencyKind::WithFlutter);
        packages = rest;
        with_flutter = pinned;
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));

    let mut notes = Vec::new();
    let missing = packages.iter().filter(|p| p.error.as_deref().is_some_and(|e| e.starts_with("not found"))).count();
    if missing > 0 {
        notes.push(format!(
            "{} not found locally. Run `flutter pub get` and scan again.",
            plural(missing, "package was", "packages were")
        ));
    }
    if skipped > 0 {
        notes.push(format!(
            "{} used only by dev dependencies (tests, tooling) {} skipped; --include-dev shows {}.",
            plural(skipped, "package", "packages"),
            if skipped == 1 { "was" } else { "were" },
            if skipped == 1 { "it" } else { "them" },
        ));
    }
    if !with_flutter.is_empty() {
        let n = with_flutter.len();
        let mut note = format!(
            "{} with the Flutter SDK and {} left out: Flutter pins {}, so upgrading Flutter updates {}.",
            plural(n, "package comes", "packages come"),
            if n == 1 { "was" } else { "were" },
            if n == 1 { "its version" } else { "their versions" },
            if n == 1 { "it" } else { "them" },
        );
        let flagged: Vec<String> = with_flutter
            .iter()
            .filter(|p| p.error.is_none() && p.worst() >= Status::Warning)
            .map(|p| {
                let what: Vec<&str> =
                    Migration::ALL.into_iter().filter(|&m| p.status(m) >= Status::Warning).map(|m| m.short()).collect();
                format!(
                    "{} has {} findings",
                    with_flutter_reason(&p.name, &sdk, &shipping_no_sdk, &deps_of),
                    what.join(" and ")
                )
            })
            .collect();
        if !flagged.is_empty() {
            note.push_str(&format!(" Among them, {}.", flagged.join("; ")));
        }
        note.push_str(&format!(" --include-dev shows {}.", if n == 1 { "it" } else { "them" }));
        notes.push(note);
    }
    if let Shipping::Unknown(unreadable) = &ship {
        let mut shown: Vec<&str> = unreadable.iter().take(3).map(String::as_str).collect();
        if unreadable.len() > 3 {
            shown.push("...");
        }
        notes.push(format!(
            "Dev-only detection was skipped because some packages the app depends on could not be read ({}); \
             run `flutter pub get` so .dart_tool/package_config.json lists every package. Packages used only by \
             dev dependencies may be listed as transitive.",
            shown.join(", ")
        ));
    }
    notes.push(
        "Static analysis only: native libraries from Maven/CocoaPods dependencies and runtime behaviour are not \
         checked. Confirm with `ready verify-build`."
            .into(),
    );

    if let Some(index) = &opts.index {
        match IndexFile::load(index, opts.cache_dir.clone()) {
            Ok(idx) => apply_index(&mut packages, &idx),
            Err(e) => notes.push(format!("index not used: {e:#}")),
        }
    }
    if opts.online {
        match Client::new(None, opts.cache_dir.clone()) {
            Ok(client) => {
                let failed = enrich_online(&mut packages, &client);
                if failed > 0 {
                    notes.push(format!(
                        "{} not be checked on pub.dev.",
                        plural(failed, "package could", "packages could")
                    ));
                }
            }
            Err(e) => notes.push(format!("online check skipped: {e:#}")),
        }
    }

    let totals = totals(&packages);
    let mut report = ScanReport {
        schema_version: SCHEMA_VERSION,
        tool: "flutterready".into(),
        tool_version: crate::TOOL_VERSION.into(),
        rules_version: crate::RULES_VERSION.into(),
        project: app.info,
        app: app.report,
        packages,
        totals,
        plan: vec![],
        notes,
    };
    report.plan = plan::build(&report);
    Ok(report)
}

fn needs_newer(p: &PackageReport) -> bool {
    p.source == SourceKind::Hosted && p.error.is_none() && p.worst() >= Status::Warning
}

fn apply_index(packages: &mut [PackageReport], idx: &IndexFile) {
    let by_name: HashMap<&str, &crate::index::IndexEntry> = idx.packages.iter().map(|e| (e.name.as_str(), e)).collect();
    for p in packages.iter_mut().filter(|p| needs_newer(p)) {
        if let Some(e) = by_name.get(p.name.as_str()) {
            p.latest = Some(Latest { version: e.version.clone(), summary: e.summary.clone() });
        }
    }
}

/// Fills `latest` for packages that are not ready. Returns the failure count.
fn enrich_online(packages: &mut [PackageReport], client: &Client) -> usize {
    let todo: Vec<usize> = packages.iter().enumerate().filter(|(_, p)| needs_newer(p)).map(|(i, _)| i).collect();
    // A small pool: pub.dev and proxies dislike bursts.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build();
    let names: Vec<String> = todo.iter().map(|&i| packages[i].name.clone()).collect();
    let run = || -> Vec<Result<PackageReport>> { names.par_iter().map(|n| client.analyze_version(n, None)).collect() };
    let results = match pool {
        Ok(pool) => pool.install(run),
        Err(_) => run(),
    };
    let mut failed = 0;
    for (i, res) in todo.into_iter().zip(results) {
        match res {
            Ok(latest) => packages[i].latest = Some(Latest { version: latest.version, summary: latest.summary }),
            Err(_) => failed += 1,
        }
    }
    failed
}

pub fn totals(packages: &[PackageReport]) -> Totals {
    let mut per: BTreeMap<Migration, BTreeMap<Status, usize>> = BTreeMap::new();
    for m in Migration::ALL {
        let e = per.entry(m).or_default();
        for p in packages {
            *e.entry(p.status(m)).or_default() += 1;
        }
    }
    Totals { packages: packages.len(), plugins: packages.iter().filter(|p| p.is_plugin).count(), per_migration: per }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
        edges.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_dependencies_ship() {
        // flutter_test is a dev dependency: leak_tracker comes only through it.
        let g = graph(&[
            ("flutter", &["meta"]),
            ("meta", &[]),
            ("tts", &["flutter"]),
            ("flutter_test", &["flutter", "leak_tracker"]),
            ("leak_tracker", &["meta"]),
        ]);
        let roots = names(&["flutter", "tts"]);
        let ship = shipping(&roots, |n| g.get(n).map(|d| Some(d.as_slice())));
        let Shipping::Known(s) = ship else { panic!("graph is complete") };
        let mut s: Vec<_> = s.into_iter().collect();
        s.sort();
        assert_eq!(s, ["flutter", "meta", "tts"]);
    }

    #[test]
    fn unreadable_reachable_package_disables_detection() {
        let g = graph(&[("tts", &["flutter"]), ("orphan", &[])]);
        let roots = names(&["tts"]);
        // flutter is locked but unreadable; a cycle must not loop.
        let ship = shipping(&roots, |n| match n {
            "flutter" => Some(None),
            _ => g.get(n).map(|d| Some(d.as_slice())),
        });
        assert_eq!(ship, Shipping::Unknown(names(&["flutter"])));
        // A reachable name missing from the lockfile is just as unknown.
        let g = graph(&[("a", &["b"]), ("b", &["a", "ghost"])]);
        let roots = names(&["a"]);
        assert_eq!(shipping(&roots, |n| g.get(n).map(|d| Some(d.as_slice()))), Shipping::Unknown(names(&["ghost"])));
    }
}
