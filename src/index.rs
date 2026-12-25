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

/// Writes index.json, packages/*.json, badges/*.svg and index.html into `out`.
pub fn write_site(result: &BuildResult, out: &Path) -> Result<()> {
    write_file(&out.join("index.json"), &serde_json::to_vec_pretty(&result.index)?)?;
    for r in &result.reports {
        // Names were validated, so they are safe as file names.
        if !is_valid_package_name(&r.name) {
            continue;
        }
        write_file(&out.join("packages").join(format!("{}.json", r.name)), &serde_json::to_vec_pretty(r)?)?;
        write_file(&out.join("badges").join(format!("{}.svg", r.name)), badge(&r.summary).as_bytes())?;
    }
    write_file(&out.join("index.html"), html(&result.index).as_bytes())?;
    Ok(())
}

fn badge_value(summary: &BTreeMap<Migration, Status>) -> (String, &'static str) {
    let blockers = summary.values().filter(|s| **s == Status::Blocker).count();
    let warnings = summary.values().filter(|s| **s == Status::Warning).count();
    if blockers > 0 {
        (format!("{blockers} blocker{}", if blockers > 1 { "s" } else { "" }), "#c62828")
    } else if warnings > 0 {
        (format!("{warnings} warning{}", if warnings > 1 { "s" } else { "" }), "#e65100")
    } else {
        ("ready".into(), "#2e7d32")
    }
}

/// A shields-style SVG badge: "flutter ready | ready".
pub fn badge(summary: &BTreeMap<Migration, Status>) -> String {
    let (value, color) = badge_value(summary);
    let label = "flutter ready";
    let lw = 10 + label.len() * 7;
    let vw = 10 + value.len() * 7;
    let w = lw + vw;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="20" role="img" aria-label="{label}: {value}"><title>{label}: {value}</title><rect width="{lw}" height="20" fill="#555"/><rect x="{lw}" width="{vw}" height="20" fill="{color}"/><g fill="#fff" text-anchor="middle" font-family="Verdana,DejaVu Sans,sans-serif" font-size="11"><text x="{lx}" y="14">{label}</text><text x="{vx}" y="14">{value}</text></g></svg>"##,
        lx = lw / 2,
        vx = lw + vw / 2,
    )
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
            "<tr><td><a href=\"https://pub.dev/packages/{name}\" rel=\"noopener\">{name}</a></td><td>{}</td>",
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
.ok{{color:#2e7d32}}.warn{{color:#e65100}}.bad{{color:#c62828;font-weight:600}}.na{{color:#999}}.unk{{color:#6a1b9a}}.rules{{font-family:monospace;font-size:.75rem;color:#555}}
input{{padding:.4rem;width:20rem;margin:1rem 0}}
</style></head><body>
<h1>FlutterReady index</h1>
<p>Static readiness of popular Flutter plugins for the 2026-2027 migrations. Generated {gen} with FlutterReady {tv} (rules {rv}). {n} packages. Static analysis of published archives: confirm with a real build.</p>
<ul>{counts}</ul>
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
    fn badge_colors() {
        let mut s: BTreeMap<Migration, Status> = Migration::ALL.iter().map(|&m| (m, Status::Ready)).collect();
        assert!(badge(&s).contains("ready"));
        s.insert(Migration::Agp9, Status::Blocker);
        assert!(badge(&s).contains("1 blocker"));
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
}
