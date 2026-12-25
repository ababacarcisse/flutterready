//! The first step of the plan: upgrading Flutter itself, or checking its
//! version when it could not be read. It lists what each newer release brings
//! that this project's plan relies on; the package steps are elsewhere.

use super::{Builder, FLUTTER_TARGET};
use crate::model::{Migration, ScanReport};
use crate::rules::Ver;

/// True when the installed version is older than `min`. A pre-release of
/// `min` itself (`3.50.2-0.1.pre`) counts as older.
fn older_than(installed: &str, min: Ver) -> Option<bool> {
    let v = Ver::parse(installed)?;
    let pre = installed.split('+').next().is_some_and(|core| core.contains('-'));
    Some(v < min || (v == min && pre))
}

/// What each Flutter release brings that this project's plan relies on,
/// keeping only the releases newer than `installed` (all of them when unknown).
fn flutter_requirements(r: &ScanReport, installed: Option<&str>) -> Vec<String> {
    let android = r.project.agp_version.is_some()
        || r.app.findings.iter().any(|f| f.migration == Migration::Agp9)
        || r.packages.iter().any(|p| p.native_platforms.iter().any(|x| x == "android"));
    let darwin = r.project.ios_deployment_target.is_some()
        || r.packages.iter().any(|p| p.native_platforms.iter().any(|x| x == "ios" || x == "macos"));
    let (android, darwin) = if android || darwin { (android, darwin) } else { (true, true) };

    let mut by_release: Vec<(Ver, Vec<&str>)> = Vec::new();
    let mut add = |v: Ver, what: &'static str| match by_release.iter_mut().find(|(x, _)| *x == v) {
        Some((_, items)) => items.push(what),
        None => by_release.push((v, vec![what])),
    };
    if android {
        add(Ver(3, 44, 0), "AGP 9 with android.builtInKotlin=false");
    }
    if darwin {
        add(Ver(3, 44, 0), "Swift Package Manager by default");
    }
    if android {
        add(Ver(3, 47, 0), "android.builtInKotlin=true");
    }
    add(Ver(3, 47, 0), "material_ui / cupertino_ui 1.0");
    if android {
        add(Ver(3, 50, 0), "needs AGP 9.1.1+ and Gradle 9.3.1+");
    }
    add(Ver(3, 50, 0), "in-SDK Material/Cupertino deprecated");
    add(
        FLUTTER_TARGET,
        "flutter gen-l10n generates material_ui / cupertino_ui delegates; 3.50.0 and 3.50.1 still use the \
         deprecated ones",
    );
    by_release
        .into_iter()
        .filter(|(v, _)| installed.and_then(|i| older_than(i, *v)).unwrap_or(true))
        .map(|(v, items)| format!("{v} ({})", items.join(", ")))
        .collect()
}

/// Upgrade Flutter when it is older than `FLUTTER_TARGET`, check it when its
/// version is unknown, and add nothing when it is recent enough.
pub(super) fn flutter_step(b: &mut Builder, r: &ScanReport) {
    let installed = r.project.flutter_version.as_deref();
    match installed.map(|v| (v, older_than(v, FLUTTER_TARGET))) {
        Some((v, Some(true))) => b.push_flutter(
            format!("Upgrade Flutter to {FLUTTER_TARGET} or later"),
            vec!["flutter upgrade".into()],
            format!(
                "Flutter {v} is installed. Releases this plan relies on: {}.",
                flutter_requirements(r, installed).join("; ")
            ),
            true,
        ),
        Some((_, Some(false))) => {}
        // Unknown or unreadable version.
        _ => b.push_flutter(
            format!("Check that Flutter is {FLUTTER_TARGET} or later"),
            vec!["flutter --version".into()],
            format!(
                "The installed Flutter version could not be read (run `flutter pub get` so \
                 .dart_tool/package_config.json points at the SDK). Releases this plan relies on: {}.",
                flutter_requirements(r, None).join("; ")
            ),
            false,
        ),
    }
}
