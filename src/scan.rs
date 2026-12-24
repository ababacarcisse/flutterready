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
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub project: PathBuf,
    /// Also analyse `direct dev` dependencies (they do not ship in the app).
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
    }
}

fn analyze_locked(
    p: &LockedPackage,
    config: Option<&HashMap<String, PathBuf>>,
    cache: Option<&Path>,
    project: &Path,
    ctx: &RuleContext,
) -> PackageReport {
    let mut candidates = Vec::new();
    if let Some(root) = config.and_then(|c| c.get(&p.name)) {
        candidates.push(root.clone());
    }
    if let Some(cache) = cache {
        candidates.extend(locate::cache_candidates(p, cache, project));
    } else if matches!(p.description, Description::Path { .. }) {
        candidates.extend(locate::cache_candidates(p, Path::new(""), project));
    }
    let Some(root) = candidates.into_iter().find(|c| c.join("pubspec.yaml").is_file()) else {
        return error_report(p, "not found locally: run `flutter pub get` first".into());
    };
    let files = match DirFiles::open(&root) {
        Ok(f) => f,
        Err(e) => return error_report(p, format!("{e:#}")),
    };
    let Some(text) = files.read_text("pubspec.yaml") else {
        return error_report(p, "pubspec.yaml unreadable".into());
    };
    let pubspec = match Pubspec::parse(&text) {
        Ok(ps) => ps,
        Err(e) => return error_report(p, format!("invalid pubspec.yaml: {e:#}")),
    };
    let mut r = report_for(
        &files,
        &pubspec,
        ctx,
        &p.version,
        p.source.clone(),
        p.dependency.clone(),
        Some(root.display().to_string()),
    );
    r.name = p.name.clone();
    if files.truncated {
        r.error = Some(format!("only the first {} files were analysed", crate::files::MAX_FILES));
    }
    r
}

pub fn scan(opts: &ScanOptions) -> Result<ScanReport> {
    let project =
        dunce::canonicalize(&opts.project).with_context(|| format!("cannot open {}", opts.project.display()))?;
    let pubspec_path = project.join("pubspec.yaml");
    if !pubspec_path.is_file() {
        bail!("{} has no pubspec.yaml: point --project at a Flutter app", project.display());
    }
    let app_pubspec = Pubspec::parse(&std::fs::read_to_string(&pubspec_path)?).context("invalid pubspec.yaml")?;
    let lock_path = locate::find_upwards(&project, "pubspec.lock", 4)
        .context("no pubspec.lock found: run `flutter pub get` first")?;
    let lock = Lockfile::read(&lock_path)?;
    let config = locate::find_upwards(&project, ".dart_tool/package_config.json", 4)
        .and_then(|p| locate::read_package_config(&p));
    let cache = opts.pub_cache.clone().or_else(locate::pub_cache_dir);

    let flutter_root = config.as_ref().and_then(|c| c.get("flutter")).map(PathBuf::as_path);
    let app = project::analyze(&project, &app_pubspec, lock.flutter_sdk.clone(), lock.dart_sdk.clone(), flutter_root);
    let ctx = app.ctx.clone();

    let selected: Vec<&LockedPackage> = lock
        .packages
        .iter()
        .filter(|p| p.source != SourceKind::Sdk)
        .filter(|p| p.name != app_pubspec.name)
        .filter(|p| opts.include_dev || p.dependency != DependencyKind::DirectDev)
        .collect();
    let mut packages: Vec<PackageReport> =
        selected.par_iter().map(|p| analyze_locked(p, config.as_ref(), cache.as_deref(), &project, &ctx)).collect();
    packages.sort_by(|a, b| a.name.cmp(&b.name));

    let mut notes = Vec::new();
    let missing = packages.iter().filter(|p| p.error.as_deref().is_some_and(|e| e.starts_with("not found"))).count();
    if missing > 0 {
        notes.push(format!("{missing} package(s) were not found locally. Run `flutter pub get` and scan again."));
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
                    notes.push(format!("{failed} package(s) could not be checked on pub.dev."));
                }
            }
            Err(e) => notes.push(format!("online check skipped: {e:#}")),
        }
    }

    let totals = totals(&packages);
    let mut report = ScanReport {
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
