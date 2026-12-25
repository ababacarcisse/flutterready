//! The parts of a package's pubspec.yaml that matter for native code. Fields
//! that do not change how a package builds (assets, fonts, scripts) are ignored.

use crate::yaml;
use anyhow::Result;
use std::collections::BTreeMap;
use yaml_rust2::Yaml;

/// One platform entry under `flutter: plugin: platforms:`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlatformEntry {
    pub plugin_class: Option<String>,
    pub dart_plugin_class: Option<String>,
    pub ffi_plugin: bool,
    pub default_package: Option<String>,
    pub shared_darwin_source: bool,
    pub package: Option<String>,
}

impl PlatformEntry {
    /// True when this package itself ships native code for the platform.
    pub fn has_native_code(&self) -> bool {
        self.plugin_class.is_some() || self.ffi_plugin
    }
}

#[derive(Debug, Clone, Default)]
pub struct Pubspec {
    pub name: String,
    pub version: Option<String>,
    pub sdk_constraint: Option<String>,
    pub flutter_constraint: Option<String>,
    pub dependencies: Vec<String>,
    pub dev_dependencies: Vec<String>,
    pub is_plugin: bool,
    pub platforms: BTreeMap<String, PlatformEntry>,
    /// `flutter: config: enable-swift-package-manager: false` in an app pubspec.
    pub swift_pm_disabled: bool,
    /// `flutter: config: enable-uiscene-migration: false` in an app pubspec.
    pub uiscene_migration_disabled: bool,
    /// Dependencies pinned to one exact version (`pdf: 3.12.0`), sorted by name.
    pub pinned: Vec<(String, String)>,
}

impl Pubspec {
    /// Parses the text of a pubspec.yaml.
    pub fn parse(text: &str) -> Result<Pubspec> {
        let y = yaml::load(text)?;
        let mut p = Pubspec {
            name: yaml::str_of(&y, "name").unwrap_or_default().to_string(),
            version: yaml::scalar_string(&y["version"]),
            sdk_constraint: yaml::scalar_string(&y["environment"]["sdk"]),
            flutter_constraint: yaml::scalar_string(&y["environment"]["flutter"]),
            dependencies: keys(&y["dependencies"]),
            dev_dependencies: keys(&y["dev_dependencies"]),
            pinned: pinned(&y["dependencies"]),
            ..Default::default()
        };
        let flutter = &y["flutter"];
        if let Yaml::Boolean(false) = flutter["config"]["enable-swift-package-manager"] {
            p.swift_pm_disabled = true;
        }
        if let Yaml::Boolean(false) = flutter["config"]["enable-uiscene-migration"] {
            p.uiscene_migration_disabled = true;
        }
        let plugin = &flutter["plugin"];
        if !plugin.is_badvalue() && !plugin.is_null() {
            p.is_plugin = true;
            if let Some(platforms) = plugin["platforms"].as_hash() {
                for (k, v) in platforms {
                    let Some(name) = k.as_str() else { continue };
                    p.platforms.insert(name.to_string(), platform_entry(v));
                }
            } else if !plugin["androidPackage"].is_badvalue() || !plugin["pluginClass"].is_badvalue() {
                // Legacy (pre-1.12) plugin format: native Android and iOS.
                let class = yaml::scalar_string(&plugin["pluginClass"]).unwrap_or_default();
                let entry = PlatformEntry { plugin_class: Some(class), ..Default::default() };
                p.platforms.insert("android".into(), entry.clone());
                p.platforms.insert("ios".into(), entry);
            }
        }
        Ok(p)
    }

    /// True when `name` is listed under `dependencies`.
    pub fn depends_on(&self, name: &str) -> bool {
        self.dependencies.iter().any(|d| d == name)
    }

    /// Platforms for which this package ships native code, sorted.
    pub fn native_platforms(&self) -> Vec<String> {
        self.platforms.iter().filter(|(_, e)| e.has_native_code()).map(|(k, _)| k.clone()).collect()
    }

    /// The plugin entry of `platform`, when it has native code.
    pub fn native(&self, platform: &str) -> Option<&PlatformEntry> {
        self.platforms.get(platform).filter(|e| e.has_native_code())
    }
}

fn keys(y: &Yaml) -> Vec<String> {
    y.as_hash().map(|h| h.keys().filter_map(|k| k.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Dependencies whose constraint is a bare version such as `3.12.0` (or
/// `version: 3.12.0` under a hosted entry): no `^`, range or `any`.
fn pinned(y: &Yaml) -> Vec<(String, String)> {
    let Some(h) = y.as_hash() else { return vec![] };
    let mut out: Vec<(String, String)> = h
        .iter()
        .filter_map(|(k, v)| {
            let name = k.as_str()?;
            let c = yaml::scalar_string(v).or_else(|| yaml::scalar_string(&v["version"]))?;
            let c = c.trim().trim_start_matches('=').trim();
            let exact = !c.is_empty()
                && c.chars().next().is_some_and(|ch| ch.is_ascii_digit())
                && !c.contains([' ', '<', '>', '^'])
                && crate::rules::Ver::parse(c).is_some();
            exact.then(|| (name.to_string(), c.to_string()))
        })
        .collect();
    out.sort();
    out
}

fn platform_entry(v: &Yaml) -> PlatformEntry {
    PlatformEntry {
        plugin_class: yaml::scalar_string(&v["pluginClass"]).filter(|s| !s.is_empty() && s != "none"),
        dart_plugin_class: yaml::scalar_string(&v["dartPluginClass"]),
        ffi_plugin: yaml::is_true(&v["ffiPlugin"]),
        default_package: yaml::scalar_string(&v["default_package"]),
        shared_darwin_source: yaml::is_true(&v["sharedDarwinSource"]),
        package: yaml::scalar_string(&v["package"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_exact_pins() {
        let p = Pubspec::parse(
            "name: app\ndependencies:\n  pdf: 3.12.0\n  image: '4.10.2'\n  intl: ^0.20.2\n  path: '>=1.0.0 <2.0.0'\n  \
             crypto: any\n  http:\n    hosted: https://pub.dev\n    version: 1.2.0\n  flutter:\n    sdk: flutter\n",
        )
        .unwrap();
        assert_eq!(
            p.pinned,
            vec![("http".into(), "1.2.0".into()), ("image".into(), "4.10.2".into()), ("pdf".into(), "3.12.0".into())]
        );
    }

    #[test]
    fn federated_app_facing_plugin_has_no_native_code() {
        let p = Pubspec::parse(
            r#"
name: url_launcher
version: 6.3.2
environment:
  sdk: ^3.6.0
  flutter: ">=3.27.0"
flutter:
  plugin:
    platforms:
      android:
        default_package: url_launcher_android
      ios:
        default_package: url_launcher_ios
dependencies:
  flutter:
    sdk: flutter
  url_launcher_android: ^6.3.0
"#,
        )
        .unwrap();
        assert!(p.is_plugin);
        assert!(p.native_platforms().is_empty());
        assert_eq!(p.flutter_constraint.as_deref(), Some(">=3.27.0"));
        assert!(p.depends_on("url_launcher_android"));
    }

    #[test]
    fn implementation_plugin() {
        let p = Pubspec::parse(
            "name: x_android\nflutter:\n  plugin:\n    implements: x\n    platforms:\n      android:\n        package: io.x\n        pluginClass: XPlugin\n        dartPluginClass: XAndroid\n",
        )
        .unwrap();
        assert_eq!(p.native_platforms(), vec!["android"]);
        assert_eq!(p.native("android").unwrap().package.as_deref(), Some("io.x"));
    }

    #[test]
    fn dart_only_and_ffi() {
        let p = Pubspec::parse(
            "name: y\nflutter:\n  plugin:\n    platforms:\n      windows:\n        dartPluginClass: Y\n      linux:\n        ffiPlugin: true\n      ios:\n        pluginClass: none\n",
        )
        .unwrap();
        assert_eq!(p.native_platforms(), vec!["linux"]);
    }

    #[test]
    fn legacy_format() {
        let p =
            Pubspec::parse("name: old\nflutter:\n  plugin:\n    androidPackage: com.old\n    pluginClass: OldPlugin\n")
                .unwrap();
        assert_eq!(p.native_platforms(), vec!["android", "ios"]);
    }

    #[test]
    fn spm_switch_in_app_pubspec() {
        let p = Pubspec::parse("name: app\nflutter:\n  config:\n    enable-swift-package-manager: false\n").unwrap();
        assert!(p.swift_pm_disabled);
        assert!(!p.uiscene_migration_disabled);
        assert!(!p.is_plugin);
        let p = Pubspec::parse("name: app\nflutter:\n  config:\n    enable-uiscene-migration: false\n").unwrap();
        assert!(p.uiscene_migration_disabled);
    }
}
