//! Read-only view of a package's files, from a directory or a tar.gz archive.
//!
//! Only the parts the rules need are collected (pubspec.yaml, lib/, android/,
//! ios/, macos/, darwin/), with hard limits on file count and size, so a
//! hostile archive or a huge directory cannot exhaust memory or time.

use anyhow::{Context, Result, bail};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Top-level entries of a package that the rules look at.
pub const INTERESTING_ROOTS: &[&str] = &["lib", "android", "ios", "macos", "darwin"];
/// Directories never worth walking inside a package.
const SKIP_DIRS: &[&str] =
    &[".git", ".dart_tool", "build", ".gradle", "Pods", ".build", ".swiftpm", "node_modules", ".idea", ".cxx"];
/// Maximum number of files collected per package.
pub const MAX_FILES: usize = 20_000;
/// Maximum size of one file the rules will read.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Maximum total uncompressed bytes kept from one archive.
pub const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
/// Maximum compressed archive size downloaded.
pub const MAX_COMPRESSED_BYTES: u64 = 128 * 1024 * 1024;

/// Read access to a package, by relative path with `/` separators.
pub trait PackageFiles: Sync {
    /// All collected files, sorted.
    fn paths(&self) -> &[String];
    /// Contents of a file, if present and not larger than `max` bytes.
    fn read(&self, rel: &str, max: u64) -> Option<Vec<u8>>;

    fn exists(&self, rel: &str) -> bool {
        self.paths().binary_search_by(|p| p.as_str().cmp(rel)).is_ok()
    }

    fn read_text(&self, rel: &str) -> Option<String> {
        let bytes = self.read(rel, 8 * 1024 * 1024)?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    /// Files under a directory prefix (`android/`), sorted.
    fn under<'a>(&'a self, prefix: &'a str) -> Box<dyn Iterator<Item = &'a String> + 'a> {
        let paths = self.paths();
        let start = paths.partition_point(|p| p.as_str() < prefix);
        Box::new(paths[start..].iter().take_while(move |p| p.starts_with(prefix)))
    }
}

fn is_interesting(rel: &str) -> bool {
    if rel == "pubspec.yaml" {
        return true;
    }
    match rel.split_once('/') {
        Some((top, _)) => INTERESTING_ROOTS.contains(&top),
        None => false,
    }
}

/// A package on disk.
pub struct DirFiles {
    root: PathBuf,
    paths: Vec<String>,
    /// True when the walk stopped at MAX_FILES.
    pub truncated: bool,
}

impl DirFiles {
    /// Lists the files of a package directory that the rules read, within the limits.
    pub fn open(root: &Path) -> Result<DirFiles> {
        let meta = fs::metadata(root).with_context(|| format!("cannot read {}", root.display()))?;
        if !meta.is_dir() {
            bail!("{} is not a directory", root.display());
        }
        let mut paths = Vec::new();
        let mut truncated = false;
        if root.join("pubspec.yaml").is_file() {
            paths.push("pubspec.yaml".to_string());
        }
        for top in INTERESTING_ROOTS {
            let dir = root.join(top);
            // symlink_metadata: never follow a symlinked top-level directory.
            match fs::symlink_metadata(&dir) {
                Ok(m) if m.is_dir() => {}
                _ => continue,
            }
            if walk(&dir, top, &mut paths, 0) {
                truncated = true;
                break;
            }
        }
        paths.sort();
        Ok(DirFiles { root: root.to_path_buf(), paths, truncated })
    }
}

/// Recursive walk that does not follow symlinks. Returns true if truncated.
fn walk(dir: &Path, rel: &str, out: &mut Vec<String>, depth: usize) -> bool {
    if depth > 24 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else { return false };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let Ok(ft) = entry.file_type() else { continue };
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let child_rel = format!("{rel}/{name}");
        if ft.is_dir() {
            if SKIP_DIRS.contains(&name) {
                continue;
            }
            if walk(&entry.path(), &child_rel, out, depth + 1) {
                return true;
            }
        } else if ft.is_file() {
            if out.len() >= MAX_FILES {
                return true;
            }
            out.push(child_rel);
        }
    }
    false
}

impl PackageFiles for DirFiles {
    fn paths(&self) -> &[String] {
        &self.paths
    }

    fn read(&self, rel: &str, max: u64) -> Option<Vec<u8>> {
        if !self.exists(rel) {
            return None;
        }
        let path = self.root.join(rel);
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > max.min(MAX_FILE_BYTES) {
            return None;
        }
        let mut buf = Vec::with_capacity(meta.len() as usize);
        fs::File::open(&path).ok()?.take(max.min(MAX_FILE_BYTES)).read_to_end(&mut buf).ok()?;
        Some(buf)
    }
}

/// A package held in memory, extracted from a pub.dev `.tar.gz` archive.
pub struct MemFiles {
    paths: Vec<String>,
    data: BTreeMap<String, Vec<u8>>,
}

impl MemFiles {
    /// Builds from explicit files (used by tests and fixtures).
    pub fn from_map(data: BTreeMap<String, Vec<u8>>) -> MemFiles {
        let paths = data.keys().cloned().collect();
        MemFiles { paths, data }
    }

    /// Extracts the interesting files of a gzip-compressed tarball. Nothing is
    /// written to disk. Entries with absolute paths, `..`, links or devices are
    /// ignored, and total size is capped.
    pub fn from_tar_gz(bytes: &[u8]) -> Result<MemFiles> {
        let gz = flate2::read::GzDecoder::new(bytes);
        // Hard cap on decompressed bytes, whatever the tar headers claim.
        let limited = gz.take(MAX_ARCHIVE_BYTES + 1);
        let mut archive = tar::Archive::new(limited);
        let mut data = BTreeMap::new();
        let mut total: u64 = 0;
        for entry in archive.entries().context("invalid archive")? {
            let mut entry = entry.context("invalid archive entry")?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let raw = entry.path().context("invalid path in archive")?.into_owned();
            let Some(rel) = normalize(&raw) else { continue };
            if !is_interesting(&rel) {
                continue;
            }
            if data.len() >= MAX_FILES {
                break;
            }
            let size = entry.header().size().unwrap_or(0);
            if size > MAX_FILE_BYTES {
                continue;
            }
            let mut buf = Vec::with_capacity(size.min(1 << 20) as usize);
            (&mut entry).take(MAX_FILE_BYTES).read_to_end(&mut buf).context("cannot read archive entry")?;
            total += buf.len() as u64;
            if total > MAX_ARCHIVE_BYTES {
                bail!("archive is larger than {} bytes once decompressed", MAX_ARCHIVE_BYTES);
            }
            data.insert(rel, buf);
        }
        Ok(MemFiles::from_map(data))
    }
}

/// Turns an archive path into a clean relative path, or None if unsafe.
fn normalize(p: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for c in p.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str()?.to_string()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if parts.is_empty() {
        return None;
    }
    Some(parts.join("/"))
}

impl PackageFiles for MemFiles {
    fn paths(&self) -> &[String] {
        &self.paths
    }
    fn read(&self, rel: &str, max: u64) -> Option<Vec<u8>> {
        let d = self.data.get(rel)?;
        if d.len() as u64 > max {
            return None;
        }
        Some(d.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tar_gz(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (path, data) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_entry_type(tar::EntryType::Regular);
            // set_path refuses "..", so write the raw name like a hostile tool would.
            let name = path.as_bytes();
            header.as_old_mut().name[..name.len()].copy_from_slice(name);
            header.set_cksum();
            builder.append(&header, *data).unwrap();
        }
        let tar = builder.into_inner().unwrap();
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        std::io::Write::write_all(&mut enc, &tar).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn extracts_only_interesting_and_safe_entries() {
        let gz = tar_gz(&[
            ("pubspec.yaml", b"name: x"),
            ("lib/x.dart", b"import 'package:flutter/material.dart';"),
            ("example/lib/main.dart", b"ignored"),
            ("../escape/lib/evil.dart", b"evil"),
            ("android/build.gradle", b"apply plugin: 'com.android.library'"),
        ]);
        let files = MemFiles::from_tar_gz(&gz).unwrap();
        assert_eq!(files.paths(), &["android/build.gradle", "lib/x.dart", "pubspec.yaml"]);
        assert!(files.read_text("lib/x.dart").unwrap().contains("material"));
        assert_eq!(files.under("android/").count(), 1);
    }

    #[test]
    fn rejects_garbage() {
        assert!(MemFiles::from_tar_gz(b"not a gzip").is_err());
    }

    #[test]
    fn dir_files_walks_and_skips() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("lib/src")).unwrap();
        fs::create_dir_all(root.join("android/build/tmp")).unwrap();
        fs::create_dir_all(root.join("example/lib")).unwrap();
        fs::write(root.join("pubspec.yaml"), "name: x").unwrap();
        fs::write(root.join("lib/src/a.dart"), "a").unwrap();
        fs::write(root.join("android/build/tmp/junk"), "j").unwrap();
        fs::write(root.join("android/build.gradle"), "g").unwrap();
        fs::write(root.join("example/lib/main.dart"), "m").unwrap();
        let files = DirFiles::open(root).unwrap();
        assert_eq!(files.paths(), &["android/build.gradle", "lib/src/a.dart", "pubspec.yaml"]);
        assert_eq!(files.read("lib/src/a.dart", 10).unwrap(), b"a");
        assert!(files.read("lib/src/a.dart", 0).is_none());
        assert!(files.read("../etc/passwd", 100).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn dir_files_does_not_follow_symlinks() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.dart"), "s").unwrap();
        fs::create_dir_all(dir.path().join("lib")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("lib/link")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("android")).unwrap();
        let files = DirFiles::open(dir.path()).unwrap();
        assert!(files.paths().is_empty(), "{:?}", files.paths());
    }
}
