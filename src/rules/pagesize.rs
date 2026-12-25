//! Android 16 KB memory pages: checks the ELF alignment of the native
//! libraries a package ships. Libraries fetched from Maven at build time are
//! not seen.
//!
//! Source: developer.android.com/guide/practices/page-sizes. Google Play
//! requires 16 KB support for apps targeting Android 15+ on 64-bit devices and
//! blocks updates that lack it from 1 February 2027. Every PT_LOAD segment of
//! arm64-v8a and x86_64 libraries must be aligned to at least 2^14. NDK r28+
//! aligns by default; older NDKs need `-Wl,-z,max-page-size=16384`.

use super::{Ver, android_build_file};
use crate::elf::{PAGE_16K, load_alignment};
use crate::files::PackageFiles;
use crate::gradle::Script;
use crate::model::{Evidence, Finding, Migration, Status};
use crate::pubspec::Pubspec;
use std::io::{Cursor, Read};

const ABIS_64: &[&str] = &["arm64-v8a", "x86_64"];
const MAX_AAR_ENTRIES: usize = 10_000;
const MAX_SO_BYTES: u64 = 256 * 1024 * 1024;

fn finding(rule: &str, status: Status, title: &str, detail: String, evidence: Vec<Evidence>) -> Finding {
    Finding { rule: rule.into(), migration: Migration::PageSize16k, status, title: title.into(), detail, evidence }
}

fn abi_of(path: &str) -> Option<&'static str> {
    path.split('/').find_map(|c| ABIS_64.iter().copied().find(|a| *a == c))
}

/// (location, min alignment) for every 64-bit .so in an AAR (zip) archive.
fn libs_in_aar(bytes: &[u8]) -> Vec<(String, Option<u64>)> {
    let mut out = Vec::new();
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else { return out };
    for i in 0..zip.len().min(MAX_AAR_ENTRIES) {
        let Ok(mut entry) = zip.by_index(i) else { continue };
        let name = entry.name().to_string();
        if !name.ends_with(".so") || abi_of(&name).is_none() || entry.size() > MAX_SO_BYTES {
            continue;
        }
        let mut buf = Vec::new();
        if (&mut entry).take(MAX_SO_BYTES).read_to_end(&mut buf).is_err() {
            out.push((name, None));
            continue;
        }
        out.push((name, load_alignment(&buf).map(|a| a.min_load_align)));
    }
    out
}

/// 16 KB page findings: the alignment of the .so files (also inside .aar) under android/.
pub fn check(files: &dyn PackageFiles, pubspec: &Pubspec) -> Vec<Finding> {
    let binaries: Vec<&String> =
        files.under("android/").filter(|p| p.ends_with(".so") || p.ends_with(".aar")).collect();
    let native = pubspec.native("android").is_some();
    if !native && binaries.is_empty() {
        return vec![];
    }
    let mut unaligned = Vec::new();
    let mut aligned = 0usize;
    let mut unreadable = Vec::new();
    for path in &binaries {
        let Some(bytes) = files.read(path, MAX_SO_BYTES) else {
            unreadable.push(Evidence::file(path.as_str()));
            continue;
        };
        let libs: Vec<(String, Option<u64>)> = if path.ends_with(".aar") {
            libs_in_aar(&bytes).into_iter().map(|(n, a)| (format!("{path}!{n}"), a)).collect()
        } else if abi_of(path).is_some() {
            vec![(path.to_string(), load_alignment(&bytes).map(|a| a.min_load_align))]
        } else {
            vec![]
        };
        for (loc, align) in libs {
            match align {
                Some(a) if a >= PAGE_16K => aligned += 1,
                Some(a) => {
                    unaligned.push(Evidence { file: loc, line: None, snippet: Some(format!("LOAD align 0x{a:x}")) })
                }
                None => unreadable.push(Evidence::file(loc)),
            }
        }
    }
    let mut out = Vec::new();
    if !unaligned.is_empty() {
        let n = unaligned.len();
        unaligned.truncate(super::MAX_EVIDENCE);
        out.push(finding(
            "16K-UNALIGNED-SO",
            Status::Blocker,
            "Bundles 64-bit native libraries not aligned to 16 KB",
            format!(
                "{n} arm64-v8a/x86_64 librar{} with LOAD segments below 2^14. Google Play blocks app updates \
                 without 16 KB support from 1 February 2027. The plugin must ship libraries rebuilt with NDK r28+ \
                 (or relinked with -Wl,-z,max-page-size=16384 and -Wl,-z,common-page-size=16384).",
                if n == 1 { "y" } else { "ies" }
            ),
            unaligned,
        ));
    }
    if !unreadable.is_empty() {
        unreadable.truncate(super::MAX_EVIDENCE);
        out.push(finding(
            "16K-UNREADABLE",
            Status::Unknown,
            "Could not read some native libraries",
            "Files were too large or not valid ELF/AAR files.".into(),
            unreadable,
        ));
    }
    // Libraries built from source with the app's NDK.
    if let Some((path, text)) = android_build_file(files) {
        let script = Script::parse(&text);
        if !script.find_all("externalNativeBuild").is_empty() {
            let flags = files
                .under("android/")
                .filter(|p| p.ends_with("CMakeLists.txt") || p.ends_with(".mk"))
                .filter_map(|p| files.read_text(p))
                .any(|t| t.contains("max-page-size=16384"));
            let pinned = script.find_setting("ndkVersion").and_then(|off| {
                let line = script.line_text(off);
                let q = line.find(['"', '\''])?;
                let v = &line[q + 1..];
                let end = v.find(['"', '\''])?;
                Some((off, v[..end].to_string()))
            });
            match pinned {
                Some((off, v)) if !flags && Ver::parse(&v).is_some_and(|x| x.0 < 28) => out.push(finding(
                    "16K-OLD-NDK",
                    Status::Warning,
                    "Builds native code with a pinned NDK older than r28",
                    format!(
                        "ndkVersion {v} does not align to 16 KB by default. Use NDK r28+ or add \
                         -Wl,-z,max-page-size=16384 and -Wl,-z,common-page-size=16384 to the linker flags."
                    ),
                    vec![Evidence::at(path, script.line_of(off), script.line_text(off))],
                )),
                _ => out.push(finding(
                    "16K-SOURCE-BUILD",
                    Status::Ready,
                    "Native code is compiled from source with the app's NDK",
                    "Aligned to 16 KB with NDK r28+ (Flutter's default NDK) or the linker flags.".into(),
                    vec![],
                )),
            }
        }
    }
    if out.iter().all(|f| f.status <= Status::Ready) && out.iter().all(|f| f.rule != "16K-SOURCE-BUILD") {
        let detail = if aligned > 0 {
            format!("{aligned} bundled 64-bit librar{} aligned to 16 KB.", if aligned == 1 { "y" } else { "ies" })
        } else {
            "No bundled native libraries. Libraries pulled from Maven dependencies are not inspected \
             (only a real build shows them)."
                .into()
        };
        out.push(finding("16K-READY", Status::Ready, "Ready for 16 KB pages", detail, vec![]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elf::synthetic_elf64;
    use crate::files::MemFiles;
    use std::collections::BTreeMap;
    use std::io::Write;

    fn plugin() -> Pubspec {
        Pubspec::parse("name: p\nflutter:\n  plugin:\n    platforms:\n      android:\n        package: a.b\n        pluginClass: P\n").unwrap()
    }

    fn aar(libs: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (n, d) in libs {
            w.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(d).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn unaligned_jnilib_and_aar() {
        let mut m = BTreeMap::new();
        m.insert("android/build.gradle".to_string(), b"android { namespace 'a' }".to_vec());
        m.insert("android/src/main/jniLibs/arm64-v8a/libold.so".to_string(), synthetic_elf64(&[4096, 4096]));
        m.insert("android/src/main/jniLibs/armeabi-v7a/libold.so".to_string(), b"32-bit ignored".to_vec());
        m.insert(
            "android/libs/sdk.aar".to_string(),
            aar(&[
                ("jni/x86_64/libsdk.so", synthetic_elf64(&[16384])),
                ("jni/arm64-v8a/libsdk.so", synthetic_elf64(&[4096])),
            ]),
        );
        let out = check(&MemFiles::from_map(m), &plugin());
        assert_eq!(out[0].rule, "16K-UNALIGNED-SO");
        assert_eq!(out[0].evidence.len(), 2);
        assert!(out[0].evidence.iter().any(|e| e.file.contains("sdk.aar!jni/arm64-v8a")));
    }

    #[test]
    fn aligned_and_pure_java() {
        let mut m = BTreeMap::new();
        m.insert("android/src/main/jniLibs/arm64-v8a/libnew.so".to_string(), synthetic_elf64(&[16384, 65536]));
        let out = check(&MemFiles::from_map(m), &plugin());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "16K-READY");
        assert!(out[0].detail.contains("1 bundled"));
    }

    #[test]
    fn old_pinned_ndk() {
        let mut m = BTreeMap::new();
        m.insert(
            "android/build.gradle".to_string(),
            b"android {\n namespace 'a'\n ndkVersion \"25.1.8937393\"\n externalNativeBuild { cmake { path 'CMakeLists.txt' } }\n}\n".to_vec(),
        );
        let out = check(&MemFiles::from_map(m.clone()), &plugin());
        assert_eq!(out[0].rule, "16K-OLD-NDK");
        m.insert(
            "android/CMakeLists.txt".to_string(),
            b"target_link_options(x PRIVATE \"-Wl,-z,max-page-size=16384\")".to_vec(),
        );
        let out = check(&MemFiles::from_map(m), &plugin());
        assert_eq!(out[0].rule, "16K-SOURCE-BUILD");
    }
}
