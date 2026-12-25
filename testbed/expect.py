#!/usr/bin/env python3
"""Checks a `ready scan --format json` report of the testbed against expected-rules.json.

Usage: python3 -I testbed/expect.py report.json [expected-rules.json] [--strict]

Fails (exit code 1) when:
  - a project fact differs from "project" (AGP, Gradle, iOS target...);
  - a package of the report has an error;
  - a rule listed in "expected" is missing from one of its packages;
  - a package listed in "no_blockers" has a blocker.
Reports, without failing:
  - blockers that "expected" does not list (fails with --strict);
  - each "pending" rule: found or not yet.

"app" stands for the app itself (the report's "app" entry). A rule id ending
in * matches every id with that prefix. Standard library only. Failures are
printed as GitHub Actions `::error::` lines, notices as `::warning::` lines.
"""
import argparse
import json
import os
import sys

for _stream in (sys.stdout, sys.stderr):
    _stream.reconfigure(encoding="utf-8", errors="backslashreplace")

APP = "app"


def matches(pattern, rule):
    if pattern.endswith("*"):
        return rule.startswith(pattern[:-1])
    return rule == pattern


def entries(section):
    """(rule pattern, [packages]) pairs of an expected/pending section, notes skipped."""
    for rule, packages in (section or {}).items():
        if rule == "about":
            continue
        yield rule, [packages] if isinstance(packages, str) else list(packages)


def load_findings(report):
    """{package name: [(rule, status)]}, the app under "app"."""
    out = {APP: [(f["rule"], f["status"]) for f in report.get("app", {}).get("findings", [])]}
    for p in report.get("packages", []):
        out[p["name"]] = [(f["rule"], f["status"]) for f in p.get("findings", [])]
    return out


def main():
    ap = argparse.ArgumentParser(description="Checks the testbed scan report against expected-rules.json.")
    ap.add_argument("report")
    ap.add_argument(
        "expected",
        nargs="?",
        default=os.path.join(os.path.dirname(os.path.abspath(__file__)), "expected-rules.json"),
    )
    ap.add_argument("--strict", action="store_true", help="also fail on blockers that expected-rules.json does not list")
    args = ap.parse_args()

    with open(args.report, encoding="utf-8") as f:
        report = json.load(f)
    with open(args.expected, encoding="utf-8") as f:
        spec = json.load(f)

    failures = []

    def fail(msg):
        failures.append(msg)
        print(f"::error::{msg}")

    def warn(msg):
        print(f"::warning::{msg}")

    findings = load_findings(report)
    versions = {p["name"]: p.get("version", "") for p in report.get("packages", [])}

    def label(pkg):
        return "app" if pkg == APP else f"{pkg} {versions.get(pkg, '(not in the report)')}"

    # 1. Project facts.
    project = report.get("project") or {}
    for key, want in (spec.get("project") or {}).items():
        if project.get(key) != want:
            fail(f"project.{key} is {project.get(key)!r}, expected {want!r}")

    # 2. Every package was analysed.
    for p in report.get("packages", []):
        if p.get("error"):
            fail(f"package {p['name']} {p.get('version')}: {p['error']}")

    # 3. Expected rules.
    expected = list(entries(spec.get("expected")))
    found_count = 0
    for rule, packages in expected:
        for pkg in packages:
            if pkg not in findings:
                fail(f"{rule}: package {pkg} is not in the report (did pub resolve it?)")
            elif any(matches(rule, r) for r, _ in findings[pkg]):
                found_count += 1
            else:
                got = ", ".join(sorted({r for r, _ in findings[pkg]})) or "no findings"
                fail(f"{rule} missing on {label(pkg)} (it has: {got})")

    # 4. Packages that must stay free of blockers.
    for pkg in spec.get("no_blockers") or []:
        blockers = sorted({r for r, s in findings.get(pkg, []) if s == "blocker"})
        if pkg not in findings:
            fail(f"no_blockers: package {pkg} is not in the report")
        elif blockers:
            fail(f"{label(pkg)} should have no blocker, has: {', '.join(blockers)}")

    # 5. Blockers nobody listed.
    pending = list(entries(spec.get("pending")))
    listed = expected + pending
    unexpected = []
    for pkg, items in sorted(findings.items()):
        for rule, status in sorted(set(items)):
            if status != "blocker":
                continue
            if not any(matches(r, rule) and pkg in pkgs for r, pkgs in listed):
                unexpected.append((pkg, rule))
    for pkg, rule in unexpected:
        msg = f"unexpected blocker {rule} on {label(pkg)}: add it to expected-rules.json if it is right"
        if args.strict:
            fail(msg)
        else:
            warn(msg)

    # 6. Pending rules: informational.
    for rule, packages in pending:
        for pkg in packages:
            hits = sorted({r for r, _ in findings.get(pkg, []) if matches(rule, r)})
            if hits:
                print(f"pending {rule} on {label(pkg)}: found ({', '.join(hits)}), move it to \"expected\"")
            else:
                print(f"pending {rule} on {label(pkg)}: not reported yet")

    # Summary.
    total = sum(len(p) for _, p in expected)
    print(
        f"{report.get('tool')} {report.get('tool_version')} (rules {report.get('rules_version')}): "
        f"{found_count}/{total} expected findings, {len(unexpected)} unexpected blocker(s), "
        f"{len(report.get('packages', []))} packages"
    )
    if failures:
        print(f"{len(failures)} check(s) failed")
        sys.exit(1)
    print("all testbed checks passed")


if __name__ == "__main__":
    main()
