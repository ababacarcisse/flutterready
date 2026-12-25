//! The app's Android build tools against the minimums of the Flutter release
//! the plan targets. Flutter 3.50 fails dependency validation below AGP 9.1.1
//! and Gradle 9.3.1, and with AGP 10 or later; a Kotlin Gradle Plugin below
//! 2.4.10 is raised by Gradle and Flutter warns (only a strict constraint fails).
//!
//! Source: docs.flutter.dev/release/breaking-changes/android-build-tool-minimum-versions
//! (read 25 December 2026). The versions only change with a new Flutter
//! release: update the constants, the catalog and the plan step together.

use crate::model::{Evidence, Finding, Migration, ProjectInfo, Status};
use crate::rules::Ver;

/// Flutter release whose minimums these are.
pub const FLUTTER_RELEASE: &str = "3.50";
/// Lowest Android Gradle Plugin Flutter 3.50 accepts.
pub const MIN_AGP: Ver = Ver(9, 1, 1);
/// Lowest Gradle Flutter 3.50 accepts.
pub const MIN_GRADLE: Ver = Ver(9, 3, 1);
/// Lowest Kotlin Gradle Plugin Flutter 3.50 accepts when the app declares one.
pub const MIN_KGP: Ver = Ver(2, 4, 10);
/// Versions of the Flutter 3.50 template: the minimums plus no build warning.
pub const TEMPLATE_AGP: &str = "9.3.1";
pub const TEMPLATE_GRADLE: &str = "9.5.0";
pub const TEMPLATE_KGP: &str = "2.4.20";
/// AGP 9.3 (the template's) needs at least this Gradle.
pub const MIN_GRADLE_FOR_TEMPLATE_AGP: Ver = Ver(9, 5, 0);

const SETTINGS: &str = "android/settings.gradle(.kts)";
const WRAPPER: &str = "android/gradle/wrapper/gradle-wrapper.properties";

fn finding(rule: &str, status: Status, title: String, detail: String, file: &str) -> Finding {
    Finding {
        rule: rule.into(),
        migration: Migration::Agp9,
        status,
        title,
        detail,
        evidence: vec![Evidence::file(file)],
    }
}

/// Findings for the AGP, Gradle and KGP versions read from the app.
pub(super) fn check(info: &ProjectInfo) -> Vec<Finding> {
    let mut out = Vec::new();
    if let Some(v) = info.agp_version.as_deref().and_then(Ver::parse) {
        if v < MIN_AGP {
            out.push(finding(
                "APP-AGP-BELOW-FLUTTER-MIN",
                Status::Blocker,
                format!("AGP {v} is below Flutter {FLUTTER_RELEASE}'s minimum ({MIN_AGP})"),
                format!(
                    "Flutter {FLUTTER_RELEASE} refuses to build the Android app below AGP {MIN_AGP}. Move \
                     com.android.application to {TEMPLATE_AGP} (it needs Gradle {MIN_GRADLE_FOR_TEMPLATE_AGP}+); the Flutter tool keeps android.builtInKotlin=false \
                     until the plugins are ready."
                ),
                SETTINGS,
            ));
        } else if v.0 >= 10 {
            out.push(finding(
                "APP-AGP-10-UNSUPPORTED",
                Status::Blocker,
                format!("AGP {v} is not supported by Flutter {FLUTTER_RELEASE}"),
                format!(
                    "Flutter {FLUTTER_RELEASE} fails validation with AGP 10 or later. Go back to AGP {TEMPLATE_AGP}."
                ),
                SETTINGS,
            ));
        }
    }
    if let Some(v) = info.gradle_version.as_deref().and_then(Ver::parse)
        && v < MIN_GRADLE
    {
        out.push(finding(
            "APP-GRADLE-BELOW-FLUTTER-MIN",
            Status::Blocker,
            format!("Gradle {v} is below Flutter {FLUTTER_RELEASE}'s minimum ({MIN_GRADLE})"),
            format!("Point distributionUrl at gradle-{TEMPLATE_GRADLE}-all.zip."),
            WRAPPER,
        ));
    }
    // Flutter skips the KGP check when built-in Kotlin is on.
    if info.builtin_kotlin != Some(true)
        && let Some(v) = info.kgp_version.as_deref().and_then(Ver::parse)
        && v < MIN_KGP
    {
        out.push(finding(
            "APP-KGP-BELOW-FLUTTER-MIN",
            Status::Warning,
            format!("Kotlin Gradle Plugin {v} is below Flutter {FLUTTER_RELEASE}'s minimum ({MIN_KGP})"),
            format!(
                "Gradle raises it to {MIN_KGP} and Flutter logs a warning; only a strict version constraint below it fails the build. Set \
                 org.jetbrains.kotlin.android to {TEMPLATE_KGP}, or remove it once built-in Kotlin is on."
            ),
            SETTINGS,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(agp: Option<&str>, gradle: Option<&str>, kgp: Option<&str>) -> ProjectInfo {
        ProjectInfo {
            agp_version: agp.map(Into::into),
            gradle_version: gradle.map(Into::into),
            kgp_version: kgp.map(Into::into),
            ..Default::default()
        }
    }

    fn rules(i: &ProjectInfo) -> Vec<String> {
        check(i).into_iter().map(|f| f.rule).collect()
    }

    #[test]
    fn old_tools_are_blockers() {
        let i = info(Some("8.11.1"), Some("8.14"), Some("2.1.0"));
        assert_eq!(
            rules(&i),
            ["APP-AGP-BELOW-FLUTTER-MIN", "APP-GRADLE-BELOW-FLUTTER-MIN", "APP-KGP-BELOW-FLUTTER-MIN"]
        );
        let f = check(&i);
        assert_eq!(f[0].status, Status::Blocker);
        assert_eq!(f[2].status, Status::Warning);
        assert!(f[0].title.contains("8.11.1") && f[0].title.contains("9.1.1"), "{}", f[0].title);
    }

    #[test]
    fn boundaries() {
        assert!(rules(&info(Some("9.1.1"), Some("9.3.1"), Some("2.4.10"))).is_empty());
        assert_eq!(rules(&info(Some("9.1.0"), None, None)), ["APP-AGP-BELOW-FLUTTER-MIN"]);
        assert_eq!(rules(&info(Some("9.0.0-alpha01"), None, None)), ["APP-AGP-BELOW-FLUTTER-MIN"]);
        assert_eq!(rules(&info(Some("10.0.0"), None, None)), ["APP-AGP-10-UNSUPPORTED"]);
        assert_eq!(rules(&info(None, Some("9.3"), None)), ["APP-GRADLE-BELOW-FLUTTER-MIN"]);
    }

    #[test]
    fn kgp_is_not_checked_with_builtin_kotlin() {
        let mut i = info(None, None, Some("2.1.0"));
        i.builtin_kotlin = Some(true);
        assert!(rules(&i).is_empty());
        i.builtin_kotlin = Some(false);
        assert_eq!(rules(&i), ["APP-KGP-BELOW-FLUTTER-MIN"]);
    }

    #[test]
    fn unknown_versions_say_nothing() {
        assert!(rules(&info(None, None, None)).is_empty());
        assert!(rules(&info(Some("$agpVersion"), Some(""), Some("x"))).is_empty());
    }
}
