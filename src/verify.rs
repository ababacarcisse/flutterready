//! `ready verify-build`: runs a real Flutter build and explains known failures.
//!
//! The command line is fixed (no shell, no user-supplied arguments), the
//! project must contain a pubspec.yaml, output is bounded, and the build is
//! killed when it exceeds the timeout.

use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const TAIL_LINES: usize = 300;
const MAX_LINE_CHARS: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Android,
    Ios,
}

impl Platform {
    /// `android` (or `apk`) or `ios`.
    pub fn parse(s: &str) -> Option<Platform> {
        match s {
            "android" | "apk" => Some(Platform::Android),
            "ios" => Some(Platform::Ios),
            _ => None,
        }
    }
    /// The fixed `flutter` arguments of the build for this platform.
    pub fn args(self) -> &'static [&'static str] {
        match self {
            Platform::Android => &["build", "apk", "--debug"],
            Platform::Ios => &["build", "ios", "--no-codesign", "--debug"],
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Diagnosis {
    pub rule: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifyResult {
    pub platform: Platform,
    pub command: String,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub duration_secs: u64,
    pub diagnoses: Vec<Diagnosis>,
    /// Last lines of combined stdout/stderr.
    pub tail: Vec<String>,
}

/// Known error lines and the rule that explains them.
const PATTERNS: &[(&str, &str)] = &[
    ("Namespace not specified", "AGP9-NAMESPACE-MISSING"),
    ("org.jetbrains.kotlin.android", "AGP9-KGP-APPLIED"),
    ("kotlin-android", "AGP9-KGP-APPLIED"),
    ("builtInKotlin", "AGP9-KGP-APPLIED"),
    ("Unresolved reference: kotlinOptions", "AGP9-KOTLIN-OPTIONS"),
    ("kotlin-android-extensions", "AGP9-KOTLIN-EXTENSIONS"),
    ("16 KB", "16K-UNALIGNED-SO"),
    ("16KB", "16K-UNALIGNED-SO"),
    ("does not support Swift Package Manager", "SPM-MISSING"),
    ("minimum deployment target", "SPM-MIN-ABOVE-APP"),
    ("ambiguous_import", "MUI-LEGACY-IMPORT"),
];

/// Known error lines of a build log, at most one per rule, in order of appearance.
pub fn diagnose(lines: &[String]) -> Vec<Diagnosis> {
    let mut out: Vec<Diagnosis> = Vec::new();
    for l in lines {
        for (pat, rule) in PATTERNS {
            if l.contains(pat) && !out.iter().any(|d| d.rule == *rule) {
                out.push(Diagnosis { rule: (*rule).into(), line: l.trim().to_string() });
            }
        }
    }
    out
}

fn flutter_command(flutter: Option<&Path>) -> PathBuf {
    if let Some(f) = flutter {
        return f.to_path_buf();
    }
    if let Some(f) = std::env::var_os("FLUTTER_BIN").filter(|v| !v.is_empty()) {
        return PathBuf::from(f);
    }
    PathBuf::from(if cfg!(windows) { "flutter.bat" } else { "flutter" })
}

fn pump(reader: impl Read + Send + 'static, buf: Arc<Mutex<VecDeque<String>>>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut r = BufReader::new(reader);
        let mut raw = Vec::new();
        loop {
            raw.clear();
            match r.read_until(b'\n', &mut raw) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let mut line = String::from_utf8_lossy(&raw).trim_end().to_string();
                    crate::model::truncate_chars(&mut line, MAX_LINE_CHARS);
                    let line = crate::render::sanitize(&line);
                    let mut b = buf.lock().unwrap_or_else(|e| e.into_inner());
                    if b.len() >= TAIL_LINES {
                        b.pop_front();
                    }
                    b.push_back(line);
                }
            }
        }
    })
}

/// Runs the debug build of `project` for `platform` and diagnoses the output.
pub fn verify(project: &Path, platform: Platform, timeout: Duration, flutter: Option<&Path>) -> Result<VerifyResult> {
    let project = dunce::canonicalize(project).with_context(|| format!("cannot open {}", project.display()))?;
    if !project.join("pubspec.yaml").is_file() {
        bail!("{} is not a Flutter project (no pubspec.yaml)", project.display());
    }
    if platform == Platform::Ios && !cfg!(target_os = "macos") {
        bail!("iOS builds need macOS with Xcode");
    }
    let bin = flutter_command(flutter);
    let command = format!("{} {}", bin.display(), platform.args().join(" "));
    let start = Instant::now();
    let mut child = Command::new(&bin)
        .args(platform.args())
        .current_dir(&project)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot run `{command}`: is Flutter installed and on PATH (or set FLUTTER_BIN)?"))?;
    let buf = Arc::new(Mutex::new(VecDeque::new()));
    let t1 = child.stdout.take().map(|s| pump(s, buf.clone()));
    let t2 = child.stderr.take().map(|s| pump(s, buf.clone()));
    let mut timed_out = false;
    let status = loop {
        if let Some(st) = child.try_wait()? {
            break Some(st);
        }
        if start.elapsed() > timeout {
            timed_out = true;
            let _ = child.kill();
            break child.wait().ok();
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    for t in [t1, t2].into_iter().flatten() {
        let _ = t.join();
    }
    let tail: Vec<String> = buf.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect();
    let success = !timed_out && status.is_some_and(|s| s.success());
    Ok(VerifyResult {
        platform,
        command,
        success,
        exit_code: status.and_then(|s| s.code()),
        timed_out,
        duration_secs: start.elapsed().as_secs(),
        diagnoses: if success { vec![] } else { diagnose(&tail) },
        tail,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnoses_known_errors() {
        let lines = vec![
            "A problem occurred configuring project ':old_plugin'.".to_string(),
            "> Namespace not specified. Specify a namespace in the module's build file.".to_string(),
        ];
        let d = diagnose(&lines);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].rule, "AGP9-NAMESPACE-MISSING");
    }

    #[cfg(unix)]
    #[test]
    fn runs_fake_flutter_and_times_out() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("pubspec.yaml"), "name: app\n").unwrap();
        let bin = dir.path().join("fake_flutter");
        std::fs::write(&bin, "#!/bin/sh\necho \"args: $*\"\necho '> Namespace not specified.' >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        let r = verify(dir.path(), Platform::Android, Duration::from_secs(30), Some(&bin)).unwrap();
        assert!(!r.success);
        assert_eq!(r.exit_code, Some(1));
        assert!(r.tail.iter().any(|l| l == "args: build apk --debug"));
        assert_eq!(r.diagnoses[0].rule, "AGP9-NAMESPACE-MISSING");

        let slow = dir.path().join("slow_flutter");
        std::fs::write(&slow, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).unwrap();
        let r = verify(dir.path(), Platform::Android, Duration::from_millis(500), Some(&slow)).unwrap();
        assert!(r.timed_out);
        assert!(!r.success);
    }
}
