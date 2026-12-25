//! Readiness badges: the SVG drawn for each package of the public index, and
//! the copy-paste snippets that `ready badge` prints for plugin maintainers.
//! Pure functions, no I/O.

use crate::lockfile::is_valid_package_name;
use crate::model::{Migration, Status};
use anyhow::{Result, bail};
use serde::Serialize;
use std::collections::BTreeMap;

/// Where the nightly workflow publishes the index (GitHub Pages).
pub const DEFAULT_INDEX_URL: &str = "https://ababacarcisse.github.io/flutterready";

/// Dart reserved words: pub refuses them as package names.
const DART_RESERVED_WORDS: &[&str] = &[
    "assert", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum", "extends",
    "false", "final", "finally", "for", "if", "in", "is", "new", "null", "rethrow", "return", "super", "switch",
    "this", "throw", "true", "try", "var", "void", "while", "with",
];

/// Checks a name against pub.dev's package name rules: lowercase ASCII
/// letters, digits and `_`, starting with a letter, at most 64 characters,
/// not a Dart reserved word. The error says what to fix.
pub fn check_package_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("the package name is empty");
    }
    if let Some((base, _)) = name.split_once('@') {
        bail!(
            "{name:?}: give the package name without a version (try `{base}`); the badge always shows the latest version in the index"
        );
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

/// Checks the base URL of an index site and returns it without a trailing
/// slash. Only plain https URLs are accepted, so the value is safe inside
/// Markdown and HTML attributes.
pub fn normalize_index_url(url: &str) -> Result<String> {
    let Some(rest) = url.strip_prefix("https://") else {
        bail!("the index URL must start with https:// (got {url:?})")
    };
    let rest = rest.trim_end_matches('/');
    let host = rest.split('/').next().unwrap_or("");
    if host.is_empty() {
        bail!("the index URL has no host (got {url:?})");
    }
    if !rest.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/:".contains(&b)) {
        bail!(
            "the index URL may only hold letters, digits and - . _ ~ / : (no query, fragment, spaces or quotes): {url:?}"
        );
    }
    Ok(format!("https://{rest}"))
}

/// What a maintainer pastes into a README to show the badge.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Snippets {
    pub package: String,
    /// The SVG badge, rebuilt with the index.
    pub badge_url: String,
    /// The package's report page, where the badge links.
    pub page_url: String,
    /// For README.md, on GitHub and on pub.dev.
    pub markdown: String,
    /// For HTML pages, or Markdown renderers that need HTML.
    pub html: String,
}

/// Badge snippets for `package` on the index published at `index_url`.
pub fn snippets(package: &str, index_url: &str) -> Result<Snippets> {
    check_package_name(package)?;
    let base = normalize_index_url(index_url)?;
    let badge_url = format!("{base}/badges/{package}.svg");
    let page_url = format!("{base}/packages/{package}.html");
    Ok(Snippets {
        package: package.to_string(),
        markdown: format!("[![FlutterReady]({badge_url})]({page_url})"),
        html: format!("<a href=\"{page_url}\"><img src=\"{badge_url}\" alt=\"FlutterReady status of {package}\"></a>"),
        badge_url,
        page_url,
    })
}

/// The text `ready badge` prints: each snippet under a heading, then where
/// the badge comes from.
pub fn render_text(s: &Snippets) -> String {
    format!(
        "Markdown (README.md on GitHub and pub.dev):\n{md}\n\nHTML:\n{html}\n\nBadge image: {badge}\nReport page: {page}\n\n\
         The badge is rebuilt every night for the plugins in the public index.\n\
         Not in it yet? Add `{name}` to data/extra-packages.txt in a pull request:\n\
         https://github.com/ababacarcisse/flutterready/blob/main/data/extra-packages.txt\n",
        md = s.markdown,
        html = s.html,
        badge = s.badge_url,
        page = s.page_url,
        name = s.package,
    )
}

/// What the badge says, its color, and the migrations behind it.
fn value(summary: &BTreeMap<Migration, Status>) -> (String, &'static str, Vec<Migration>) {
    // Every migration counts, UIScene included. A missing one is not applicable.
    let at = |level: Status| -> Vec<Migration> {
        Migration::ALL.into_iter().filter(|m| summary.get(m).copied() == Some(level)).collect()
    };
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n > 1 { "s" } else { "" });
    let blockers = at(Status::Blocker);
    if !blockers.is_empty() {
        return (plural(blockers.len(), "blocker"), BLOCKER_COLOR, blockers);
    }
    let warnings = at(Status::Warning);
    if !warnings.is_empty() {
        return (plural(warnings.len(), "warning"), WARNING_COLOR, warnings);
    }
    let unknown = at(Status::Unknown);
    if !unknown.is_empty() {
        return (format!("{} unknown", unknown.len()), UNKNOWN_COLOR, unknown);
    }
    ("ready".into(), READY_COLOR, Vec::new())
}

// White text on each color meets WCAG AA contrast (4.5:1) at 11px.
pub const READY_COLOR: &str = "#2e7d32";
pub const WARNING_COLOR: &str = "#b45309";
pub const BLOCKER_COLOR: &str = "#c62828";
pub const UNKNOWN_COLOR: &str = "#6a1b9a";
const LABEL_COLOR: &str = "#555";
const LABEL: &str = "flutter ready";

/// Approximate width in pixels of `s` in Verdana 11px. `textLength` makes
/// the text fit exactly, whatever font the viewer has.
fn text_width(s: &str) -> usize {
    let tenths: usize = s
        .chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | '.' | ',' | ':' | '\'' => 31,
            'f' | 'r' | 't' | ' ' => 43,
            'm' | 'w' => 106,
            c if c.is_ascii_uppercase() => 75,
            _ => 69,
        })
        .sum();
    tenths.div_ceil(10)
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A shields-style SVG badge: "flutter ready | ready", "| 2 blockers" or
/// "| 1 warning". Its `<title>` names the migrations behind the value.
pub fn svg(summary: &BTreeMap<Migration, Status>) -> String {
    let (value, color, migrations) = value(summary);
    let mut title = format!("{LABEL}: {value}");
    if !migrations.is_empty() {
        let names: Vec<&str> = migrations.iter().map(|m| m.title()).collect();
        title.push_str(&format!(" ({})", names.join(", ")));
    }
    let title = xml_escape(&title);
    let (ltw, vtw) = (text_width(LABEL), text_width(&value));
    let (lw, vw) = (ltw + 10, vtw + 10);
    let w = lw + vw;
    let (lx, vx) = (lw / 2, lw + vw / 2);
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="20" role="img" aria-label="{title}">"##,
            r##"<title>{title}</title>"##,
            r##"<linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/><stop offset="1" stop-opacity=".1"/></linearGradient>"##,
            r##"<clipPath id="r"><rect width="{w}" height="20" rx="3" fill="#fff"/></clipPath>"##,
            r##"<g clip-path="url(#r)"><rect width="{lw}" height="20" fill="{lc}"/><rect x="{lw}" width="{vw}" height="20" fill="{color}"/><rect width="{w}" height="20" fill="url(#s)"/></g>"##,
            r##"<g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="11">"##,
            r##"<text x="{lx}" y="15" fill="#010101" fill-opacity=".3" textLength="{ltw}">{label}</text><text x="{lx}" y="14" textLength="{ltw}">{label}</text>"##,
            r##"<text x="{vx}" y="15" fill="#010101" fill-opacity=".3" textLength="{vtw}">{value}</text><text x="{vx}" y="14" textLength="{vtw}">{value}</text>"##,
            r##"</g></svg>"##,
        ),
        w = w,
        lw = lw,
        vw = vw,
        lx = lx,
        vx = vx,
        ltw = ltw,
        vtw = vtw,
        title = title,
        color = color,
        lc = LABEL_COLOR,
        label = LABEL,
        value = xml_escape(&value),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(status: Status) -> BTreeMap<Migration, Status> {
        Migration::ALL.iter().map(|&m| (m, status)).collect()
    }

    #[test]
    fn package_names_follow_pub_rules() {
        for ok in ["url_launcher", "a", "camera_android", "x11", "flutter_local_notifications"] {
            assert!(check_package_name(ok).is_ok(), "{ok}");
        }
        let too_long = "a".repeat(65);
        for bad in [
            "",
            "Url_launcher",
            "url-launcher",
            "1abc",
            "_private",
            "url launcher",
            "url_launcher@6.3.3",
            "../etc",
            "a\"b",
            "class",
            too_long.as_str(),
        ] {
            assert!(check_package_name(bad).is_err(), "{bad:?} accepted");
        }
        assert!(check_package_name(&"a".repeat(64)).is_ok());
        let e = check_package_name("url_launcher@6.3.3").unwrap_err().to_string();
        assert!(e.contains("without a version"), "{e}");
        let e = check_package_name("Foo").unwrap_err().to_string();
        assert!(e.contains("lowercase letters"), "{e}");
    }

    #[test]
    fn index_urls_are_plain_https() {
        assert_eq!(normalize_index_url("https://me.github.io/fr/").unwrap(), "https://me.github.io/fr");
        assert_eq!(normalize_index_url(DEFAULT_INDEX_URL).unwrap(), DEFAULT_INDEX_URL);
        for bad in [
            "http://me.github.io",
            "https://",
            "https:///x",
            "https://a b",
            "https://x\"onload=",
            "https://x/?q=1",
            "https://x/)",
            "javascript:x",
        ] {
            assert!(normalize_index_url(bad).is_err(), "{bad:?} accepted");
        }
    }

    #[test]
    fn snippets_for_url_launcher() {
        let s = snippets("url_launcher", DEFAULT_INDEX_URL).unwrap();
        assert_eq!(
            s.markdown,
            "[![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg)](https://ababacarcisse.github.io/flutterready/packages/url_launcher.html)"
        );
        assert_eq!(
            s.html,
            "<a href=\"https://ababacarcisse.github.io/flutterready/packages/url_launcher.html\"><img src=\"https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg\" alt=\"FlutterReady status of url_launcher\"></a>"
        );
        let fork = snippets("camera", "https://me.github.io/flutterready/").unwrap();
        assert_eq!(fork.badge_url, "https://me.github.io/flutterready/badges/camera.svg");
        assert!(snippets("Camera", DEFAULT_INDEX_URL).is_err());
    }

    #[test]
    fn badge_values_and_colors() {
        let ready = svg(&all(Status::Ready));
        assert!(ready.contains(">ready</text>") && ready.contains(READY_COLOR));
        assert!(ready.contains("<title>flutter ready: ready</title>"));
        // Pure Dart packages have nothing to migrate.
        assert!(svg(&all(Status::NotApplicable)).contains(">ready</text>"));
        assert!(svg(&BTreeMap::new()).contains(">ready</text>"));

        let mut s = all(Status::Ready);
        s.insert(Migration::UiScene, Status::Blocker);
        let one = svg(&s);
        assert!(one.contains(">1 blocker</text>") && one.contains(BLOCKER_COLOR), "{one}");
        assert!(one.contains("<title>flutter ready: 1 blocker (UIScene lifecycle)</title>"), "{one}");
        s.insert(Migration::Agp9, Status::Blocker);
        s.insert(Migration::SwiftPm, Status::Warning);
        assert!(svg(&s).contains(">2 blockers</text>"));

        let mut w = all(Status::Ready);
        w.insert(Migration::MaterialUi, Status::Warning);
        let warn = svg(&w);
        assert!(warn.contains(">1 warning</text>") && warn.contains(WARNING_COLOR));

        let mut u = all(Status::Ready);
        u.insert(Migration::PageSize16k, Status::Unknown);
        assert!(svg(&u).contains(">1 unknown</text>"));
    }

    #[test]
    fn badge_is_well_formed() {
        let s = svg(&all(Status::Ready));
        assert!(s.starts_with("<svg ") && s.ends_with("</svg>"));
        assert!(s.contains("role=\"img\"") && s.contains("aria-label=\"flutter ready: ready\""));
        assert_eq!(s.matches("<text ").count(), s.matches("</text>").count());
    }
}
