//! Swift and Objective-C method extraction for the UIScene rules.
//!
//! This is not a parser. It finds Swift `func` declarations and Objective-C
//! `- (type)name...` declarations in comment-stripped text, keeps each
//! signature with whitespace collapsed, and takes each body from a brace
//! table built once per file. Everything is linear in the file size and
//! char-boundary safe, because the text comes from downloaded packages.

use crate::source::window;
use std::ops::Range;

/// Longest signature read after a method name, in bytes. Real signatures
/// are a few hundred bytes; past this, the declaration counts as bodiless.
const MAX_SIGNATURE: usize = 1200;

pub(super) fn is_ident(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Offsets of `needle` as a whole word: not glued to identifier characters
/// on either side (the needle's own edges decide what counts).
pub(super) fn find_word(code: &str, needle: &str) -> Vec<usize> {
    let bytes = code.as_bytes();
    let first_ident = needle.bytes().next().is_some_and(is_ident);
    let last_ident = needle.bytes().last().is_some_and(is_ident);
    code.match_indices(needle)
        .map(|(i, _)| i)
        .filter(|&i| {
            let before_ok = !first_ident || i == 0 || !is_ident(bytes[i - 1]);
            let end = i + needle.len();
            let after_ok = !last_ident || end >= bytes.len() || !is_ident(bytes[end]);
            before_ok && after_ok
        })
        .collect()
}

/// Collapses runs of whitespace to one space.
fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Every `{` of a file matched with its `}`, from one stack pass. Braces in
/// `"..."` strings and `'{'` character literals do not count; a string ends
/// at its closing quote or at the end of the line.
pub(super) struct Braces {
    /// (offset of `{`, offset just past its `}`), sorted by the first. An
    /// unclosed `{` runs to the end of the file.
    pairs: Vec<(usize, usize)>,
    /// Offsets of every real `}`, matched or not, sorted.
    closes: Vec<usize>,
}

impl Braces {
    pub(super) fn of(code: &str) -> Braces {
        let bytes = code.as_bytes();
        let (mut pairs, mut closes, mut stack) = (Vec::new(), Vec::new(), Vec::new());
        let mut quote: Option<u8> = None;
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if let Some(q) = quote {
                if b == b'\\' {
                    i += 1;
                } else if b == q || b == b'\n' {
                    quote = None;
                }
            } else {
                match b {
                    b'"' | b'\'' => quote = Some(b),
                    b'{' => {
                        stack.push(pairs.len());
                        pairs.push((i, bytes.len()));
                    }
                    b'}' => {
                        closes.push(i);
                        if let Some(k) = stack.pop() {
                            pairs[k].1 = i + 1;
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        Braces { pairs, closes }
    }

    /// The first real `{` at or after `from`.
    fn next_open(&self, from: usize) -> Option<usize> {
        self.pairs.get(self.pairs.partition_point(|&(o, _)| o < from)).map(|&(o, _)| o)
    }

    /// The first real `}` at or after `from`.
    fn next_close(&self, from: usize) -> Option<usize> {
        self.closes.get(self.closes.partition_point(|&c| c < from)).copied()
    }

    /// The body `{` .. `}` that opens at `open`.
    fn body(&self, open: usize) -> Option<Range<usize>> {
        let k = self.pairs.binary_search_by_key(&open, |&(o, _)| o).ok()?;
        Some(open..self.pairs[k].1)
    }
}

/// A Swift `func` or an Objective-C method, as written in one source file.
pub(super) struct Method {
    /// `application`, `applicationDidBecomeActive`, `registerLaunchHandlers`.
    pub(super) name: String,
    /// Offset of the declaration, for evidence.
    pub(super) at: usize,
    /// The signature with whitespace collapsed.
    pub(super) sig: String,
    /// The body, `{` to `}`; None for declarations without one.
    pub(super) body: Option<Range<usize>>,
}

/// Methods of one comment-stripped file, Swift or Objective-C.
pub(super) fn methods(code: &str, swift: bool) -> Vec<Method> {
    let braces = Braces::of(code);
    if swift { swift_methods(code, &braces) } else { objc_methods(code, &braces) }
}

/// Swift `func name(...) ... {`. A signature ends at its `{`; a `}` or another
/// `func` first means a protocol requirement without a body.
fn swift_methods(code: &str, braces: &Braces) -> Vec<Method> {
    let mut out = Vec::new();
    for at in find_word(code, "func") {
        // `func` is ASCII, so `at + 4` is a char boundary.
        let rest = &code[at + 4..];
        let trimmed = rest.trim_start();
        let name_len = trimmed.bytes().take_while(|&b| is_ident(b)).count();
        if name_len == 0 {
            continue;
        }
        let sig_start = at + 4 + (rest.len() - trimmed.len());
        let name_end = sig_start + name_len;
        let limit = sig_start + window(code, sig_start, MAX_SIGNATURE).len();
        let stop = [braces.next_open(sig_start), braces.next_close(sig_start)]
            .into_iter()
            .flatten()
            .min()
            .filter(|&s| s < limit);
        let scan_end = stop.unwrap_or(limit);
        let next_func = code.get(name_end..scan_end).and_then(|t| find_word(t, "func").first().map(|i| name_end + i));
        let (sig_end, body) = match (next_func, stop) {
            (None, Some(s)) if code.as_bytes()[s] == b'{' => (s, braces.body(s)),
            (Some(n), _) => (n, None),
            _ => (scan_end, None),
        };
        out.push(Method {
            name: trimmed[..name_len].to_string(),
            at,
            sig: collapse(code.get(sig_start..sig_end).unwrap_or_default()),
            body,
        });
    }
    out
}

/// Objective-C `- (type)name:(T)a part:(U)b {` at the start of a line. The
/// signature runs to `{` (implementation) or `;` (declaration).
fn objc_methods(code: &str, braces: &Braces) -> Vec<Method> {
    let mut out = Vec::new();
    let mut line_start = 0;
    for line in code.split_inclusive('\n') {
        let start = line_start;
        line_start += line.len();
        let t = line.trim_start();
        let Some(after_sign) = t.strip_prefix('-').or_else(|| t.strip_prefix('+')) else { continue };
        let Some(after_type) = after_sign.trim_start().strip_prefix('(') else { continue };
        let Some(close) = after_type.find(')') else { continue };
        // `)` is ASCII, so `close + 1` is a char boundary.
        let after = after_type[close + 1..].trim_start();
        let name_len = after.bytes().take_while(|&b| is_ident(b)).count();
        if name_len == 0 {
            continue;
        }
        let at = start + (line.len() - t.len());
        let sig_start = start + (line.len() - after.len());
        let win = window(code, sig_start, MAX_SIGNATURE);
        let semicolon = win.find(';').map(|i| sig_start + i);
        let open = braces.next_open(sig_start).filter(|&o| o < sig_start + win.len());
        let (stop, body) = match (open, semicolon) {
            (Some(o), Some(s)) if s < o => (s, None),
            (Some(o), _) => (o, braces.body(o)),
            (None, Some(s)) => (s, None),
            (None, None) => continue,
        };
        out.push(Method {
            name: after[..name_len].to_string(),
            at,
            sig: collapse(code.get(sig_start..stop).unwrap_or_default()),
            body,
        });
    }
    out
}

/// The internal name of the Swift parameter with argument label `label` in a
/// collapsed signature: `open url: URL` gives `url`, `open: URL` gives
/// `open`. The label must start a parameter (after `(` or `,`).
pub(super) fn swift_param(sig: &str, label: &str) -> Option<String> {
    find_word(sig, label).into_iter().find_map(|i| {
        let before = sig.get(..i)?.trim_end();
        if !(before.ends_with('(') || before.ends_with(',')) {
            return None;
        }
        let rest = sig.get(i + label.len()..)?.trim_start();
        if rest.starts_with(':') {
            return Some(label.to_string());
        }
        let n = rest.bytes().take_while(|&b| is_ident(b)).count();
        rest[n..].trim_start().starts_with(':').then(|| rest[..n].to_string()).filter(|s| !s.is_empty())
    })
}

/// The parameter name after Objective-C selector part `part` in a collapsed
/// signature: `didFinishLaunchingWithOptions:(NSDictionary *)launchOptions`
/// gives `launchOptions`. None when the selector has no such part.
pub(super) fn objc_param(sig: &str, part: &str) -> Option<String> {
    let needle = format!("{part}:");
    let i = *find_word(sig, &needle).first()?;
    let rest = sig.get(i + needle.len()..)?.trim_start();
    let rest = match rest.strip_prefix('(') {
        Some(typed) => {
            let mut depth = 1usize;
            let close = typed.bytes().position(|b| {
                match b {
                    b'(' => depth += 1,
                    b')' => depth -= 1,
                    _ => {}
                }
                depth == 0
            })?;
            typed[close + 1..].trim_start()
        }
        None => rest,
    };
    let n = rest.bytes().take_while(|&b| is_ident(b)).count();
    Some(rest[..n].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(code: &str, swift: bool) -> Vec<(String, bool)> {
        methods(code, swift).into_iter().map(|m| (m.name, m.body.is_some())).collect()
    }

    #[test]
    fn swift_bodies_and_requirements() {
        let code = "func a() { if x { } }\nprotocol P { func b() }\nfunc c() {}";
        assert_eq!(summary(code, true), vec![("a".into(), true), ("b".into(), false), ("c".into(), true)]);
        let code = "func a(s: String = \"{\") {\n let t = \"}\"\n}\nfunc z() {}";
        let m = methods(code, true);
        assert_eq!(&code[m[0].body.clone().unwrap()], "{\n let t = \"}\"\n}");
        assert!(m[0].sig.ends_with("= \"{\")"), "{}", m[0].sig);
    }

    #[test]
    fn objc_bodies_char_literals_and_declarations() {
        let code = "- (void)a { if (c == '{') { x(); } }\n- (void)b:(int)x;\n- (BOOL)c:(id)y\n{\n  return @\"}\";\n}\n";
        assert_eq!(summary(code, false), vec![("a".into(), true), ("b".into(), false), ("c".into(), true)]);
        let m = methods(code, false);
        assert_eq!(&code[m[0].body.clone().unwrap()], "{ if (c == '{') { x(); } }");
        assert!(code[m[2].body.clone().unwrap()].ends_with("\";\n}"));
    }

    #[test]
    fn non_ascii_and_huge_names_do_not_panic() {
        // A multi-byte character straddling the signature window end.
        for pad in 1190..1210 {
            let code = format!("func f({}é) {{}}\n- (void)g:{}é {{}}\n", "x".repeat(pad), "y".repeat(pad));
            let _ = methods(&code, true);
            let _ = methods(&code, false);
        }
        let long = "n".repeat(1300);
        let m = methods(&format!("func {long}() {{}}\n"), true);
        assert_eq!(m[0].name.len(), 1300);
        assert!(m[0].body.is_none());
        let m = methods(&format!("- (void){long} {{}}\n"), false);
        assert!(m.is_empty(), "no brace within the signature window");
        assert!(methods("func é() {}\n- (void)é {}\n", true).is_empty());
    }

    #[test]
    fn unbalanced_braces_are_linear() {
        // 50k unclosed bodies: every body runs to EOF, but nothing rescans.
        let code = "func a(){\n".repeat(50_000);
        let start = std::time::Instant::now();
        let m = methods(&code, true);
        assert_eq!(m.len(), 50_000);
        assert!(m.iter().all(|m| m.body.as_ref().is_some_and(|b| b.end == code.len())));
        let objc = "- (void)a {\n".repeat(50_000);
        assert_eq!(methods(&objc, false).len(), 50_000);
        assert!(start.elapsed().as_secs() < 10, "took {:?}", start.elapsed());
    }

    #[test]
    fn parameter_names() {
        let sig = "application( _ app: UIApplication, open url: URL, options: [K: Any] = [:] ) -> Bool";
        assert_eq!(swift_param(sig, "open").as_deref(), Some("url"));
        assert_eq!(swift_param(sig, "options").as_deref(), Some("options"));
        assert_eq!(swift_param("application(_ a: A, open: URL)", "open").as_deref(), Some("open"));
        assert_eq!(swift_param("application(_ a: A, continue activity: X)", "continue").as_deref(), Some("activity"));
        // A type or default value is not a label.
        assert_eq!(swift_param("f(_ a: open, b: X = open)", "open"), None);
        let sig = "application(_ application: UIApplication, didFinishLaunchingWithOptions _: [K: Any]?) -> Bool";
        assert_eq!(swift_param(sig, "didFinishLaunchingWithOptions").as_deref(), Some("_"));
        let objc = "application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)opts";
        assert_eq!(objc_param(objc, "didFinishLaunchingWithOptions").as_deref(), Some("opts"));
        let block = "application:(UIApplication *)a continueUserActivity:(NSUserActivity *)u restorationHandler:(void (^)(NSArray *))h";
        assert_eq!(objc_param(block, "restorationHandler").as_deref(), Some("h"));
        assert_eq!(objc_param(objc, "openURL"), None);
        assert_eq!(objc_param("application:(UIApplication *)a handleOpenURL:(NSURL *)u", "openURL"), None);
    }

    #[test]
    fn whole_words() {
        assert_eq!(find_word("a.delegate.window x.windowScene", "window"), vec![11]);
    }
}
