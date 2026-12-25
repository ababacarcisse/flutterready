//! The upgrade step: every package whose newer version fixes at least one
//! migration, in one step before the migrations so no package is listed twice.
//! Packages with no fixing version are left to the migration steps.

use super::{Builder, count_packages};
use crate::model::{DependencyKind, Migration, PackageReport, PackageUpgrade, PlanStep, ScanReport, Status, StepKind};

/// Migrations where the package is not ready: warnings and blockers.
fn open_migrations(p: &PackageReport) -> Vec<Migration> {
    Migration::ALL.into_iter().filter(|&m| p.status(m) >= Status::Warning).collect()
}

/// Every package whose newer version makes at least one migration ready.
pub fn upgrades(r: &ScanReport) -> Vec<PackageUpgrade> {
    r.packages
        .iter()
        .filter(|p| p.error.is_none())
        .filter_map(|p| {
            let l = p.latest.as_ref().filter(|l| l.version != p.version)?;
            let open = open_migrations(p);
            let (fixes, still_open): (Vec<Migration>, Vec<Migration>) =
                open.into_iter().partition(|&m| l.status(m) <= Status::Ready);
            if fixes.is_empty() {
                return None;
            }
            Some(PackageUpgrade {
                package: p.name.clone(),
                from: p.version.clone(),
                to: l.version.clone(),
                direct: matches!(
                    p.dependency,
                    DependencyKind::DirectMain | DependencyKind::DirectDev | DependencyKind::DirectOverridden
                ),
                fixes,
                still_open,
                via: p.via.clone(),
            })
        })
        .collect()
}

/// One step that upgrades every package whose newer version fixes something,
/// before the migrations, so that no package is listed twice.
pub(super) fn upgrade_step(b: &mut Builder, r: &ScanReport) {
    let ups = upgrades(r);
    if ups.is_empty() {
        return;
    }
    let direct: Vec<&str> = ups.iter().filter(|u| u.direct).map(|u| u.package.as_str()).collect();
    let transitive: Vec<&str> = ups.iter().filter(|u| !u.direct).map(|u| u.package.as_str()).collect();
    let mut commands = Vec::new();
    if !direct.is_empty() {
        // The dry run changes nothing; without it, a failed resolution can
        // still leave pubspec.yaml rewritten.
        commands.push(format!("flutter pub upgrade --major-versions --dry-run {}", direct.join(" ")));
        commands.push(format!("flutter pub upgrade --major-versions {}", direct.join(" ")));
    }
    if !transitive.is_empty() {
        commands.push(format!("flutter pub upgrade {}", transitive.join(" ")));
    }
    // Each package and what it fixes is in `upgrades`; the detail is advice.
    let mut detail = String::new();
    if ups.iter().any(|u| u.direct) {
        detail.push_str("A new major version can change APIs: read the changelogs and run your tests.");
    }
    let pins = &r.project.pinned_dependencies;
    let pinned_upgrades: Vec<&str> = direct.iter().copied().filter(|d| pins.contains_key(*d)).collect();
    let other_pins: Vec<String> =
        pins.iter().filter(|(n, _)| !direct.contains(&n.as_str())).map(|(n, v)| format!("{n}: {v}")).collect();
    if !direct.is_empty() && !other_pins.is_empty() {
        detail.push_str(&format!(
            " Run the dry run first: pubspec.yaml pins {}, and if pub says one of them blocks the upgrade, add \
             it to both commands.",
            other_pins.join(", ")
        ));
    } else if !direct.is_empty() {
        detail.push_str(" Run the dry run first: it changes nothing and names any constraint that blocks the upgrade.");
    }
    if !pinned_upgrades.is_empty() {
        detail.push_str(&format!(
            " --major-versions replaces the exact pins of {} with ^ constraints.",
            pinned_upgrades.join(", ")
        ));
    }
    if !transitive.is_empty() {
        if !detail.is_empty() {
            detail.push(' ');
        }
        detail.push_str(
            "A transitive package only moves within its parent's constraint: if `flutter pub upgrade` does not \
             reach the version, upgrade the direct dependency it comes through.",
        );
    }
    let blocking = ups.iter().any(|u| {
        r.packages
            .iter()
            .find(|p| p.name == u.package)
            .is_some_and(|p| u.fixes.iter().any(|&m| p.status(m) == Status::Blocker))
    });
    let packages = ups.iter().map(|u| u.package.clone()).collect();
    b.push_step(PlanStep {
        order: 0,
        kind: StepKind::Upgrade,
        migration: None,
        title: format!("Upgrade {} to versions that fix their findings", count_packages(ups.len())),
        packages,
        commands,
        detail,
        blocking,
        upgrades: ups,
    });
}
