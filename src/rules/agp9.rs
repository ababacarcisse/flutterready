//! AGP 9 and built-in Kotlin: reads a plugin's Android Gradle script. It does
//! not run Gradle, so it only sees what the script itself says.
//!
//! Source: docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin
//! (and its for-plugin-authors page). A plugin that applies the Kotlin Gradle
//! Plugin (`kotlin-android` / `org.jetbrains.kotlin.android`) builds on AGP 9
//! only while `android.builtInKotlin=false` (Flutter 3.44+), and fails once the
//! app turns built-in Kotlin on (Flutter 3.47+). Flutter plans to drop KGP
//! support. A missing `namespace` already fails on AGP 8+.

use super::android_build_file;
use crate::files::PackageFiles;
use crate::gradle::{Script, is_word_boundary};
use crate::model::{Evidence, Finding, Migration, Status};
use crate::pubspec::Pubspec;

const KGP_IDS: &[&str] = &[
    "'kotlin-android'",
    "\"kotlin-android\"",
    "'org.jetbrains.kotlin.android'",
    "\"org.jetbrains.kotlin.android\"",
    "kotlin(\"android\")",
    "libs.plugins.kotlin.android",
];
const EXTENSIONS_IDS: &[&str] = &[
    "'kotlin-android-extensions'",
    "\"kotlin-android-extensions\"",
    "'org.jetbrains.kotlin.android.extensions'",
    "\"org.jetbrains.kotlin.android.extensions\"",
];
const OLD_VARIANT_API: &[&str] = &["libraryVariants", "applicationVariants", "variantFilter", "registerTransform"];

fn finding(rule: &str, status: Status, title: &str, detail: String, evidence: Vec<Evidence>) -> Finding {
    Finding { rule: rule.into(), migration: Migration::Agp9, status, title: title.into(), detail, evidence }
}

/// Offsets where the Kotlin Gradle Plugin is applied: (unconditional, conditional).
pub fn kgp_applications(script: &Script) -> (Vec<usize>, Vec<usize>) {
    applications(script, KGP_IDS).into_iter().partition(|&o| !script.is_conditional(o))
}

/// Occurrences that apply a plugin (not `withPlugin("...")` or `hasPlugin`).
fn applications(script: &Script, ids: &[&str]) -> Vec<usize> {
    let mut out = Vec::new();
    for id in ids {
        for off in script.find_all(id) {
            let line = script.line_text(off);
            let lit = id.trim_matches(|c| c == '\'' || c == '"');
            let before = line.split(lit).next().unwrap_or("");
            if ["withPlugin", "hasPlugin", "findPlugin", "withId"].iter().any(|w| before.contains(w)) {
                continue;
            }
            out.push(off);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// AGP 9 findings of a package with Android code, from its android/build.gradle(.kts).
pub fn check(files: &dyn PackageFiles, pubspec: &Pubspec) -> Vec<Finding> {
    if pubspec.native("android").is_none() {
        return vec![];
    }
    let Some((path, text)) = android_build_file(files) else {
        return vec![finding(
            "AGP9-NO-GRADLE",
            Status::Unknown,
            "No android/build.gradle(.kts) found",
            "The package declares native Android code but ships no Gradle file the tool could read.".into(),
            vec![],
        )];
    };
    check_script(files, path, &text)
}

/// AGP 9 findings of one Gradle script; `files` tells whether android/ has Kotlin sources.
pub fn check_script(files: &dyn PackageFiles, path: &str, text: &str) -> Vec<Finding> {
    let script = Script::parse(text);
    let ev = |off: usize| Evidence::at(path, script.line_of(off), script.line_text(off));
    let mut out = Vec::new();

    // Kotlin Gradle Plugin.
    let kgp = applications(&script, KGP_IDS);
    let (cond, uncond): (Vec<usize>, Vec<usize>) = kgp.iter().partition(|&&o| script.is_conditional(o));
    let kotlin_options: Vec<usize> = script
        .find_all("kotlinOptions")
        .into_iter()
        .filter(|&o| is_word_boundary(&script.code, o, "kotlinOptions".len()))
        .collect();
    if !uncond.is_empty() {
        let mut evidence: Vec<Evidence> = uncond.iter().map(|&o| ev(o)).collect();
        evidence.extend(kotlin_options.iter().take(2).map(|&o| ev(o)));
        out.push(finding(
            "AGP9-KGP-APPLIED",
            Status::Blocker,
            "Applies the Kotlin Gradle Plugin (kotlin-android)",
            "Builds on AGP 9 only with android.builtInKotlin=false (Flutter 3.44+). The app cannot turn on \
             built-in Kotlin (Flutter 3.47+) until this plugin removes kotlin-android and moves \
             kotlinOptions to kotlin { compilerOptions { ... } }. Flutter plans to drop KGP support."
                .into(),
            evidence,
        ));
    } else if !cond.is_empty() && script.code.contains("builtInKotlin") {
        out.push(finding(
            "AGP9-KGP-GUARDED",
            Status::Ready,
            "Applies kotlin-android only when built-in Kotlin is off",
            "The official dual setup: KGP on AGP 8 or with android.builtInKotlin=false, built-in Kotlin otherwise."
                .into(),
            cond.iter().map(|&o| ev(o)).collect(),
        ));
    } else if !cond.is_empty() {
        out.push(finding(
            "AGP9-KGP-CONDITIONAL",
            Status::Warning,
            "Applies kotlin-android only under a condition",
            "The condition does not look at android.builtInKotlin. If it only checks the AGP version, Kotlin \
             sources may not compile on AGP 9 with android.builtInKotlin=false (Flutter's setting during the \
             migration). Confirm with a real build."
                .into(),
            cond.iter().map(|&o| ev(o)).collect(),
        ));
    } else if let Some(&o) = kotlin_options.iter().find(|&&o| !script.is_conditional(o)) {
        out.push(finding(
            "AGP9-KOTLIN-OPTIONS",
            Status::Blocker,
            "Uses android.kotlinOptions without applying KGP",
            "kotlinOptions belongs to the Kotlin Gradle Plugin and is not available with built-in Kotlin. \
             Use kotlin { compilerOptions { jvmTarget = JvmTarget.JVM_17 } }."
                .into(),
            vec![ev(o)],
        ));
    }

    let ext = applications(&script, EXTENSIONS_IDS);
    if !ext.is_empty() {
        out.push(finding(
            "AGP9-KOTLIN-EXTENSIONS",
            Status::Blocker,
            "Applies kotlin-android-extensions (removed from Kotlin)",
            "The Kotlin Android Extensions plugin was removed from Kotlin 1.8 and cannot build on current AGP. \
             The plugin needs a release that drops it (use View Binding or kotlin-parcelize)."
                .into(),
            ext.iter().map(|&o| ev(o)).collect(),
        ));
    }

    // namespace is mandatory since AGP 8.
    match script.find_setting("namespace") {
        Some(_) => {}
        None => out.push(finding(
            "AGP9-NAMESPACE-MISSING",
            Status::Blocker,
            "No namespace in android { }",
            "AGP 8 and later require android.namespace. Without it the build fails with \
             \"Namespace not specified\". Upgrade the plugin or patch it with a fork."
                .into(),
            vec![Evidence::file(path)],
        )),
    }

    for word in OLD_VARIANT_API {
        if let Some(off) = script.find_all(word).into_iter().find(|&o| is_word_boundary(&script.code, o, word.len())) {
            out.push(finding(
                "AGP9-OLD-VARIANT-API",
                Status::Warning,
                "Uses the legacy variant API",
                format!(
                    "`{word}` belongs to the old AGP DSL. AGP 9 only keeps it while android.newDsl=false, \
                     which Flutter sets for now; it will stop working when that flag goes away."
                ),
                vec![ev(off)],
            ));
            break;
        }
    }

    if !out.iter().any(|f| f.status > Status::Ready || f.rule == "AGP9-KGP-GUARDED") {
        let has_kotlin_sources = files.under("android/").any(|p| p.ends_with(".kt"));
        let detail = if kgp.is_empty() && has_kotlin_sources {
            "Kotlin sources without the Kotlin Gradle Plugin: already on built-in Kotlin (AGP 9+)."
        } else if kgp.is_empty() {
            "No Kotlin Gradle Plugin applied, so built-in Kotlin needs no change here."
        } else {
            "Kotlin Gradle Plugin handled conditionally."
        };
        out.push(finding("AGP9-READY", Status::Ready, "Ready for AGP 9 and built-in Kotlin", detail.into(), vec![]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::MemFiles;
    use std::collections::BTreeMap;

    fn files(entries: &[(&str, &str)]) -> MemFiles {
        MemFiles::from_map(
            entries.iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect::<BTreeMap<_, _>>(),
        )
    }

    fn rules(gradle: &str) -> Vec<String> {
        let f = files(&[("android/build.gradle", gradle), ("android/src/main/kotlin/A.kt", "class A")]);
        check_script(&f, "android/build.gradle", gradle).into_iter().map(|f| f.rule).collect()
    }

    #[test]
    fn legacy_groovy_plugin_is_blocked() {
        let g = r#"
group 'io.flutter.plugins.camera'
buildscript {
    ext.kotlin_version = '1.9.10'
    dependencies { classpath "org.jetbrains.kotlin:kotlin-gradle-plugin:$kotlin_version" }
}
apply plugin: 'com.android.library'
apply plugin: 'kotlin-android'
android {
    namespace 'io.flutter.plugins.camera'
    compileSdk 34
    kotlinOptions { jvmTarget = '17' }
}
"#;
        assert_eq!(rules(g), vec!["AGP9-KGP-APPLIED"]);
    }

    #[test]
    fn migrated_kts_plugin_is_ready() {
        let g = r#"
plugins {
    id("com.android.library")
}
android {
    namespace = "dev.fluttercommunity.plus.share"
    compileSdk = 36
}
kotlin {
    compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 }
}
// apply plugin: 'kotlin-android'  (removed)
"#;
        assert_eq!(rules(g), vec!["AGP9-READY"]);
    }

    #[test]
    fn conditional_and_missing_namespace() {
        let g = r#"
apply plugin: 'com.android.library'
def agpMajor = com.android.Version.ANDROID_GRADLE_PLUGIN_VERSION.split('\\.')[0].toInteger()
if (agpMajor < 9) {
    apply plugin: 'kotlin-android'
}
android {
    compileSdkVersion 33
}
"#;
        assert_eq!(rules(g), vec!["AGP9-KGP-CONDITIONAL", "AGP9-NAMESPACE-MISSING"]);
    }

    #[test]
    fn guarded_by_builtin_kotlin_is_ready() {
        let g = r#"
plugins { id("com.android.library") }
val agpMajor = com.android.Version.ANDROID_GRADLE_PLUGIN_VERSION.substringBefore('.').toInt()
val builtInKotlinEnabled = agpMajor >= 9 && (providers.gradleProperty("android.builtInKotlin").orNull?.toBoolean() ?: true)
if (!builtInKotlinEnabled) {
    apply(plugin = "org.jetbrains.kotlin.android")
}
android { namespace = "dev.fluttercommunity.plus.share" }
"#;
        assert_eq!(rules(g), vec!["AGP9-KGP-GUARDED"]);
    }

    #[test]
    fn has_property_namespace_counts() {
        let g = "apply plugin: 'com.android.library'\nandroid {\n  if (project.android.hasProperty(\"namespace\")) {\n    namespace 'com.x'\n  }\n}\n";
        assert_eq!(rules(g), vec!["AGP9-READY"]);
    }

    #[test]
    fn extensions_and_old_dsl() {
        let g = "apply plugin: 'kotlin-android-extensions'\nandroid { namespace 'a'\n libraryVariants.all { v -> } }\n";
        assert_eq!(rules(g), vec!["AGP9-KOTLIN-EXTENSIONS", "AGP9-OLD-VARIANT-API"]);
    }

    #[test]
    fn with_plugin_is_not_an_application() {
        let g = "android { namespace 'a' }\nplugins.withId('kotlin-android') { }\n";
        assert_eq!(rules(g), vec!["AGP9-READY"]);
    }

    #[test]
    fn kotlin_options_without_kgp() {
        let g = "android { namespace 'a'\n kotlinOptions { jvmTarget = '17' } }\n";
        assert_eq!(rules(g), vec!["AGP9-KOTLIN-OPTIONS"]);
    }
}
