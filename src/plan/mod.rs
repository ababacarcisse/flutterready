//! Turns a scan into an ordered migration plan. It reads only the report: no
//! file, network or Flutter call happens here.
//!
//! Order: Flutter itself first (every migration needs a recent SDK), then
//! package upgrades, then the Android build tools Flutter 3.50 requires (no
//! Android build works before them), then 16 KB pages (Google Play blocks
//! updates from 1 February 2027), AGP 9 / built-in Kotlin, Swift Package
//! Manager, the UIScene lifecycle (Xcode 27), and material_ui.
//!
//! Flutter versions quoted here come from docs.flutter.dev: AGP 9 is supported
//! from 3.44 with android.builtInKotlin=false, built-in Kotlin needs 3.47,
//! Swift Package Manager is the default from 3.44, material_ui / cupertino_ui
//! 1.0 are published from 3.47, the in-SDK libraries are deprecated in 3.50,
//! and `flutter gen-l10n` generates material_ui / cupertino_ui delegates from
//! 3.50.2.
//!
//! `flutter.rs` writes the Flutter step, `upgrade.rs` the package upgrade
//! step and `migrations.rs` one group of steps per migration; this file holds
//! the step builder and the order.

mod flutter;
mod migrations;
mod upgrade;

pub use upgrade::upgrades;

use crate::model::{Migration, PlanStep, ScanReport, StepKind};
use crate::rules::Ver;

/// The Flutter version every step of the plan can rely on.
pub const FLUTTER_TARGET: Ver = Ver(3, 50, 2);

/// Collects the steps and numbers them in the order they are added.
struct Builder {
    steps: Vec<PlanStep>,
}

impl Builder {
    fn push(
        &mut self,
        migration: Migration,
        title: String,
        packages: Vec<String>,
        commands: Vec<String>,
        detail: String,
        blocking: bool,
    ) {
        self.push_step(PlanStep {
            order: 0,
            kind: StepKind::Migration,
            migration: Some(migration),
            title,
            packages,
            commands,
            detail,
            blocking,
            upgrades: vec![],
        });
    }

    /// Upgrading Flutter itself.
    fn push_flutter(&mut self, title: String, commands: Vec<String>, detail: String, blocking: bool) {
        self.push_step(PlanStep {
            order: 0,
            kind: StepKind::Flutter,
            migration: None,
            title,
            packages: vec![],
            commands,
            detail,
            blocking,
            upgrades: vec![],
        });
    }

    fn push_step(&mut self, mut step: PlanStep) {
        step.order = self.steps.len() + 1;
        self.steps.push(step);
    }
}

/// `1 package`, `3 packages`.
fn count_packages(n: usize) -> String {
    if n == 1 { "1 package".into() } else { format!("{n} packages") }
}

/// Builds the ordered, numbered plan for a scan report.
pub fn build(r: &ScanReport) -> Vec<PlanStep> {
    let mut b = Builder { steps: vec![] };
    // Flutter itself, then the packages that a newer version fixes, then the
    // Android build tools, then one migration at a time.
    flutter::flutter_step(&mut b, r);
    upgrade::upgrade_step(&mut b, r);
    migrations::android_tools_step(&mut b, r);
    migrations::page_size_steps(&mut b, r);
    migrations::agp9_steps(&mut b, r);
    migrations::swiftpm_steps(&mut b, r);
    migrations::uiscene_steps(&mut b, r);
    migrations::material_ui_steps(&mut b, r);
    b.steps
}

#[cfg(test)]
mod tests;
