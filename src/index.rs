//! The public index: the same analysis run on popular pub.dev plugins,
//! written as JSON, per-package files, SVG badges and a static HTML page.
//! It only reads pub.dev and writes the site folder; it never publishes it.

use crate::lockfile::{is_valid_package_name, is_valid_version};
use crate::model::{Migration, PackageReport, Status};
use crate::pubdev::Client;
use anyhow::{Context, Result, bail};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const INDEX_FORMAT: u32 = 1;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IndexEntry {
    pub name: String,
    pub version: String,
    pub is_plugin: bool,
    #[serde(default)]
    pub native_platforms: Vec<String>,
    pub summary: BTreeMap<Migration, Status>,
    /// Rule ids that are not ready.
    #[serde(default)]
    pub rules: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct IndexFile {
    pub format: u32,
    pub generated_at: String,
    pub tool_version: String,
    pub rules_version: String,
    pub packages: Vec<IndexEntry>,
    #[serde(default)]
    pub failures: Vec<String>,
}

impl IndexEntry {
    /// The index entry of one analysed package: version, summary and rule ids.
    pub fn from_report(r: &PackageReport) -> IndexEntry {
        let mut rules: Vec<String> =
            r.findings.iter().filter(|f| f.status > Status::Ready).map(|f| f.rule.clone()).collect();
        rules.sort();
        rules.dedup();
        IndexEntry {
            name: r.name.clone(),
            version: r.version.clone(),
            is_plugin: r.is_plugin,
            native_platforms: r.native_platforms.clone(),
            summary: r.summary.clone(),
            rules,
        }
    }
}

impl IndexFile {
    /// Loads an index from a file path or an https URL, and validates it.
    pub fn load(src: &str, cache_dir: Option<PathBuf>) -> Result<IndexFile> {
        let bytes = if src.starts_with("https://") {
            Client::new(None, cache_dir)?.get_url(src, 64 * 1024 * 1024)?
        } else if src.contains("://") {
            bail!("only https:// URLs or local files are accepted for --index");
        } else {
            let meta = std::fs::metadata(src).with_context(|| format!("cannot read {src}"))?;
            if meta.len() > 64 * 1024 * 1024 {
                bail!("index file is too large");
            }
            std::fs::read(src)?
        };
        let idx: IndexFile = serde_json::from_slice(&bytes).context("invalid index JSON")?;
        if idx.format != INDEX_FORMAT {
            bail!("unsupported index format {}", idx.format);
        }
        if idx.packages.iter().any(|e| !is_valid_package_name(&e.name) || !is_valid_version(&e.version)) {
            bail!("index contains invalid package names or versions");
        }
        Ok(idx)
    }
}

/// RFC 3339 UTC timestamp for "now", without a date crate.
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem / 60) % 60, rem % 60)
}

/// Search queries used to collect popular plugins. pub.dev returns at most
/// 100 results per query, so several platform-filtered queries are merged.
pub const PLUGIN_QUERIES: &[(&str, &str)] = &[
    ("is:plugin", "downloads"),
    ("is:plugin platform:android", "downloads"),
    ("is:plugin platform:ios", "downloads"),
    ("is:plugin platform:macos", "downloads"),
    ("is:plugin platform:web", "downloads"),
    ("is:plugin platform:windows", "downloads"),
    ("is:plugin platform:linux", "downloads"),
    ("is:plugin", "likes"),
    ("is:plugin platform:android", "likes"),
    ("is:plugin platform:ios", "likes"),
    ("is:plugin", "points"),
];

/// Names of about `top` of the most downloaded plugins on pub.dev, merged
/// rank by rank across [`PLUGIN_QUERIES`].
pub fn top_plugins(client: &Client, top: usize) -> Result<Vec<String>> {
    let mut lists: Vec<Vec<String>> = Vec::new();
    for (q, sort) in PLUGIN_QUERIES {
        let mut list = Vec::new();
        'pages: for page in 1..=10 {
            // pub.dev sometimes refuses bursts of searches: retry with a pause.
            let mut attempt = 0;
            loop {
                match client.top_plugins_page(q, sort, page) {
                    Ok((batch, more)) => {
                        list.extend(batch);
                        if !more || list.len() >= top {
                            break 'pages;
                        }
                        break;
                    }
                    Err(e) if attempt < 3 => {
                        attempt += 1;
                        eprintln!("search {q:?} ({sort}) page {page} failed, retrying: {e:#}");
                        std::thread::sleep(std::time::Duration::from_secs(2 * attempt));
                    }
                    Err(e) if page == 1 && lists.is_empty() => return Err(e),
                    Err(e) => {
                        eprintln!("search {q:?} ({sort}) stopped at page {page}: {e:#}");
                        break 'pages;
                    }
                }
            }
        }
        lists.push(list);
        if lists.iter().map(Vec::len).sum::<usize>() >= top * 2 {
            break;
        }
    }
    let mut names: Vec<String> = Vec::new();
    let longest = lists.iter().map(Vec::len).max().unwrap_or(0);
    'outer: for rank in 0..longest {
        for l in &lists {
            if let Some(n) = l.get(rank)
                && !names.contains(n)
            {
                names.push(n.clone());
                if names.len() >= top {
                    break 'outer;
                }
            }
        }
    }
    Ok(names)
}

/// What `build` produced: the index itself and the full report of each package.
pub struct BuildResult {
    pub index: IndexFile,
    pub reports: Vec<PackageReport>,
}

/// Analyses the latest version of each package (cached), `jobs` at a time.
pub fn build(client: &Client, names: &[String], jobs: usize) -> Result<BuildResult> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(jobs.clamp(1, 16)).build()?;
    let results: Vec<(String, Result<PackageReport>)> =
        pool.install(|| names.par_iter().map(|n| (n.clone(), client.analyze_version(n, None))).collect());
    let mut reports = Vec::new();
    let mut failures = Vec::new();
    for (name, r) in results {
        match r {
            Ok(r) => reports.push(r),
            Err(e) => failures.push(format!("{name}: {e:#}")),
        }
    }
    let index = IndexFile {
        format: INDEX_FORMAT,
        generated_at: now_rfc3339(),
        tool_version: crate::TOOL_VERSION.into(),
        rules_version: crate::RULES_VERSION.into(),
        packages: reports.iter().map(IndexEntry::from_report).collect(),
        failures,
    };
    Ok(BuildResult { index, reports })
}

fn write_file(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, data).with_context(|| format!("cannot write {}", path.display()))
}

/// Writes index.json, index.html, and for each package packages/<name>.json,
/// packages/<name>.html and badges/<name>.svg into `out`. `site_url` is where
/// the site will be served, used in the badge snippet of each package page.
pub fn write_site(result: &BuildResult, out: &Path, site_url: &str) -> Result<()> {
    let site_url = crate::badge::normalize_index_url(site_url)?;
    write_file(&out.join("index.json"), &serde_json::to_vec_pretty(&result.index)?)?;
    for r in &result.reports {
        // Names were validated, so they are safe as file names.
        if !is_valid_package_name(&r.name) {
            continue;
        }
        let packages = out.join("packages");
        write_file(&packages.join(format!("{}.json", r.name)), &serde_json::to_vec_pretty(r)?)?;
        write_file(&packages.join(format!("{}.html", r.name)), package_html(r, &result.index, &site_url).as_bytes())?;
        write_file(&out.join("badges").join(format!("{}.svg", r.name)), crate::badge::svg(&r.summary).as_bytes())?;
    }
    write_file(&out.join("index.html"), html(&result.index).as_bytes())?;
    Ok(())
}

/// Largest package list file accepted by [`read_package_list`].
const MAX_PACKAGE_LIST: u64 = 1024 * 1024;

/// Parses a package list: one name per line, `#` starts a comment, blank
/// lines are skipped, duplicates are dropped. Any invalid name is an error
/// that gives its line number.
pub fn parse_package_list(text: &str) -> Result<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let name = line.split('#').next().unwrap_or("").trim();
        if name.is_empty() {
            continue;
        }
        crate::badge::check_package_name(name).with_context(|| format!("line {}", i + 1))?;
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    }
    Ok(names)
}

/// Reads and parses a package list file (see [`parse_package_list`]).
pub fn read_package_list(path: &Path) -> Result<Vec<String>> {
    let meta = std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
    if meta.len() > MAX_PACKAGE_LIST {
        bail!("{} is too large for a package list", path.display());
    }
    let text = std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    parse_package_list(&text).with_context(|| format!("invalid package list {}", path.display()))
}

/// Escapes text for HTML element content and attribute values.
pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

fn cell(s: Status) -> &'static str {
    match s {
        Status::NotApplicable => "<td class=na>–</td>",
        Status::Ready => "<td class=ok>ready</td>",
        Status::Unknown => "<td class=unk>unknown</td>",
        Status::Warning => "<td class=warn>warning</td>",
        Status::Blocker => "<td class=bad>blocker</td>",
    }
}

/// Static, self-contained HTML page (no external scripts or fonts).
pub fn html(idx: &IndexFile) -> String {
    let mut rows = String::new();
    for e in &idx.packages {
        let name = html_escape(&e.name);
        let _ = write!(
            rows,
            "<tr id=\"{name}\"><td><a href=\"packages/{name}.html\">{name}</a> <a class=pub href=\"https://pub.dev/packages/{name}\" rel=\"noopener\">pub.dev</a></td><td>{}</td>",
            html_escape(&e.version)
        );
        for m in Migration::ALL {
            rows.push_str(cell(e.summary.get(&m).copied().unwrap_or(Status::NotApplicable)));
        }
        let _ = writeln!(rows, "<td class=rules>{}</td></tr>", html_escape(&e.rules.join(" ")));
    }
    let mut head = String::new();
    for m in Migration::ALL {
        let _ = write!(head, "<th>{}</th>", html_escape(m.title()));
    }
    let mut counts = String::new();
    for m in Migration::ALL {
        let ready = idx
            .packages
            .iter()
            .filter(|e| e.summary.get(&m).copied().unwrap_or(Status::NotApplicable) <= Status::Ready)
            .count();
        let _ = write!(counts, "<li>{}: {ready}/{} not blocked</li>", html_escape(m.title()), idx.packages.len());
    }
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src 'self'">
<title>FlutterReady index</title>
<style>
body{{font-family:system-ui,sans-serif;margin:2rem;color:#1b1b1b}}table{{border-collapse:collapse;width:100%}}
th,td{{border-bottom:1px solid #ddd;padding:.35rem .5rem;text-align:left;font-size:.9rem}}th{{position:sticky;top:0;background:#fafafa}}
.ok{{color:#2e7d32}}.warn{{color:#b45309}}.bad{{color:#c62828;font-weight:600}}.na{{color:#999}}.unk{{color:#6a1b9a}}.rules{{font-family:monospace;font-size:.75rem;color:#555}}
input{{padding:.4rem;width:20rem;margin:1rem 0}}tr:target{{background:#fff8e1}}.pub{{font-size:.75rem;color:#555}}
</style></head><body>
<h1>FlutterReady index</h1>
<p>Static readiness of popular Flutter plugins for the 2026-2027 migrations. Generated {gen} with FlutterReady {tv} (rules {rv}). {n} packages. Static analysis of published archives: confirm with a real build.</p>
<ul>{counts}</ul>
<p>Maintain a plugin? Run <code>ready badge your_plugin</code> to get a README badge that links to its report page. <a href="https://github.com/ababacarcisse/flutterready#add-the-badge-to-your-plugin" rel="noopener">How it works</a>.</p>
<input id=q placeholder="Filter packages" aria-label="Filter packages">
<table><thead><tr><th>Package</th><th>Version</th>{head}<th>Rules</th></tr></thead><tbody id=rows>
{rows}</tbody></table>
<script>
document.getElementById('q').addEventListener('input',function(e){{var q=e.target.value.toLowerCase();for(var r of document.querySelectorAll('#rows tr')){{r.style.display=r.textContent.toLowerCase().indexOf(q)>=0?'':'none';}}}});
</script>
</body></html>
"#,
        gen = html_escape(&idx.generated_at),
        tv = html_escape(&idx.tool_version),
        rv = html_escape(&idx.rules_version),
        n = idx.packages.len(),
    )
}

/// The report page of one package, where its badge links: status per
/// migration, the rules that are not ready, and the badge snippet. Static and
/// self-contained; every value from the analysis is escaped.
pub fn package_html(r: &PackageReport, idx: &IndexFile, site_url: &str) -> String {
    let name = html_escape(&r.name);
    let mut statuses = String::new();
    for m in Migration::ALL {
        let _ = write!(statuses, "<tr><th scope=row>{}</th>", html_escape(m.title()));
        statuses.push_str(match r.status(m) {
            Status::NotApplicable => "<td class=na>not concerned</td>",
            s => cell(s),
        });
        statuses.push_str("</tr>\n");
    }
    let mut findings = String::new();
    let mut shown: Vec<&crate::model::Finding> = r.findings.iter().filter(|f| f.status > Status::Ready).collect();
    shown.sort_by(|a, b| b.status.cmp(&a.status).then_with(|| a.rule.cmp(&b.rule)));
    for f in &shown {
        let rule = html_escape(&f.rule);
        let rule = match crate::rules::catalog::find(&f.rule) {
            Some(doc) => format!("<a href=\"{}\" rel=\"noopener\"><code>{rule}</code></a>", html_escape(doc.docs)),
            None => format!("<code>{rule}</code>"),
        };
        let _ = write!(
            findings,
            "<li><span class={}>{}</span> {rule} · {}: {}",
            match f.status {
                Status::Blocker => "bad",
                Status::Warning => "warn",
                _ => "unk",
            },
            html_escape(f.status.label()),
            html_escape(f.migration.title()),
            html_escape(&f.title)
        );
        if !f.detail.is_empty() {
            let _ = write!(findings, "<br><small>{}</small>", html_escape(&f.detail));
        }
        findings.push_str("</li>\n");
    }
    let findings = if findings.is_empty() {
        "<p class=ok>Nothing to migrate: this version is ready for every migration FlutterReady checks.</p>".to_string()
    } else {
        format!("<ul>\n{findings}</ul>")
    };
    let snippet = match crate::badge::snippets(&r.name, site_url) {
        Ok(s) => format!(
            "<h2>Add this badge to your README</h2>\n<pre>{}</pre>\n<p>Or run <code>ready badge {name}</code>. The badge is rebuilt every night.</p>",
            html_escape(&s.markdown)
        ),
        Err(_) => String::new(),
    };
    format!(
        r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src 'self'">
<title>{name} {version} · FlutterReady</title>
<style>
body{{font-family:system-ui,sans-serif;margin:2rem auto;max-width:48rem;padding:0 1rem;color:#1b1b1b}}table{{border-collapse:collapse}}
th,td{{border-bottom:1px solid #ddd;padding:.35rem .75rem;text-align:left}}li{{margin:.4rem 0}}
pre{{background:#f6f8fa;padding:.75rem;overflow-x:auto;white-space:pre-wrap;word-break:break-all}}
.ok{{color:#2e7d32}}.warn{{color:#b45309}}.bad{{color:#c62828;font-weight:600}}.na{{color:#999}}.unk{{color:#6a1b9a}}
</style></head><body>
<p><a href="../index.html#{name}">FlutterReady index</a></p>
<h1>{name} <small>{version}</small></h1>
<p><img src="../badges/{name}.svg" alt="FlutterReady status of {name}"></p>
<p>Static readiness of the latest version of <a href="https://pub.dev/packages/{name}" rel="noopener">{name}</a> on pub.dev for the 2026-2027 Flutter migrations. Static analysis of the published archive: confirm with a real build.</p>
<table><tbody>
{statuses}</tbody></table>
<h2>What to fix</h2>
{findings}
{snippet}
<p><small>Generated {gen} with FlutterReady {tv} (rules {rv}). <a href="{name}.json">JSON report</a>. Check it yourself: <code>ready check {name}</code>.</small></p>
</body></html>
"#,
        version = html_escape(&r.version),
        gen = html_escape(&idx.generated_at),
        tv = html_escape(&idx.tool_version),
        rv = html_escape(&idx.rules_version),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_shape() {
        let t = now_rfc3339();
        assert_eq!(t.len(), 20);
        assert!(t.starts_with("20"));
        assert!(t.ends_with('Z'));
    }

    #[test]
    fn html_is_escaped() {
        let idx = IndexFile {
            format: 1,
            generated_at: "<x>".into(),
            tool_version: "1".into(),
            rules_version: "1".into(),
            packages: vec![],
            failures: vec![],
        };
        assert!(html(&idx).contains("&lt;x&gt;"));
    }

    fn report(name: &str) -> PackageReport {
        PackageReport {
            name: name.into(),
            version: "1.0.0<b>".into(),
            source: crate::model::SourceKind::Hosted,
            dependency: crate::model::DependencyKind::DirectMain,
            is_plugin: true,
            native_platforms: vec!["ios".into()],
            root: None,
            summary: crate::model::summarize(&[]),
            findings: vec![],
            latest: None,
            error: None,
            via: vec![],
        }
    }

    fn empty_index() -> IndexFile {
        IndexFile {
            format: 1,
            generated_at: "2026-12-25T03:17:00Z".into(),
            tool_version: "0.3.0".into(),
            rules_version: "\"r\"".into(),
            packages: vec![],
            failures: vec![],
        }
    }

    #[test]
    fn package_page_is_escaped() {
        let mut r = report("camera");
        r.summary.insert(Migration::UiScene, Status::Blocker);
        r.findings.push(crate::model::Finding {
            rule: "<script>alert(1)</script>".into(),
            migration: Migration::UiScene,
            status: Status::Blocker,
            title: "uses <img src=x onerror=alert(1)>".into(),
            detail: "a & b".into(),
            evidence: vec![],
        });
        let page = package_html(&r, &empty_index(), crate::badge::DEFAULT_INDEX_URL);
        assert!(!page.contains("<script>") && !page.contains("<img src=x"), "{page}");
        assert!(page.contains("&lt;script&gt;") && page.contains("a &amp; b") && page.contains("1.0.0&lt;b&gt;"));
        assert!(page.contains("&quot;r&quot;"));
        assert!(page.contains("<span class=bad>blocker</span>"));
        assert!(page.contains("<img src=\"../badges/camera.svg\""));
        assert!(page.contains(
            "[![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/camera.svg)](https://ababacarcisse.github.io/flutterready/packages/camera.html)"
        ));
        assert!(page.contains("href=\"../index.html#camera\""));
    }

    #[test]
    fn ready_package_page_says_so() {
        let page = package_html(&report("path_provider"), &empty_index(), "https://me.github.io/fr");
        assert!(page.contains("Nothing to migrate"));
        assert!(page.contains("https://me.github.io/fr/badges/path_provider.svg"));
    }

    #[test]
    fn index_rows_have_anchors() {
        let mut idx = empty_index();
        idx.packages.push(IndexEntry::from_report(&report("camera")));
        let page = html(&idx);
        assert!(page.contains("<tr id=\"camera\">"), "{page}");
        assert!(page.contains("href=\"packages/camera.html\""));
    }

    #[test]
    fn write_site_writes_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let r = report("camera");
        let mut index = empty_index();
        index.packages.push(IndexEntry::from_report(&r));
        let result = BuildResult { index, reports: vec![r] };
        write_site(&result, dir.path(), crate::badge::DEFAULT_INDEX_URL).unwrap();
        for f in ["index.json", "index.html", "packages/camera.json", "packages/camera.html", "badges/camera.svg"] {
            assert!(dir.path().join(f).is_file(), "{f} missing");
        }
        assert!(write_site(&result, dir.path(), "http://insecure").is_err());
    }

    #[test]
    fn package_lists() {
        let text = "# comment\ncamera\n\n  url_launcher  # trailing\ncamera\n";
        assert_eq!(parse_package_list(text).unwrap(), vec!["camera", "url_launcher"]);
        let e = format!("{:#}", parse_package_list("camera\nBad-Name\n").unwrap_err());
        assert!(e.contains("line 2"), "{e}");
    }

    #[test]
    fn extra_packages_file_is_valid() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/extra-packages.txt");
        read_package_list(&path).unwrap();
    }
}
