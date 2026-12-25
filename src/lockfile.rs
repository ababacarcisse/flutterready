//! pubspec.lock reader: each locked package with its version, source and
//! dependency kind. It does not resolve versions or read the pub cache.

use crate::model::{DependencyKind, SourceKind};
use crate::yaml;
use anyhow::{Context, Result, bail};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Description {
    Hosted { name: String, url: String },
    Git { url: String, path: String, resolved_ref: String },
    Path { path: String, relative: bool },
    Sdk(String),
    Other,
}

#[derive(Debug, Clone)]
pub struct LockedPackage {
    pub name: String,
    pub version: String,
    pub source: SourceKind,
    pub dependency: DependencyKind,
    pub description: Description,
}

#[derive(Debug, Clone, Default)]
pub struct Lockfile {
    pub packages: Vec<LockedPackage>,
    pub dart_sdk: Option<String>,
    pub flutter_sdk: Option<String>,
}

/// Package names on pub are lowercase identifiers. Anything else in a lockfile
/// is refused, because names are later used in paths and URLs.
pub fn is_valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && !name.as_bytes()[0].is_ascii_digit()
}

/// Dart reserved words: pub refuses them as package names.
const DART_RESERVED_WORDS: &[&str] = &[
    "assert", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum", "extends",
    "false", "final", "finally", "for", "if", "in", "is", "new", "null", "rethrow", "return", "super", "switch",
    "this", "throw", "true", "try", "var", "void", "while", "with",
];

/// Checks a name typed by a person or an agent against pub.dev's package
/// name rules: lowercase ASCII letters, digits and `_`, starting with a
/// letter, at most 64 characters, not a Dart reserved word. The error says
/// what to fix. `ready badge` and `ready report` share it.
pub fn check_package_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("the package name is empty");
    }
    if let Some((base, _)) = name.split_once('@') {
        bail!("{name:?}: give the package name without a version (try `{base}`)");
    }
    if name.len() > 64 {
        bail!("{name:?} is not a valid pub package name: it has more than 64 characters");
    }
    if !is_valid_package_name(name) || !name.as_bytes()[0].is_ascii_lowercase() {
        bail!(
            "{name:?} is not a valid pub package name: use lowercase letters, digits and underscores, starting with a letter (for example `my_plugin`)"
        );
    }
    if DART_RESERVED_WORDS.contains(&name) {
        bail!("{name:?} is not a valid pub package name: it is a Dart reserved word");
    }
    Ok(())
}

/// Versions are semver strings; keep to a safe character set.
pub fn is_valid_version(v: &str) -> bool {
    !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
}

/// Reads a YAML file (pubspec.lock, pubspec.yaml), refusing it before reading
/// when it is larger than the YAML size cap.
pub fn read_yaml_file(path: &Path) -> Result<String> {
    let meta = std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
    if meta.len() > yaml::MAX_YAML_BYTES as u64 {
        bail!("{} is too large ({} bytes, limit {})", path.display(), meta.len(), yaml::MAX_YAML_BYTES);
    }
    std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

impl Lockfile {
    /// Reads and parses a pubspec.lock file (size-capped).
    pub fn read(path: &Path) -> Result<Lockfile> {
        let text = read_yaml_file(path)?;
        Lockfile::parse(&text)
    }

    /// Parses the text of a pubspec.lock.
    pub fn parse(text: &str) -> Result<Lockfile> {
        let y = yaml::load(text)?;
        let Some(packages) = y["packages"].as_hash() else {
            if y["packages"].is_null() || y["packages"].is_badvalue() {
                return Ok(Lockfile {
                    packages: vec![],
                    dart_sdk: yaml::scalar_string(&y["sdks"]["dart"]),
                    flutter_sdk: yaml::scalar_string(&y["sdks"]["flutter"]),
                });
            }
            bail!("pubspec.lock: `packages` is not a map");
        };
        let mut out = Vec::with_capacity(packages.len());
        for (k, v) in packages {
            let Some(name) = k.as_str() else { continue };
            if !is_valid_package_name(name) {
                bail!("pubspec.lock: invalid package name {name:?}");
            }
            let version = yaml::scalar_string(&v["version"]).unwrap_or_default();
            if !version.is_empty() && !is_valid_version(&version) {
                bail!("pubspec.lock: invalid version {version:?} for {name}");
            }
            let source = match yaml::str_of(v, "source") {
                Some("hosted") => SourceKind::Hosted,
                Some("git") => SourceKind::Git,
                Some("path") => SourceKind::Path,
                Some("sdk") => SourceKind::Sdk,
                _ => SourceKind::Hosted,
            };
            let dependency = match yaml::str_of(v, "dependency") {
                Some("direct main") => DependencyKind::DirectMain,
                Some("direct dev") => DependencyKind::DirectDev,
                Some("direct overridden") => DependencyKind::DirectOverridden,
                _ => DependencyKind::Transitive,
            };
            let d = &v["description"];
            let description = match source {
                SourceKind::Hosted => Description::Hosted {
                    name: yaml::str_of(d, "name").unwrap_or(name).to_string(),
                    url: yaml::str_of(d, "url").unwrap_or("https://pub.dev").to_string(),
                },
                SourceKind::Git => Description::Git {
                    url: yaml::str_of(d, "url").unwrap_or_default().to_string(),
                    path: yaml::str_of(d, "path").unwrap_or(".").to_string(),
                    resolved_ref: yaml::str_of(d, "resolved-ref").unwrap_or_default().to_string(),
                },
                SourceKind::Path => Description::Path {
                    path: yaml::str_of(d, "path").unwrap_or_default().to_string(),
                    relative: yaml::is_true(&d["relative"]),
                },
                SourceKind::Sdk => Description::Sdk(d.as_str().unwrap_or("flutter").to_string()),
                _ => Description::Other,
            };
            out.push(LockedPackage { name: name.to_string(), version, source, dependency, description });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(Lockfile {
            packages: out,
            dart_sdk: yaml::scalar_string(&y["sdks"]["dart"]),
            flutter_sdk: yaml::scalar_string(&y["sdks"]["flutter"]),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCK: &str = r#"# Generated by pub
packages:
  camera:
    dependency: "direct main"
    description:
      name: camera
      sha256: "26ff41045772153f222ffffecba711a206f670f5834d40ebf5eed3811692f167"
      url: "https://pub.dev"
    source: hosted
    version: "0.11.0+2"
  flutter:
    dependency: "direct main"
    description: flutter
    source: sdk
    version: "0.0.0"
  my_fork:
    dependency: transitive
    description:
      path: "packages/my_fork"
      ref: main
      resolved-ref: "0123456789abcdef0123456789abcdef01234567"
      url: "https://github.com/acme/plugins.git"
    source: git
    version: "1.2.3"
  local_plugin:
    dependency: "direct main"
    description:
      path: "../local_plugin"
      relative: true
    source: path
    version: "0.1.0"
sdks:
  dart: ">=3.9.0 <4.0.0"
  flutter: ">=3.35.0"
"#;

    #[test]
    fn parses_all_sources() {
        let l = Lockfile::parse(LOCK).unwrap();
        assert_eq!(l.packages.len(), 4);
        assert_eq!(l.flutter_sdk.as_deref(), Some(">=3.35.0"));
        let cam = &l.packages[0];
        assert_eq!(cam.name, "camera");
        assert_eq!(cam.version, "0.11.0+2");
        assert_eq!(cam.dependency, DependencyKind::DirectMain);
        let git = l.packages.iter().find(|p| p.name == "my_fork").unwrap();
        assert!(matches!(&git.description, Description::Git { path, .. } if path == "packages/my_fork"));
        let local = l.packages.iter().find(|p| p.name == "local_plugin").unwrap();
        assert_eq!(local.description, Description::Path { path: "../local_plugin".into(), relative: true });
    }

    #[test]
    fn refuses_hostile_names() {
        let bad = "packages:\n  \"../../etc\":\n    source: hosted\n    version: \"1.0.0\"\n";
        assert!(Lockfile::parse(bad).is_err());
        let badv = "packages:\n  x:\n    source: hosted\n    version: \"1.0/../../2\"\n";
        assert!(Lockfile::parse(badv).is_err());
    }

    #[test]
    fn names_and_versions() {
        assert!(is_valid_package_name("flutter_local_notifications"));
        assert!(!is_valid_package_name("Foo"));
        assert!(!is_valid_package_name("1abc"));
        assert!(is_valid_version("1.2.3-dev.1+4"));
        assert!(!is_valid_version("1.2.3 && rm"));
    }
}
