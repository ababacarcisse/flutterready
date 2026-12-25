//! pub.dev client: package metadata, archive download (size-capped, SHA-256
//! verified) and an on-disk cache of analyses. Archives are analysed in memory
//! and never extracted to disk.

use crate::files::{MAX_COMPRESSED_BYTES, MemFiles};
use crate::lockfile::{is_valid_package_name, is_valid_version};
use crate::model::{DependencyKind, PackageReport, SourceKind};
use crate::pubspec::Pubspec;
use crate::rules::RuleContext;
use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

pub const DEFAULT_HOST: &str = "https://pub.dev";
const MAX_JSON_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
pub struct VersionInfo {
    pub version: String,
    pub archive_url: String,
    #[serde(default)]
    pub archive_sha256: Option<String>,
    #[serde(default)]
    pub retracted: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackageInfo {
    pub name: String,
    pub latest: VersionInfo,
    #[serde(default)]
    pub versions: Vec<VersionInfo>,
}

/// A pub.dev (or mirror) client over https, with an optional on-disk cache.
pub struct Client {
    agent: ureq::Agent,
    host: String,
    cache_dir: Option<PathBuf>,
}

/// Cache directory: `$FLUTTERREADY_CACHE`, or the platform cache dir.
pub fn default_cache_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("FLUTTERREADY_CACHE").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    if cfg!(windows) {
        return std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("flutterready").join("cache"));
    }
    if cfg!(target_os = "macos") {
        return std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Caches/flutterready"));
    }
    if let Some(x) = std::env::var_os("XDG_CACHE_HOME").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(x).join("flutterready"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache/flutterready"))
}

fn tls_config() -> ureq::tls::TlsConfig {
    let mut builder = ureq::tls::TlsConfig::builder();
    // Corporate proxies re-sign TLS: honour an explicit CA bundle if one is set.
    let ca = std::env::var_os("FLUTTERREADY_CA_FILE").or_else(|| std::env::var_os("SSL_CERT_FILE"));
    if let Some(path) = ca
        && let Ok(pem) = std::fs::read(&path)
    {
        let certs: Vec<ureq::tls::Certificate<'static>> = ureq::tls::parse_pem(&pem)
            .filter_map(|item| match item {
                Ok(ureq::tls::PemItem::Certificate(c)) => Some(c),
                _ => None,
            })
            .collect();
        if !certs.is_empty() {
            builder = builder.root_certs(ureq::tls::RootCerts::new_with_certs(&certs));
        }
    }
    builder.build()
}

impl Client {
    /// A client for `host` (default pub.dev); only https hosts are accepted.
    pub fn new(host: Option<&str>, cache_dir: Option<PathBuf>) -> Result<Client> {
        let host = host.unwrap_or(DEFAULT_HOST).trim_end_matches('/').to_string();
        if !host.starts_with("https://") {
            bail!("only https hosts are allowed: {host}");
        }
        let config = ureq::Agent::config_builder()
            .tls_config(tls_config())
            .proxy(ureq::Proxy::try_from_env())
            .timeout_global(Some(Duration::from_secs(120)))
            .user_agent(format!("flutterready/{} (static readiness checks)", crate::TOOL_VERSION))
            .max_redirects(5)
            .build();
        Ok(Client { agent: config.into(), host, cache_dir })
    }

    fn get_bytes(&self, url: &str, limit: u64, accept: &str) -> Result<Vec<u8>> {
        let mut resp = self.agent.get(url).header("Accept", accept).call().with_context(|| format!("GET {url}"))?;
        let body =
            resp.body_mut().with_config().limit(limit).read_to_vec().with_context(|| format!("reading {url}"))?;
        Ok(body)
    }

    /// GET an arbitrary https URL (used for remote indexes), size-capped.
    pub fn get_url(&self, url: &str, limit: u64) -> Result<Vec<u8>> {
        if !url.starts_with("https://") {
            bail!("only https URLs are allowed");
        }
        self.get_bytes(url, limit, "application/json")
    }

    /// Metadata of a package: its versions and archive URLs.
    pub fn package_info(&self, name: &str) -> Result<PackageInfo> {
        if !is_valid_package_name(name) {
            bail!("invalid package name {name:?}");
        }
        let url = format!("{}/api/packages/{}", self.host, name);
        let bytes = self.get_bytes(&url, MAX_JSON_BYTES, "application/vnd.pub.v2+json")?;
        let info: PackageInfo = serde_json::from_slice(&bytes).with_context(|| format!("invalid JSON from {url}"))?;
        if info.name != name {
            bail!("pub.dev answered for {} instead of {name}", info.name);
        }
        Ok(info)
    }

    /// One page of search results sorted by downloads (`page` starts at 1).
    /// `query` is a pub.dev search query such as `is:plugin platform:ios`.
    pub fn top_plugins_page(&self, query: &str, sort: &str, page: usize) -> Result<(Vec<String>, bool)> {
        #[derive(Deserialize)]
        struct Hit {
            package: String,
        }
        #[derive(Deserialize)]
        struct Search {
            packages: Vec<Hit>,
            next: Option<String>,
        }
        let q: String = query
            .bytes()
            .map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect();
        if !sort.bytes().all(|b| b.is_ascii_lowercase()) {
            bail!("invalid sort {sort:?}");
        }
        let url = format!("{}/api/search?q={q}&sort={sort}&page={page}", self.host);
        let bytes = self.get_bytes(&url, MAX_JSON_BYTES, "application/json")?;
        let s: Search = serde_json::from_slice(&bytes).with_context(|| format!("invalid JSON from {url}"))?;
        let names = s.packages.into_iter().map(|h| h.package).filter(|n| is_valid_package_name(n)).collect();
        Ok((names, s.next.is_some()))
    }

    /// Downloads an archive and checks its SHA-256 when pub.dev published one.
    pub fn download_archive(&self, v: &VersionInfo) -> Result<Vec<u8>> {
        let url = &v.archive_url;
        let allowed = url.starts_with(&format!("{}/", self.host))
            || url.starts_with("https://storage.googleapis.com/pub-packages/")
            || url.starts_with("https://pub.dartlang.org/");
        if !allowed {
            bail!("refusing archive URL outside pub.dev: {url}");
        }
        let bytes = self.get_bytes(url, MAX_COMPRESSED_BYTES, "application/octet-stream")?;
        if let Some(expected) = &v.archive_sha256 {
            let got = hex(&Sha256::digest(&bytes));
            if !got.eq_ignore_ascii_case(expected) {
                bail!("SHA-256 mismatch for {url}: expected {expected}, got {got}");
            }
        }
        Ok(bytes)
    }

    fn cache_path(&self, name: &str, version: &str) -> Option<PathBuf> {
        let dir = self.cache_dir.as_ref()?;
        Some(dir.join("analysis").join(crate::RULES_VERSION).join(format!("{name}-{version}.json")))
    }

    /// Analysis of a published version (from cache, or downloaded and analysed in memory).
    pub fn analyze_version(&self, name: &str, version: Option<&str>) -> Result<PackageReport> {
        if let Some(v) = version {
            if !is_valid_version(v) {
                bail!("invalid version {v:?}");
            }
            if let Some(cached) = self.read_cache(name, v) {
                return Ok(cached);
            }
        }
        let info = self.package_info(name)?;
        let v = match version {
            None => info.latest.clone(),
            Some(want) => info
                .versions
                .iter()
                .find(|x| x.version == want)
                .cloned()
                .with_context(|| format!("{name} {want} is not on pub.dev"))?,
        };
        if !is_valid_version(&v.version) {
            bail!("invalid version {:?} from pub.dev", v.version);
        }
        if let Some(cached) = self.read_cache(name, &v.version) {
            return Ok(cached);
        }
        let bytes = self.download_archive(&v)?;
        let report = analyze_archive(name, &v.version, &bytes, &RuleContext::default())?;
        self.write_cache(&report);
        Ok(report)
    }

    fn read_cache(&self, name: &str, version: &str) -> Option<PackageReport> {
        let path = self.cache_path(name, version)?;
        let meta = std::fs::metadata(&path).ok()?;
        if meta.len() > 8 * 1024 * 1024 {
            return None;
        }
        let text = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn write_cache(&self, report: &PackageReport) {
        let Some(path) = self.cache_path(&report.name, &report.version) else { return };
        let Some(dir) = path.parent() else { return };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let Ok(json) = serde_json::to_vec(report) else { return };
        // Write then rename, so a crash never leaves a half-written entry.
        let tmp = dir.join(format!(".{}-{}.tmp", report.name, std::process::id()));
        let ok = std::fs::File::create(&tmp).and_then(|mut f| f.write_all(&json)).is_ok();
        if ok {
            let _ = std::fs::rename(&tmp, &path);
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// Lower-case hexadecimal of `bytes`.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Analyses a pub.dev archive held in memory.
pub fn analyze_archive(name: &str, version: &str, bytes: &[u8], ctx: &RuleContext) -> Result<PackageReport> {
    let files = MemFiles::from_tar_gz(bytes).with_context(|| format!("cannot extract {name} {version}"))?;
    let text = crate::files::PackageFiles::read_text(&files, "pubspec.yaml").context("archive has no pubspec.yaml")?;
    let pubspec = Pubspec::parse(&text).context("invalid pubspec.yaml in archive")?;
    if pubspec.name != name {
        bail!("archive is for {} instead of {name}", pubspec.name);
    }
    Ok(crate::scan::report_for(&files, &pubspec, ctx, version, SourceKind::Archive, DependencyKind::Root, None))
}
