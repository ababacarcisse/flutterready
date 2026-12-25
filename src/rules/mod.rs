//! Detection rules. Each rule reads a package's files through `PackageFiles`
//! and returns findings; no rule touches the network or the disk directly.

pub mod agp9;
pub mod catalog;
pub mod material;
pub mod pagesize;
pub mod swiftpm;
pub mod uiscene;

use crate::files::PackageFiles;
use crate::model::Finding;
use crate::pubspec::Pubspec;

/// A dotted version such as `13.0` or `8.5.1`, compared numerically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ver(pub u32, pub u32, pub u32);

impl Ver {
    /// Parses `x`, `x.y` or `x.y.z`, ignoring quotes and any `-pre` or `+build` suffix.
    pub fn parse(s: &str) -> Option<Ver> {
        let s = s.trim().trim_matches(|c| c == '"' || c == '\'');
        let core = s.split(['-', '+']).next()?;
        let mut it = core.split('.');
        let a = it.next()?.trim().parse().ok()?;
        let b = it.next().map(|x| x.trim().parse().ok()).unwrap_or(Some(0))?;
        let c = it.next().map(|x| x.trim().parse().ok()).unwrap_or(Some(0))?;
        Some(Ver(a, b, c))
    }
}

impl std::fmt::Display for Ver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.2 == 0 { write!(f, "{}.{}", self.0, self.1) } else { write!(f, "{}.{}.{}", self.0, self.1, self.2) }
    }
}

/// Facts about the consuming app that some rules compare against.
#[derive(Debug, Clone, Default)]
pub struct RuleContext {
    pub ios_deployment_target: Option<Ver>,
    pub macos_deployment_target: Option<Ver>,
}

/// Evidence items kept per finding: enough to locate the problem, short
/// enough to read. Counts beyond that go in the title or the detail.
pub const MAX_EVIDENCE: usize = 3;

/// Caps the evidence of every finding at [`MAX_EVIDENCE`].
pub fn cap_evidence(findings: &mut [Finding]) {
    for f in findings {
        f.evidence.truncate(MAX_EVIDENCE);
    }
}

/// Runs every rule on one package.
pub fn analyze(files: &dyn PackageFiles, pubspec: &Pubspec, ctx: &RuleContext) -> Vec<Finding> {
    let mut out = Vec::new();
    out.extend(pagesize::check(files, pubspec));
    out.extend(agp9::check(files, pubspec));
    out.extend(swiftpm::check(files, pubspec, ctx));
    out.extend(uiscene::check(files, pubspec));
    out.extend(material::check(files, pubspec));
    cap_evidence(&mut out);
    out
}

/// The Android Gradle build file of a package, if any.
pub fn android_build_file(files: &dyn PackageFiles) -> Option<(&'static str, String)> {
    for p in ["android/build.gradle.kts", "android/build.gradle"] {
        if let Some(t) = files.read_text(p) {
            return Some((p, t));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::Ver;

    #[test]
    fn versions() {
        assert_eq!(Ver::parse("13.0"), Some(Ver(13, 0, 0)));
        assert_eq!(Ver::parse("8.5.1"), Some(Ver(8, 5, 1)));
        assert_eq!(Ver::parse("9.0.0-alpha01"), Some(Ver(9, 0, 0)));
        assert_eq!(Ver::parse("'12'"), Some(Ver(12, 0, 0)));
        assert!(Ver::parse("abc").is_none());
        assert!(Ver::parse("15.0") > Ver::parse("13.4"));
    }
}
