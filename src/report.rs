//! Feedback reports: `ready report` and the MCP tool `ready_report` turn a
//! wrong result, a crash, a missing rule or a suggestion into a GitHub issue
//! that the user reviews and submits. Pure functions, no I/O: nothing is ever
//! sent from here. The report holds only the versions, the OS, the rule id,
//! the package and the text given, after a redaction pass.

use crate::lockfile::check_package_name;
use crate::rules::catalog;
use anyhow::{Result, bail};
use serde::Serialize;

/// The project's GitHub repository.
pub const REPO_URL: &str = "https://github.com/ababacarcisse/flutterready";

/// Longest summary, in characters. It is also the start of the issue title.
pub const MAX_SUMMARY: usize = 120;
/// Longest details text, in characters.
pub const MAX_DETAILS: usize = 2000;
/// Longest expected or actual text, in characters.
pub const MAX_EXPECTED_ACTUAL: usize = 500;
/// Longest pre-filled URL. Browsers and GitHub accept about 8 KB.
pub const MAX_URL: usize = 7000;

/// What replaces a piece of text that looks private.
pub const REMOVED: &str = "[removed]";

/// What the report is about.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A crash, an error or invalid output.
    Bug,
    /// A status that is wrong: the package is fine.
    FalsePositive,
    /// A real problem that FlutterReady did not report.
    Missed,
    /// An idea: a rule, a plugin layout, an option.
    Suggestion,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Bug, Kind::FalsePositive, Kind::Missed, Kind::Suggestion];

    /// The id used on the command line, in JSON and in the issue.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Bug => "bug",
            Kind::FalsePositive => "false-positive",
            Kind::Missed => "missed",
            Kind::Suggestion => "suggestion",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == s.trim())
    }

    /// Start of the issue title.
    pub fn title(self) -> &'static str {
        match self {
            Kind::Bug => "Bug",
            Kind::FalsePositive => "False positive",
            Kind::Missed => "Missed problem",
            Kind::Suggestion => "Suggestion",
        }
    }

    /// The issue form the URL opens.
    pub fn form(self) -> &'static str {
        match self {
            Kind::Suggestion => "agent-suggestion.yml",
            _ => "agent-bug.yml",
        }
    }

    /// Labels of the issue, the same as the form's.
    pub fn labels(self) -> [&'static str; 2] {
        match self {
            Kind::Suggestion => ["agent-report", "enhancement"],
            _ => ["agent-report", "bug"],
        }
    }
}

/// Who wrote the report.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reporter {
    Agent,
    #[default]
    Person,
}

impl Reporter {
    pub fn parse(s: &str) -> Option<Reporter> {
        match s.trim() {
            "agent" => Some(Reporter::Agent),
            "person" => Some(Reporter::Person),
            _ => None,
        }
    }

    fn text(self) -> &'static str {
        match self {
            Reporter::Agent => "an AI agent",
            Reporter::Person => "a person",
        }
    }
}

/// What the person or the agent gives.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub kind: Option<Kind>,
    pub rule: Option<String>,
    pub package: Option<String>,
    pub package_version: Option<String>,
    pub summary: String,
    pub details: Option<String>,
    pub expected: Option<String>,
    pub actual: Option<String>,
    pub by: Reporter,
}

/// Where the report comes from. Filled from the build in [`Env::current`];
/// tests give fixed values.
#[derive(Clone, Debug)]
pub struct Env {
    pub tool_version: String,
    pub rules_version: String,
    pub os: String,
}

impl Env {
    /// This build of FlutterReady on this machine: versions, OS and CPU
    /// architecture, nothing else.
    pub fn current() -> Env {
        Env {
            tool_version: crate::TOOL_VERSION.to_string(),
            rules_version: crate::RULES_VERSION.to_string(),
            os: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        }
    }
}

/// The issue, ready to review. Nothing has been sent.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub title: String,
    pub labels: Vec<String>,
    /// The issue form the URL opens, in `.github/ISSUE_TEMPLATE/`.
    pub form: String,
    /// The whole report as Markdown, to paste when the URL cannot fill the form.
    pub body: String,
    /// Opens GitHub's new-issue page with the form filled in. Opening it sends nothing.
    pub url: String,
    /// False when the long fields (details, expected, actual) were left out
    /// of the URL to keep it short: paste them from `body`.
    pub url_complete: bool,
    /// Existing issues about the same rule or package.
    pub search_url: String,
    /// What the redaction pass took out or changed, field by field. The
    /// removed text itself is never repeated.
    pub removed: Vec<String>,
}

/// The issue form fields, in order: their id (the URL parameter that fills
/// them) and their label (the heading in the body). The YAML forms use the
/// same ids and labels; a test checks it.
pub const FIELDS: [(&str, &str); 12] = [
    ("version", "FlutterReady version"),
    ("rules-version", "Rules version"),
    ("os", "OS and architecture"),
    ("kind", "Kind"),
    ("rule", "Rule id"),
    ("package", "Package"),
    ("package-version", "Package version"),
    ("summary", "Summary"),
    ("details", "Details"),
    ("expected", "Expected result"),
    ("actual", "Actual result"),
    ("reported-by", "Reported by"),
];

/// Fields left out of the URL when it would be too long.
const LONG_FIELDS: [&str; 3] = ["details", "expected", "actual"];

/// Checks a pub package version: `MAJOR.MINOR.PATCH`, then an optional
/// `-prerelease` and `+build` made of dot-separated letters, digits and `-`,
/// at most 40 characters.
pub fn check_version(v: &str) -> Result<()> {
    let ok = || -> bool {
        if v.is_empty() || v.len() > 40 {
            return false;
        }
        let (rest, build) = match v.split_once('+') {
            Some((r, b)) => (r, Some(b)),
            None => (v, None),
        };
        let (core, pre) = match rest.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (rest, None),
        };
        let numbers: Vec<&str> = core.split('.').collect();
        let core_ok =
            numbers.len() == 3 && numbers.iter().all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let ident_ok =
            |s: &str| s.split('.').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
        core_ok && pre.is_none_or(ident_ok) && build.is_none_or(ident_ok)
    };
    if !ok() {
        bail!("{v:?} is not a pub package version: use MAJOR.MINOR.PATCH, for example 0.5.1 or 2.0.0-dev.1+3");
    }
    Ok(())
}

/// Percent-encodes a URL query value: everything but `A-Z a-z 0-9 - . _ ~`.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Why a word was taken out.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Private {
    Path,
    Email,
    Url,
    Token,
    Secret,
}

impl Private {
    fn what(self) -> &'static str {
        match self {
            Private::Path => "an absolute path",
            Private::Email => "an email address",
            Private::Url => "a URL with credentials or a query string",
            Private::Token => "a token or key",
            Private::Secret => "a secret variable",
        }
    }
}

/// Start of a home or system folder, anywhere in a word.
const PATH_MARKERS: &[&str] = &[
    "/Users/",
    "/home/",
    "/root/",
    "/private/",
    "/Volumes/",
    "/mnt/",
    "/var/",
    "/tmp/",
    "/opt/",
    "/etc/",
    "$HOME",
    "%USERPROFILE%",
    "${HOME}",
];

/// Prefixes of well-known API tokens.
const TOKEN_PREFIXES: &[&str] = &[
    "ghp_",
    "gho_",
    "ghu_",
    "ghs_",
    "ghr_",
    "github_pat_",
    "glpat-",
    "sk-",
    "sk_live_",
    "sk_test_",
    "rk_live_",
    "xoxb-",
    "xoxp-",
    "xoxa-",
    "xoxs-",
    "AIza",
    "ya29.",
    "npm_",
    "pypi-",
    "hf_",
];

fn looks_like_path(w: &str) -> bool {
    if PATH_MARKERS.iter().any(|m| w.contains(m)) || w.starts_with("\\\\") {
        return true;
    }
    let b = w.as_bytes();
    (0..b.len()).any(|i| {
        let boundary = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        // ~/ or ~\ : a home folder.
        if b[i] == b'~' && boundary && matches!(b.get(i + 1), Some(b'/' | b'\\')) {
            return true;
        }
        // C:\ or C:/ (but not https://).
        b[i].is_ascii_alphabetic()
            && boundary
            && b.get(i + 1) == Some(&b':')
            && match b.get(i + 2) {
                Some(b'\\') => true,
                Some(b'/') => b.get(i + 3) != Some(&b'/'),
                _ => false,
            }
    })
}

fn looks_like_email(w: &str) -> bool {
    let Some((local, domain)) = w.rsplit_once('@') else { return false };
    let local = local.rsplit(|c: char| !(c.is_ascii_alphanumeric() || "._%+-".contains(c))).next().unwrap_or("");
    let Some((host, tld)) = domain.rsplit_once('.') else { return false };
    let tld: String = tld.chars().take_while(char::is_ascii_alphabetic).collect();
    !local.is_empty() && !host.is_empty() && tld.len() >= 2
}

fn looks_like_private_url(w: &str) -> bool {
    let Some((_, rest)) = w.split_once("://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority.contains('@') || rest.contains('?')
}

fn looks_like_token(w: &str) -> bool {
    if TOKEN_PREFIXES.iter().any(|p| w.starts_with(p) && w.len() >= p.len() + 16) {
        return true;
    }
    // AWS access key ids.
    if (w.starts_with("AKIA") || w.starts_with("ASIA"))
        && w.len() >= 20
        && w.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return true;
    }
    // A JSON Web Token: header.payload.signature, base64url.
    if w.starts_with("eyJ") && w.matches('.').count() == 2 && w.len() >= 30 {
        return true;
    }
    // A long run of hex, or of base64 with digits and both cases.
    let hex = w.len() >= 32 && w.bytes().all(|b| b.is_ascii_hexdigit());
    let b64 = w.len() >= 32
        && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=_-".contains(&b))
        && w.bytes().any(|b| b.is_ascii_digit())
        && w.bytes().any(|b| b.is_ascii_uppercase())
        && w.bytes().any(|b| b.is_ascii_lowercase());
    hex || b64
}

/// `NAME=value` where the name says it holds a secret.
fn looks_like_secret_assignment(w: &str) -> bool {
    let Some((name, value)) = w.split_once('=') else { return false };
    let name = name.trim_start_matches('$').to_ascii_uppercase();
    !value.is_empty()
        && !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "API_KEY", "APIKEY", "PRIVATE_KEY", "AUTH"]
            .iter()
            .any(|k| name.contains(k))
}

fn classify(core: &str) -> Option<Private> {
    if looks_like_private_url(core) {
        Some(Private::Url)
    } else if looks_like_email(core) {
        Some(Private::Email)
    } else if looks_like_secret_assignment(core) {
        Some(Private::Secret)
    } else if looks_like_path(core) {
        Some(Private::Path)
    } else if looks_like_token(core) {
        Some(Private::Token)
    } else {
        None
    }
}

/// A GitHub @mention at the start of a word: `@name`, not an email.
fn is_mention(core: &str) -> bool {
    core.strip_prefix('@')
        .is_some_and(|n| n.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && !n.contains('@'))
}

/// The redaction pass on one free-text field. Words that look private are
/// replaced with [`REMOVED`]; @mentions are put in backticks so nobody is
/// notified. Returns the new text and one line per kind of change.
fn redact(field: &str, text: &str) -> (String, Vec<String>) {
    const LEAD: &[char] = &['"', '\'', '`', '(', '[', '<', '{'];
    const TRAIL: &[char] = &['"', '\'', '`', ')', ']', '>', '}', ',', '.', ';', ':', '!', '?'];
    let mut out = String::with_capacity(text.len());
    let mut counts: Vec<(&str, usize)> = Vec::new();
    let mut bump = |what: &'static str| match counts.iter_mut().find(|(w, _)| *w == what) {
        Some((_, n)) => *n += 1,
        None => counts.push((what, 1)),
    };
    let mut rest = text;
    while !rest.is_empty() {
        let space = rest.find(|c: char| !c.is_whitespace()).unwrap_or(rest.len());
        out.push_str(&rest[..space]);
        rest = &rest[space..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let word = &rest[..end];
        rest = &rest[end..];
        if word.is_empty() {
            continue;
        }
        let start = word.len() - word.trim_start_matches(LEAD).len();
        let stop = word.trim_end_matches(TRAIL).len().max(start);
        let (lead, core, trail) = (&word[..start], &word[start..stop], &word[stop..]);
        if let Some(p) = classify(core) {
            bump(p.what());
            out.push_str(lead);
            out.push_str(REMOVED);
            out.push_str(trail);
        } else if is_mention(core) && !lead.ends_with('`') {
            bump("an @mention put in backticks (nobody is notified)");
            out.push_str(lead);
            out.push('`');
            out.push_str(core);
            out.push('`');
            out.push_str(trail);
        } else {
            out.push_str(word);
        }
    }
    let notes = counts
        .into_iter()
        .map(|(what, n)| if n == 1 { format!("{field}: {what}") } else { format!("{field}: {what} ({n} times)") })
        .collect();
    (out, notes)
}

/// Trims an optional text field; empty means not given. Checks its length
/// and characters.
fn clean(field: &str, text: Option<&str>, max: usize, one_line: bool) -> Result<Option<String>> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    let t = t.replace("\r\n", "\n");
    if one_line && t.contains(['\n', '\r']) {
        bail!("{field} must be one line");
    }
    if t.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        bail!("{field} holds control characters");
    }
    let n = t.chars().count();
    if n > max {
        bail!("{field} has {n} characters; keep it under {max}");
    }
    Ok(Some(t))
}

/// Checks the input, runs the redaction pass and builds the issue.
pub fn build(input: &Input, env: &Env) -> Result<Report> {
    let Some(kind) = input.kind else { bail!("kind is required: bug, false-positive, missed or suggestion") };
    let rule = match input.rule.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => match catalog::find(r) {
            Some(doc) => Some(doc.id.to_string()),
            None => bail!("unknown rule {r:?} (run `ready explain` to list them)"),
        },
        None => None,
    };
    let package = match input.package.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) => {
            if let Some((base, v)) = p.split_once('@') {
                bail!("{p:?}: give the name and the version apart: --package {base} --package-version {v}");
            }
            check_package_name(p)?;
            Some(p.to_string())
        }
        None => None,
    };
    let package_version = match input.package_version.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
        Some(_) if package.is_none() => bail!("a package version needs the package name too"),
        Some(v) => {
            check_version(v)?;
            Some(v.to_string())
        }
        None => None,
    };
    if matches!(kind, Kind::FalsePositive) && rule.is_none() {
        bail!("a false-positive report needs the rule id that is wrong");
    }
    let Some(summary) = clean("summary", Some(&input.summary), MAX_SUMMARY, true)? else {
        bail!("summary is required: one line that says what is wrong or what you suggest")
    };
    let details = clean("details", input.details.as_deref(), MAX_DETAILS, false)?;
    let expected = clean("expected", input.expected.as_deref(), MAX_EXPECTED_ACTUAL, false)?;
    let actual = clean("actual", input.actual.as_deref(), MAX_EXPECTED_ACTUAL, false)?;

    let mut removed = Vec::new();
    let mut scrub = |field: &str, text: Option<String>| {
        text.map(|t| {
            let (t, notes) = redact(field, &t);
            removed.extend(notes);
            t
        })
    };
    let summary = scrub("summary", Some(summary)).unwrap_or_default();
    let details = scrub("details", details);
    let expected = scrub("expected", expected);
    let actual = scrub("actual", actual);

    let mut about: Vec<String> = Vec::new();
    about.extend(rule.clone());
    match (&package, &package_version) {
        (Some(p), Some(v)) => about.push(format!("{p} {v}")),
        (Some(p), None) => about.push(p.clone()),
        _ => {}
    }
    let title = if about.is_empty() {
        format!("{}: {summary}", kind.title())
    } else {
        format!("{} ({}): {summary}", kind.title(), about.join(", "))
    };

    let values: Vec<(&str, Option<String>)> = vec![
        ("version", Some(env.tool_version.clone())),
        ("rules-version", Some(env.rules_version.clone())),
        ("os", Some(env.os.clone())),
        ("kind", Some(kind.id().to_string())),
        ("rule", rule.clone()),
        ("package", package.clone()),
        ("package-version", package_version),
        ("summary", Some(summary)),
        ("details", details),
        ("expected", expected),
        ("actual", actual),
        ("reported-by", Some(input.by.text().to_string())),
    ];
    debug_assert!(values.iter().map(|(id, _)| *id).eq(FIELDS.iter().map(|(id, _)| *id)));

    let mut body = String::new();
    for ((_, label), (_, value)) in FIELDS.iter().zip(&values) {
        if let Some(v) = value {
            body.push_str(&format!("### {label}\n\n{v}\n\n"));
        }
    }
    body.push_str("<sub>Prepared with `ready report`.</sub>\n");

    let labels: Vec<String> = kind.labels().iter().map(|l| l.to_string()).collect();
    let url_with = |long: bool| {
        let mut url = format!(
            "{REPO_URL}/issues/new?template={}&title={}&labels={}",
            kind.form(),
            percent_encode(&title),
            percent_encode(&labels.join(","))
        );
        for (id, value) in &values {
            if let Some(v) = value
                && (long || !LONG_FIELDS.contains(id))
            {
                url.push_str(&format!("&{id}={}", percent_encode(v)));
            }
        }
        url
    };
    let full = url_with(true);
    let (url, url_complete) = if full.len() <= MAX_URL { (full, true) } else { (url_with(false), false) };

    let terms = rule.or(package).unwrap_or_else(|| "label:agent-report".to_string());
    let search_url = format!("{REPO_URL}/issues?q={}", percent_encode(&format!("is:issue {terms}")));

    Ok(Report { title, labels, form: kind.form().to_string(), body, url, url_complete, search_url, removed })
}

/// What an agent does with the report: the `next_step` of `ready_report`.
pub fn next_step(r: &Report) -> String {
    let mut s = format!(
        "Show this report to the user. If they agree, they open the URL (or paste the body) to create the issue. \
         Search existing issues first: {}",
        r.search_url
    );
    if !r.url_complete {
        s.push_str(" The URL leaves out details, expected and actual because they are long: paste them from the body into the form.");
    }
    s
}

/// The text `ready report` prints.
pub fn render_text(r: &Report) -> String {
    let mut t = format!("Title:  {}\nLabels: {}\nForm:   {}\n\n", r.title, r.labels.join(", "), r.form);
    if !r.removed.is_empty() {
        t.push_str("Changed to keep private data out:\n");
        for line in &r.removed {
            t.push_str(&format!("  - {line}\n"));
        }
        t.push('\n');
    }
    t.push_str(&format!("Body:\n\n{}\n", r.body));
    t.push_str("1. Search existing issues first; if one matches, add to it instead:\n");
    t.push_str(&format!("   {}\n", r.search_url));
    t.push_str("2. Read the report. If you agree to make it public, open this link: it fills the form on GitHub.\n");
    t.push_str("   Nothing is sent until you submit the form there.\n");
    t.push_str(&format!("   {}\n", r.url));
    if !r.url_complete {
        t.push_str("   The link leaves out Details, Expected result and Actual result (too long for a URL):\n");
        t.push_str("   paste them from the body above.\n");
    }
    t.push_str("\nFlutterReady never posts anything itself.\n");
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env { tool_version: "0.4.0".into(), rules_version: "2026.12.6".into(), os: "linux x86_64".into() }
    }

    fn input(kind: Kind, summary: &str) -> Input {
        Input { kind: Some(kind), summary: summary.into(), ..Default::default() }
    }

    #[test]
    fn kinds_forms_and_labels() {
        for k in Kind::ALL {
            assert_eq!(Kind::parse(k.id()), Some(k));
        }
        assert_eq!(Kind::parse("nope"), None);
        assert_eq!(Kind::Bug.form(), "agent-bug.yml");
        assert_eq!(Kind::FalsePositive.form(), "agent-bug.yml");
        assert_eq!(Kind::Missed.form(), "agent-bug.yml");
        assert_eq!(Kind::Suggestion.form(), "agent-suggestion.yml");
        assert_eq!(Kind::Missed.labels(), ["agent-report", "bug"]);
        assert_eq!(Kind::Suggestion.labels(), ["agent-report", "enhancement"]);
        assert_eq!(Reporter::parse("agent"), Some(Reporter::Agent));
        assert_eq!(Reporter::parse("robot"), None);
        assert_eq!(Reporter::default(), Reporter::Person);
    }

    #[test]
    fn versions() {
        for ok in ["0.5.1", "1.0.0", "10.20.30", "2.0.0-dev.1", "2.0.0+3", "2.0.0-dev.1+3", "1.0.0-beta-2"] {
            assert!(check_version(ok).is_ok(), "{ok}");
        }
        let long = format!("1.0.0-{}", "a".repeat(40));
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3",
            "1.2.x",
            "1.2.3-",
            "1.2.3+",
            "1.2.3-a..b",
            "1.2.3 && rm",
            "^1.2.3",
            &long,
        ] {
            assert!(check_version(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn percent_encoding() {
        assert_eq!(percent_encode("abc-XYZ_0.9~"), "abc-XYZ_0.9~");
        assert_eq!(percent_encode("a b&c=d?e#f/g+h"), "a%20b%26c%3Dd%3Fe%23f%2Fg%2Bh");
        assert_eq!(percent_encode("line\nnext"), "line%0Anext");
        assert_eq!(percent_encode("é"), "%C3%A9");
        assert_eq!(percent_encode("%"), "%25");
    }

    #[test]
    fn validators() {
        let ok = |i: Input| build(&i, &env());
        assert!(ok(Input { kind: None, summary: "x".into(), ..Default::default() }).is_err());
        assert!(ok(input(Kind::Bug, "")).is_err());
        assert!(ok(input(Kind::Bug, "   ")).is_err());
        assert!(ok(input(Kind::Bug, "two\nlines")).is_err());
        assert!(ok(input(Kind::Bug, &"x".repeat(MAX_SUMMARY))).is_ok());
        assert!(ok(input(Kind::Bug, &"x".repeat(MAX_SUMMARY + 1))).is_err());
        assert!(ok(input(Kind::Bug, "bell\u{7}")).is_err());
        // Rule ids are checked against the catalog, in any case.
        let r = ok(Input { rule: Some("uiscene-app-delegate-only".into()), ..input(Kind::Missed, "s") }).unwrap();
        assert!(r.title.contains("UISCENE-APP-DELEGATE-ONLY"));
        let e = ok(Input { rule: Some("NOT-A-RULE".into()), ..input(Kind::Missed, "s") }).unwrap_err();
        assert!(e.to_string().contains("unknown rule"), "{e}");
        assert!(ok(input(Kind::FalsePositive, "no rule")).is_err());
        // Package names follow pub.dev's rules.
        for bad in ["Camera", "../etc", "class", "a b", "uni_links@0.5.1"] {
            assert!(ok(Input { package: Some(bad.into()), ..input(Kind::Bug, "s") }).is_err(), "{bad}");
        }
        let e = ok(Input { package: Some("uni_links@0.5.1".into()), ..input(Kind::Bug, "s") }).unwrap_err();
        assert!(e.to_string().contains("--package-version 0.5.1"), "{e}");
        assert!(ok(Input { package_version: Some("1.0.0".into()), ..input(Kind::Bug, "s") }).is_err());
        let bad_version =
            Input { package: Some("camera".into()), package_version: Some("1.x".into()), ..input(Kind::Bug, "s") };
        assert!(ok(bad_version).is_err());
        let d = Input { details: Some("d".repeat(MAX_DETAILS + 1)), ..input(Kind::Bug, "s") };
        assert!(ok(d).is_err());
        let d = Input { details: Some("line one\nline two\n".into()), ..input(Kind::Bug, "s") };
        assert!(ok(d).is_ok());
        let e = Input { expected: Some("e".repeat(MAX_EXPECTED_ACTUAL + 1)), ..input(Kind::Bug, "s") };
        assert!(ok(e).is_err());
        let a = Input { actual: Some("a".repeat(MAX_EXPECTED_ACTUAL + 1)), ..input(Kind::Bug, "s") };
        assert!(ok(a).is_err());
    }

    fn masked(text: &str) -> String {
        redact("details", text).0
    }

    #[test]
    fn redaction_removes_paths() {
        for path in [
            "/Users/jane/work/app/ios/Runner",
            "/home/jane/app",
            "~/dev/app",
            "C:\\Users\\jane\\app",
            "D:/src/app",
            "\\\\server\\share\\app",
            "`/home/jane/app/pubspec.yaml`",
            "path=/Users/jane/app",
            "$HOME/app",
        ] {
            let out = masked(&format!("seen in {path} today"));
            assert!(!out.contains("jane") && !out.contains("app/") && out.contains(REMOVED), "{path} -> {out}");
        }
        // Relative paths inside a plugin and public URLs stay.
        let keep = "ios/Classes/Plugin.swift and android/build.gradle, see https://docs.flutter.dev/release/breaking-changes/uiscenedelegate";
        assert_eq!(masked(keep), keep);
    }

    #[test]
    fn redaction_removes_emails_urls_and_tokens() {
        let cases = [
            ("mail jane.doe+x@example.co.uk now", "mail [removed] now"),
            ("see <jane@corp.example>.", "see <[removed]>."),
            ("https://user:pass@git.example.com/repo.git", "[removed]"),
            ("https://example.com/build?token=abc", "[removed]"),
            ("ghp_abcdefghijklmnopqrstuvwxyz0123456789", "[removed]"),
            ("key sk-proj-ABCDEFGHIJKLMNOPQRST", "key [removed]"),
            ("AKIAIOSFODNN7EXAMPLE", "[removed]"),
            ("xoxb-1234567890-abcdefghij", "[removed]"),
            ("0123456789abcdef0123456789abcdef", "[removed]"),
            ("dGhpcyBpcyBhIHNlY3JldCB0b2tlbiAxMjM0NTY3OA==", "[removed]"),
            ("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.abcDEF123", "[removed]"),
            ("API_TOKEN=hunter2 and export GITHUB_TOKEN=abc", "[removed] and export [removed]"),
        ];
        for (text, want) in cases {
            assert_eq!(masked(text), want, "{text}");
        }
        // Not private: versions, rule ids, identifiers, @ in a version pin.
        for keep in [
            "uni_links@0.5.1 and camera 0.11.0+2",
            "UISCENE-APP-DELEGATE-ONLY FlutterSceneLifeCycleDelegate",
            "flutter_local_notifications_platform_interface",
            "android.builtInKotlin=false",
            "Flutter 3.50.4 on AGP 9.0.0",
        ] {
            assert_eq!(masked(keep), keep);
        }
    }

    #[test]
    fn redaction_reports_what_changed() {
        let (out, notes) = redact("details", "at /Users/a/x and /home/b/y, mail a@b.io, thanks @someone and `@quoted`");
        assert_eq!(out, "at [removed] and [removed], mail [removed], thanks `@someone` and `@quoted`");
        assert_eq!(
            notes,
            vec![
                "details: an absolute path (2 times)",
                "details: an email address",
                "details: an @mention put in backticks (nobody is notified)",
            ]
        );
        let r = build(&Input { summary: "crash in /home/me/app".into(), ..input(Kind::Bug, "") }, &env()).unwrap();
        assert_eq!(r.removed, vec!["summary: an absolute path"]);
        assert!(!r.body.contains("/home/me") && !r.url.contains("home") && !r.title.contains("/home"));
        // Whitespace is kept as given.
        assert_eq!(masked("a\n\n  b\tc"), "a\n\n  b\tc");
    }

    #[test]
    fn exact_report() {
        let i = Input {
            kind: Some(Kind::FalsePositive),
            rule: Some("UISCENE-APP-DELEGATE-ONLY".into()),
            package: Some("uni_links".into()),
            package_version: Some("0.5.1".into()),
            summary: "Reported as app-delegate-only but it adds a scene delegate".into(),
            details: Some("ios/Classes/UniLinksPlugin.m".into()),
            by: Reporter::Agent,
            ..Default::default()
        };
        let r = build(&i, &env()).unwrap();
        assert_eq!(
            r.title,
            "False positive (UISCENE-APP-DELEGATE-ONLY, uni_links 0.5.1): Reported as app-delegate-only but it adds a scene delegate"
        );
        assert_eq!(r.labels, vec!["agent-report", "bug"]);
        assert_eq!(
            r.body,
            "### FlutterReady version\n\n0.4.0\n\n### Rules version\n\n2026.12.6\n\n### OS and architecture\n\nlinux x86_64\n\n\
             ### Kind\n\nfalse-positive\n\n### Rule id\n\nUISCENE-APP-DELEGATE-ONLY\n\n### Package\n\nuni_links\n\n\
             ### Package version\n\n0.5.1\n\n### Summary\n\nReported as app-delegate-only but it adds a scene delegate\n\n\
             ### Details\n\nios/Classes/UniLinksPlugin.m\n\n### Reported by\n\nan AI agent\n\n\
             <sub>Prepared with `ready report`.</sub>\n"
        );
        assert_eq!(
            r.url,
            "https://github.com/ababacarcisse/flutterready/issues/new?template=agent-bug.yml\
             &title=False%20positive%20%28UISCENE-APP-DELEGATE-ONLY%2C%20uni_links%200.5.1%29%3A%20Reported%20as%20app-delegate-only%20but%20it%20adds%20a%20scene%20delegate\
             &labels=agent-report%2Cbug&version=0.4.0&rules-version=2026.12.6&os=linux%20x86_64&kind=false-positive\
             &rule=UISCENE-APP-DELEGATE-ONLY&package=uni_links&package-version=0.5.1\
             &summary=Reported%20as%20app-delegate-only%20but%20it%20adds%20a%20scene%20delegate\
             &details=ios%2FClasses%2FUniLinksPlugin.m&reported-by=an%20AI%20agent"
        );
        assert!(r.url_complete);
        assert_eq!(
            r.search_url,
            "https://github.com/ababacarcisse/flutterready/issues?q=is%3Aissue%20UISCENE-APP-DELEGATE-ONLY"
        );
        assert!(r.removed.is_empty());
        assert!(next_step(&r).starts_with("Show this report to the user."));
    }

    #[test]
    fn suggestion_without_rule_or_package() {
        let r = build(&input(Kind::Suggestion, "Handle plugins that register in a Swift extension"), &env()).unwrap();
        assert_eq!(r.title, "Suggestion: Handle plugins that register in a Swift extension");
        assert_eq!(r.labels, vec!["agent-report", "enhancement"]);
        assert!(r.url.contains("template=agent-suggestion.yml"));
        assert!(!r.body.contains("### Rule id") && r.body.contains("### Reported by\n\na person"));
        assert!(r.search_url.ends_with("q=is%3Aissue%20label%3Aagent-report"));
        let p = build(&Input { package: Some("camera".into()), ..input(Kind::Missed, "s") }, &env()).unwrap();
        assert!(p.search_url.ends_with("q=is%3Aissue%20camera"));
    }

    #[test]
    fn long_reports_leave_the_long_fields_out_of_the_url() {
        let i = Input {
            details: Some("é".repeat(MAX_DETAILS)),
            expected: Some("expected".into()),
            ..input(Kind::Bug, "Crash on a big app")
        };
        let r = build(&i, &env()).unwrap();
        assert!(!r.url_complete);
        assert!(r.url.len() <= MAX_URL);
        assert!(!r.url.contains("&details=") && !r.url.contains("&expected=") && r.url.contains("&summary="));
        assert!(r.body.contains(&"é".repeat(MAX_DETAILS)));
        assert!(next_step(&r).contains("paste them from the body"));
        assert!(render_text(&r).contains("paste them from the body above"));
    }

    #[test]
    fn nothing_private_from_the_machine() {
        let r = build(&input(Kind::Bug, "s"), &Env::current()).unwrap();
        let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
        assert!(r.body.contains(&os) && r.body.contains(crate::TOOL_VERSION) && r.body.contains(crate::RULES_VERSION));
        // Paths and the host name never get in.
        for var in ["HOME", "PWD", "HOSTNAME"] {
            if let Ok(v) = std::env::var(var)
                && v.len() > 6
            {
                assert!(!r.body.contains(&v) && !r.url.contains(&percent_encode(&v)), "{var} leaked");
            }
        }
    }

    /// Ids and labels of the fields in a YAML issue form.
    fn form_fields(yaml: &str) -> (Vec<(String, String)>, Vec<String>) {
        let docs = yaml_rust2::YamlLoader::load_from_str(yaml).unwrap();
        let doc = &docs[0];
        let mut fields = Vec::new();
        let mut checkboxes = Vec::new();
        for item in doc["body"].as_vec().unwrap() {
            let ty = item["type"].as_str().unwrap();
            let id = item["id"].as_str().unwrap_or_default().to_string();
            match ty {
                "input" | "textarea" => fields.push((id, item["attributes"]["label"].as_str().unwrap().to_string())),
                "checkboxes" => checkboxes.push(id),
                _ => {}
            }
        }
        (fields, checkboxes)
    }

    #[test]
    fn issue_forms_match_the_url_builder() {
        for (kind, yaml) in [
            (Kind::Bug, include_str!("../.github/ISSUE_TEMPLATE/agent-bug.yml")),
            (Kind::Suggestion, include_str!("../.github/ISSUE_TEMPLATE/agent-suggestion.yml")),
        ] {
            let (fields, checkboxes) = form_fields(yaml);
            let want: Vec<(String, String)> = FIELDS.iter().map(|(i, l)| (i.to_string(), l.to_string())).collect();
            assert_eq!(fields, want, "{}", kind.form());
            assert_eq!(checkboxes, vec!["reviewed"], "{}", kind.form());
            let docs = yaml_rust2::YamlLoader::load_from_str(yaml).unwrap();
            let labels: Vec<&str> = docs[0]["labels"].as_vec().unwrap().iter().map(|l| l.as_str().unwrap()).collect();
            assert_eq!(labels, kind.labels(), "{}", kind.form());
            // Every URL parameter but template, title and labels fills a field.
            let full = Input {
                rule: Some("AGP9-KGP-APPLIED".into()),
                package: Some("camera".into()),
                package_version: Some("1.0.0".into()),
                details: Some("d".into()),
                expected: Some("e".into()),
                actual: Some("a".into()),
                ..input(kind, "s")
            };
            let r = build(&full, &env()).unwrap();
            let params: Vec<&str> =
                r.url.split_once('?').unwrap().1.split('&').map(|p| p.split_once('=').unwrap().0).collect();
            let mut expected = vec!["template", "title", "labels"];
            expected.extend(FIELDS.iter().map(|(i, _)| *i));
            assert_eq!(params, expected);
        }
    }
}
