//! Finds where each locked package lives on disk. It only computes paths;
//! reading and analysing the packages is done by `scan`.
//!
//! Preferred source: `.dart_tool/package_config.json`, written by `pub get`,
//! which gives the exact root of every package. Fallback: the pub cache layout.

use crate::lockfile::{Description, LockedPackage, is_valid_package_name};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct PackageConfig {
    packages: Vec<PackageConfigEntry>,
}

#[derive(Deserialize)]
struct PackageConfigEntry {
    name: String,
    #[serde(rename = "rootUri")]
    root_uri: String,
}

/// Package roots by name, from a package_config.json file.
pub fn read_package_config(path: &Path) -> Option<HashMap<String, PathBuf>> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 16 * 1024 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    let cfg: PackageConfig = serde_json::from_str(&text).ok()?;
    let base = path.parent()?;
    let mut out = HashMap::new();
    for p in cfg.packages {
        if let Some(root) = uri_to_path(&p.root_uri, base) {
            out.insert(p.name, root);
        }
    }
    Some(out)
}

/// Converts a package_config rootUri (absolute file URI or relative URI) to a path.
pub fn uri_to_path(uri: &str, base: &Path) -> Option<PathBuf> {
    if let Some(rest) = uri.strip_prefix("file://") {
        let decoded = percent_decode(rest)?;
        // file:///C:/Users/... on Windows.
        let b = decoded.as_bytes();
        if b.len() >= 3 && b[0] == b'/' && b[2] == b':' && b[1].is_ascii_alphabetic() {
            return Some(PathBuf::from(&decoded[1..]));
        }
        return Some(PathBuf::from(decoded));
    }
    if uri.contains("://") {
        return None;
    }
    Some(base.join(percent_decode(uri)?))
}

fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The pub cache directory: `$PUB_CACHE`, or the platform default.
pub fn pub_cache_dir() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("PUB_CACHE").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    if cfg!(windows)
        && let Some(local) = std::env::var_os("LOCALAPPDATA")
    {
        return Some(PathBuf::from(local).join("Pub").join("Cache"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".pub-cache"))
}

/// Directory name pub uses under `hosted/` for a repository URL.
pub fn hosted_dir_name(url: &str) -> String {
    let u = url.trim_end_matches('/');
    let u = u.strip_prefix("https://").unwrap_or(u);
    let mut out = String::new();
    for c in u.chars() {
        if "<>:\"\\/|?*%".contains(c) {
            out.push_str(&format!("%{}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

fn repo_name(url: &str) -> String {
    let last = url.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or("repo");
    last.strip_suffix(".git").unwrap_or(last).to_string()
}

/// Candidate roots for a package in the pub cache, best first.
pub fn cache_candidates(pkg: &LockedPackage, cache: &Path, project: &Path) -> Vec<PathBuf> {
    match &pkg.description {
        Description::Hosted { name, url } => {
            if !is_valid_package_name(name) {
                return vec![];
            }
            let folder = format!("{}-{}", name, pkg.version);
            let mut v = vec![cache.join("hosted").join(hosted_dir_name(url)).join(&folder)];
            if url.trim_end_matches('/') == "https://pub.dev" {
                v.push(cache.join("hosted").join("pub.dartlang.org").join(&folder));
            }
            v
        }
        Description::Git { url, path, resolved_ref } => {
            if resolved_ref.is_empty() || !resolved_ref.bytes().all(|b| b.is_ascii_hexdigit()) {
                return vec![];
            }
            let dir = cache.join("git").join(format!("{}-{}", repo_name(url), resolved_ref));
            let sub = Path::new(path);
            if sub.is_absolute() || sub.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return vec![];
            }
            vec![dir.join(sub)]
        }
        Description::Path { path, relative } => {
            let p = Path::new(path);
            if *relative || !p.is_absolute() { vec![project.join(p)] } else { vec![p.to_path_buf()] }
        }
        _ => vec![],
    }
}

/// Walks up from `start` (at most `levels` parents) looking for `rel`.
pub fn find_upwards(start: &Path, rel: &str, levels: usize) -> Option<PathBuf> {
    let mut dir = Some(start);
    for _ in 0..=levels {
        let d = dir?;
        let candidate = d.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
        dir = d.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DependencyKind, SourceKind};

    #[test]
    fn hosted_dir_names() {
        assert_eq!(hosted_dir_name("https://pub.dev"), "pub.dev");
        assert_eq!(hosted_dir_name("https://dart.example.com:8443/repo/"), "dart.example.com%588443%47repo");
    }

    #[test]
    fn file_uris() {
        let base = Path::new("/proj/.dart_tool");
        assert_eq!(
            uri_to_path("file:///home/me/.pub-cache/hosted/pub.dev/a-1.0.0", base).unwrap(),
            PathBuf::from("/home/me/.pub-cache/hosted/pub.dev/a-1.0.0")
        );
        assert_eq!(uri_to_path("file:///C:/Users/me%20x/a", base).unwrap(), PathBuf::from("C:/Users/me x/a"));
        assert_eq!(uri_to_path("../", base).unwrap(), PathBuf::from("/proj/.dart_tool/../"));
        assert!(uri_to_path("https://evil/x", base).is_none());
        assert!(uri_to_path("file:///bad%zz", base).is_none());
    }

    #[test]
    fn git_candidates_refuse_escapes() {
        let pkg = LockedPackage {
            name: "x".into(),
            version: "1.0.0".into(),
            source: SourceKind::Git,
            dependency: DependencyKind::Transitive,
            description: Description::Git {
                url: "https://github.com/acme/plugins.git".into(),
                path: "../../etc".into(),
                resolved_ref: "abc123".into(),
            },
        };
        assert!(cache_candidates(&pkg, Path::new("/c"), Path::new("/p")).is_empty());
        let mut ok = pkg.clone();
        ok.description = Description::Git {
            url: "https://github.com/acme/plugins.git".into(),
            path: "packages/x".into(),
            resolved_ref: "abc123".into(),
        };
        assert_eq!(
            cache_candidates(&ok, Path::new("/c"), Path::new("/p")),
            vec![PathBuf::from("/c/git/plugins-abc123/packages/x")]
        );
    }
}
