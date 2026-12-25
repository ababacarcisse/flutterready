//! The dependency graph of a scan: which packages ship in the app, which are
//! reachable without entering the Flutter SDK packages, and which direct
//! dependency pulls in each transitive one. Pure functions over a
//! `deps_of(name)` lookup: no file is read here.

use std::collections::{HashMap, HashSet};

/// Which locked packages ship in the app, from the dependency graph.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Shipping {
    /// Names of the packages reachable from the app's `dependencies`.
    Known(HashSet<String>),
    /// The graph is incomplete: these reachable packages have no readable
    /// pubspec (or are not in the lockfile), so nothing is called dev-only.
    Unknown(Vec<String>),
}

/// Walks the graph of `dependencies` (never `dev_dependencies`) from the
/// app's own `dependencies`. `deps_of` returns `None` for a package whose
/// pubspec could not be read.
pub(super) fn shipping<'a>(roots: &'a [String], deps_of: impl Fn(&str) -> Option<Option<&'a [String]>>) -> Shipping {
    let mut seen: HashSet<String> = HashSet::new();
    let mut unreadable = Vec::new();
    let mut todo: Vec<&str> = roots.iter().map(String::as_str).collect();
    while let Some(name) = todo.pop() {
        if !seen.insert(name.to_string()) {
            continue;
        }
        match deps_of(name) {
            Some(Some(deps)) => todo.extend(deps.iter().map(String::as_str)),
            // Locked but unreadable, or reachable and not locked at all.
            Some(None) | None => unreadable.push(name.to_string()),
        }
    }
    if unreadable.is_empty() {
        Shipping::Known(seen)
    } else {
        unreadable.sort();
        Shipping::Unknown(unreadable)
    }
}

/// Packages reachable from `roots` through `dependencies`, never entering a
/// package in `skip` (the Flutter SDK packages).
pub(super) fn reachable<'a>(
    roots: impl IntoIterator<Item = &'a str>,
    skip: &HashSet<&str>,
    deps_of: &impl Fn(&str) -> Option<&'a [String]>,
) -> HashSet<&'a str> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut todo: Vec<&str> = roots.into_iter().filter(|n| !skip.contains(n)).collect();
    while let Some(name) = todo.pop() {
        if !seen.insert(name) {
            continue;
        }
        if let Some(deps) = deps_of(name) {
            todo.extend(deps.iter().map(String::as_str).filter(|n| !skip.contains(n)));
        }
    }
    seen
}

/// Why a package skipped as `with_flutter` is in the graph, for example
/// `leak_tracker_flutter_testing (through flutter_test, which flutter_riverpod depends on)`.
pub(super) fn with_flutter_reason<'a>(
    name: &str,
    sdk: &HashSet<&str>,
    shipping_no_sdk: &HashSet<&str>,
    deps_of: &impl Fn(&str) -> Option<&'a [String]>,
) -> String {
    let mut sdk_parents: Vec<&str> =
        sdk.iter().copied().filter(|s| deps_of(s).is_some_and(|d| d.iter().any(|x| x == name))).collect();
    sdk_parents.sort();
    let Some(parent) = sdk_parents.iter().find(|s| **s != "flutter").or(sdk_parents.first()) else {
        return name.to_string();
    };
    let mut users: Vec<&str> =
        shipping_no_sdk.iter().copied().filter(|u| deps_of(u).is_some_and(|d| d.iter().any(|x| x == parent))).collect();
    users.sort();
    match users.first() {
        Some(u) => format!("{name} (through {parent}, which {u} depends on)"),
        None => format!("{name} (through {parent})"),
    }
}

/// Direct dependencies that pull in each transitive package: for every root
/// outside `skip`, each package reachable from it (the root itself excluded)
/// lists that root. Lists are sorted.
pub(super) fn via_map<'a>(
    roots: &[&'a str],
    skip: &HashSet<&str>,
    deps_of: &impl Fn(&str) -> Option<&'a [String]>,
) -> HashMap<&'a str, Vec<String>> {
    let mut via: HashMap<&str, Vec<String>> = HashMap::new();
    for root in roots.iter().copied().filter(|r| !skip.contains(r)) {
        for reached in reachable([root], skip, deps_of) {
            if reached != root {
                via.entry(reached).or_default().push(root.to_string());
            }
        }
    }
    for v in via.values_mut() {
        v.sort();
    }
    via
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
        edges.iter().map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect())).collect()
    }

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_dependencies_ship() {
        // flutter_test is a dev dependency: leak_tracker comes only through it.
        let g = graph(&[
            ("flutter", &["meta"]),
            ("meta", &[]),
            ("tts", &["flutter"]),
            ("flutter_test", &["flutter", "leak_tracker"]),
            ("leak_tracker", &["meta"]),
        ]);
        let roots = names(&["flutter", "tts"]);
        let ship = shipping(&roots, |n| g.get(n).map(|d| Some(d.as_slice())));
        let Shipping::Known(s) = ship else { panic!("graph is complete") };
        let mut s: Vec<_> = s.into_iter().collect();
        s.sort();
        assert_eq!(s, ["flutter", "meta", "tts"]);
    }

    #[test]
    fn unreadable_reachable_package_disables_detection() {
        let g = graph(&[("tts", &["flutter"]), ("orphan", &[])]);
        let roots = names(&["tts"]);
        // flutter is locked but unreadable; a cycle must not loop.
        let ship = shipping(&roots, |n| match n {
            "flutter" => Some(None),
            _ => g.get(n).map(|d| Some(d.as_slice())),
        });
        assert_eq!(ship, Shipping::Unknown(names(&["flutter"])));
        // A reachable name missing from the lockfile is just as unknown.
        let g = graph(&[("a", &["b"]), ("b", &["a", "ghost"])]);
        let roots = names(&["a"]);
        assert_eq!(shipping(&roots, |n| g.get(n).map(|d| Some(d.as_slice()))), Shipping::Unknown(names(&["ghost"])));
    }

    /// The real case behind `with_flutter`: flutter_test (an SDK package)
    /// pulls in leak_tracker_flutter_testing, which no app dependency reaches
    /// on its own.
    fn sdk_graph() -> HashMap<String, Vec<String>> {
        graph(&[
            ("flutter", &["meta"]),
            ("flutter_test", &["flutter", "leak_tracker_flutter_testing"]),
            ("flutter_riverpod", &["flutter", "flutter_test", "riverpod"]),
            ("riverpod", &["meta"]),
            ("leak_tracker_flutter_testing", &["meta"]),
            ("meta", &[]),
        ])
    }

    #[test]
    fn reachable_never_enters_skipped_packages() {
        let g = sdk_graph();
        let deps_of = |n: &str| g.get(n).map(Vec::as_slice);
        let sdk: HashSet<&str> = ["flutter", "flutter_test"].into_iter().collect();
        let mut seen: Vec<&str> = reachable(["flutter", "flutter_riverpod"], &sdk, &deps_of).into_iter().collect();
        seen.sort();
        assert_eq!(seen, ["flutter_riverpod", "meta", "riverpod"]);
    }

    #[test]
    fn via_lists_the_direct_dependencies_behind_each_package() {
        let g = graph(&[
            ("a", &["shared", "only_a"]),
            ("b", &["shared"]),
            ("shared", &[]),
            ("only_a", &[]),
            ("sdk", &["x"]),
        ]);
        let deps_of = |n: &str| g.get(n).map(Vec::as_slice);
        let skip: HashSet<&str> = ["sdk"].into_iter().collect();
        let via = via_map(&["b", "a", "sdk"], &skip, &deps_of);
        assert_eq!(via["shared"], ["a", "b"]);
        assert_eq!(via["only_a"], ["a"]);
        // Roots are not listed under themselves, and skipped roots add nothing.
        assert!(!via.contains_key("a") && !via.contains_key("b") && !via.contains_key("x"));
    }

    #[test]
    fn with_flutter_reason_names_the_sdk_parent_and_a_user() {
        let g = sdk_graph();
        let deps_of = |n: &str| g.get(n).map(Vec::as_slice);
        let sdk: HashSet<&str> = ["flutter", "flutter_test"].into_iter().collect();
        let shipping_no_sdk: HashSet<&str> = ["flutter_riverpod", "riverpod", "meta"].into_iter().collect();
        assert_eq!(
            with_flutter_reason("leak_tracker_flutter_testing", &sdk, &shipping_no_sdk, &deps_of),
            "leak_tracker_flutter_testing (through flutter_test, which flutter_riverpod depends on)"
        );
        // `flutter` is named only when no other SDK package is a parent.
        assert_eq!(with_flutter_reason("meta", &sdk, &HashSet::new(), &deps_of), "meta (through flutter)");
        assert_eq!(with_flutter_reason("riverpod", &sdk, &shipping_no_sdk, &deps_of), "riverpod");
    }
}
