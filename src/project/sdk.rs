//! Finds the Flutter SDK a project uses and reads its version from files,
//! without running `flutter`. Every file is size-capped and every version
//! string is validated, because it ends up in the report and the plan.

use crate::rules::Ver;
use std::path::{Path, PathBuf};

/// Size cap for the small SDK and project files read to find the Flutter version.
const MAX_SDK_FILE_BYTES: u64 = 64 * 1024;

fn read_capped(path: &Path, max: u64) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// A Flutter version as the SDK writes it: `3.38.4`, `3.39.0-0.1.pre`,
/// `3.7.12+hotfix.1`. Anything else is refused, because the value ends up in
/// the report and in the plan.
pub fn is_valid_flutter_version(v: &str) -> bool {
    v.len() <= 64
        && v.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        && Ver::parse(v).is_some()
}

/// Reads the installed version of the Flutter SDK at `sdk`, without running it:
/// `bin/cache/flutter.version.json` (`frameworkVersion`, else `flutterVersion`),
/// else the first line of `version`.
pub fn sdk_version(sdk: &Path) -> Option<String> {
    let from_json = read_capped(&sdk.join("bin/cache/flutter.version.json"), MAX_SDK_FILE_BYTES).and_then(|text| {
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        ["frameworkVersion", "flutterVersion"]
            .iter()
            .filter_map(|k| v.get(*k).and_then(|x| x.as_str()))
            .map(str::trim)
            .find(|s| is_valid_flutter_version(s))
            .map(str::to_string)
    });
    from_json.or_else(|| {
        let text = read_capped(&sdk.join("version"), MAX_SDK_FILE_BYTES)?;
        let first = text.lines().next()?.trim();
        is_valid_flutter_version(first).then(|| first.to_string())
    })
}

/// Undoes Java properties escaping in a value: `C\:\\src\\flutter` -> `C:\src\flutter`.
fn unescape_properties(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\u{c}'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// The `flutter.sdk` entry of `android/local.properties`, unescaped.
fn local_properties_sdk(text: &str) -> Option<PathBuf> {
    text.lines().find_map(|l| {
        let t = l.trim_start();
        if t.starts_with('#') || t.starts_with('!') {
            return None;
        }
        let rest = t.strip_prefix("flutter.sdk")?;
        // The key ends at `=`, `:` or whitespace (`flutter.sdkVersion` is another key).
        if !rest.starts_with(['=', ':', ' ', '\t']) {
            return None;
        }
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest).trim();
        let path = unescape_properties(rest);
        (!path.is_empty() && !path.contains('\0')).then(|| PathBuf::from(path))
    })
}

/// Candidate roots of the Flutter SDK used by the project, best first:
/// the `flutter` package of package_config.json (`<sdk>/packages/flutter`),
/// `flutter.sdk` in android/local.properties, then `$FLUTTER_ROOT`.
pub fn flutter_sdk_candidates(project: &Path, flutter_package_root: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(root) = flutter_package_root {
        let names: Vec<_> = root.components().rev().take(2).map(|c| c.as_os_str().to_owned()).collect();
        if names.len() == 2
            && names[0] == "flutter"
            && names[1] == "packages"
            && let Some(sdk) = root.parent().and_then(Path::parent)
        {
            out.push(sdk.to_path_buf());
        }
    }
    if let Some(sdk) = read_capped(&project.join("android/local.properties"), MAX_SDK_FILE_BYTES)
        .as_deref()
        .and_then(local_properties_sdk)
    {
        out.push(sdk);
    }
    if let Some(root) = std::env::var_os("FLUTTER_ROOT").filter(|r| !r.is_empty()) {
        out.push(PathBuf::from(root));
    }
    out
}

/// Installed Flutter version, from the first SDK candidate that has one.
pub fn installed_flutter_version(project: &Path, flutter_package_root: Option<&Path>) -> Option<String> {
    flutter_sdk_candidates(project, flutter_package_root).iter().find_map(|sdk| sdk_version(sdk))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    #[test]
    fn local_properties_windows_escaping() {
        assert_eq!(
            local_properties_sdk("sdk.dir=C\\:\\\\Android\nflutter.sdk=C\\:\\\\src\\\\flutter\n"),
            Some(PathBuf::from("C:\\src\\flutter"))
        );
        assert_eq!(local_properties_sdk("flutter.sdk=C:\\\\src\\\\flutter"), Some(PathBuf::from("C:\\src\\flutter")));
        assert_eq!(local_properties_sdk("flutter.sdk = /home/me/flutter\n"), Some(PathBuf::from("/home/me/flutter")));
        assert_eq!(local_properties_sdk("# flutter.sdk=/x\n"), None);
        assert_eq!(local_properties_sdk("flutter.sdkVersion=1\n"), None);
        assert_eq!(unescape_properties("caf\\u00e9"), "café");
    }

    #[test]
    fn flutter_versions() {
        for ok in ["3.38.4", "3.39.0-0.1.pre", "3.7.12+hotfix.1"] {
            assert!(is_valid_flutter_version(ok), "{ok}");
        }
        for bad in ["", "v3.38.4", "3.38.4; rm -rf /", "3.38.4\u{1b}[31m", "main"] {
            assert!(!is_valid_flutter_version(bad), "{bad:?}");
        }
    }

    #[test]
    fn sdk_version_files() {
        let dir = tempfile::tempdir().unwrap();
        let sdk = dir.path();
        assert_eq!(sdk_version(sdk), None);
        std::fs::write(sdk.join("version"), "3.35.1\n").unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.35.1"));
        std::fs::create_dir_all(sdk.join("bin/cache")).unwrap();
        std::fs::write(sdk.join("bin/cache/flutter.version.json"), r#"{"flutterVersion":"3.38.3"}"#).unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.38.3"));
        std::fs::write(
            sdk.join("bin/cache/flutter.version.json"),
            r#"{"frameworkVersion":"3.38.4","flutterVersion":"3.38.3"}"#,
        )
        .unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.38.4"));
        // Hostile or oversized content is ignored.
        std::fs::write(sdk.join("bin/cache/flutter.version.json"), r#"{"frameworkVersion":"$(evil)"}"#).unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.35.1"));
        std::fs::write(sdk.join("version"), "9".repeat(70 * 1024)).unwrap();
        assert_eq!(sdk_version(sdk), None);
    }

    #[test]
    fn sdk_from_package_config_root() {
        let c = flutter_sdk_candidates(Path::new("/nonexistent"), Some(Path::new("/opt/flutter/packages/flutter/")));
        assert_eq!(c.first(), Some(&PathBuf::from("/opt/flutter")));
        let c = flutter_sdk_candidates(Path::new("/nonexistent"), Some(Path::new("/opt/elsewhere/flutter")));
        assert!(!c.contains(&PathBuf::from("/opt")));
    }
}
