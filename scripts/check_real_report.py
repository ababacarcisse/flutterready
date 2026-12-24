#!/usr/bin/env python3
"""Checks a `ready scan --format json` report made on a real Flutter app.

Usage: python3 -I scripts/check_real_report.py report.json FLUTTER_VERSION [--ascii-text FILE]

FLUTTER_VERSION is the installed SDK version (`frameworkVersion` in
`flutter --version --machine`). With --ascii-text, also checks that FILE (the
output of `ready --ascii scan`) holds only ASCII bytes. Standard library only. Failures are printed as
GitHub Actions `::error::` lines and make the script exit with code 1;
`::warning::` lines never fail it.
"""
import argparse
import json
import sys

# Windows consoles default to a legacy code page and -I ignores PYTHONUTF8:
# write UTF-8 so package names and paths never crash a print.
for _stream in (sys.stdout, sys.stderr):
    _stream.reconfigure(encoding="utf-8", errors="backslashreplace")

REQUIRED_KEYS = ["schema_version", "tool", "tool_version", "rules_version", "project", "app", "packages", "totals", "plan", "notes"]

failures = []


def fail(msg):
    failures.append(msg)
    print(f"::error::{msg}")


def warn(msg):
    print(f"::warning::{msg}")


def strings(value, path="$"):
    """Yields (json_path, string) for every string in the document, keys included."""
    if isinstance(value, str):
        yield path, value
    elif isinstance(value, dict):
        for k, v in value.items():
            yield f"{path}.{k}", k
            yield from strings(v, f"{path}.{k}")
    elif isinstance(value, list):
        for i, v in enumerate(value):
            yield from strings(v, f"{path}[{i}]")


def status(pkg, *names):
    """First summary entry matching one of the migration ids (ids may change)."""
    summary = pkg.get("summary") or {}
    for n in names:
        if n in summary:
            return summary[n]
    return "n/a"


def main():
    ap = argparse.ArgumentParser(description="Checks a ready scan JSON report made on a real Flutter app.")
    ap.add_argument("report")
    ap.add_argument("flutter_version")
    ap.add_argument("--ascii-text", help="output of `ready --ascii scan` to check")
    args = ap.parse_args()
    flutter_version = args.flutter_version.strip()
    with open(args.report, encoding="utf-8") as f:
        report = json.load(f)

    # 1. Top-level shape.
    missing = [k for k in REQUIRED_KEYS if k not in report]
    if missing:
        fail(f"missing top-level keys: {', '.join(missing)}")

    project = report.get("project") or {}
    packages = report.get("packages") or []
    by_name = {p.get("name"): p for p in packages}

    # 2. The SDK version read from the project matches the installed Flutter.
    found = project.get("flutter_version")
    if found != flutter_version:
        fail(f"project.flutter_version is {found!r}, installed Flutter is {flutter_version!r}")

    # 3. Every package was analysed.
    for p in packages:
        if p.get("error"):
            fail(f"package {p.get('name')} {p.get('version')}: {p['error']}")

    # 4. flutter_tts is a real plugin with Android and iOS code: it must be scanned.
    tts = by_name.get("flutter_tts")
    if tts is None:
        fail("flutter_tts is not in packages")
    else:
        print(
            f"flutter_tts {tts.get('version')}: AGP 9 = {status(tts, 'agp9')}, "
            f"SwiftPM = {status(tts, 'swift_pm', 'swiftpm')}"
        )

    # 5. No Windows verbatim path (\\?\C:\...) leaks into the report.
    for where, s in strings(report):
        if s.startswith("\\\\?\\"):
            fail(f"verbatim Windows path at {where}: {s}")
            break

    # 6. leak_tracker_flutter_testing comes only through flutter_test (a dev
    # dependency, or an SDK package that pins it): it is never listed.
    if "leak_tracker_flutter_testing" in by_name:
        fail("leak_tracker_flutter_testing is listed in packages (it comes only with the Flutter SDK)")

    # 6b. Every upgrade step entry says what it fixes, and no package is in
    # two upgrade steps.
    seen = set()
    for step in report.get("plan") or []:
        for u in step.get("upgrades") or []:
            if not u.get("fixes"):
                fail(f"upgrade of {u.get('package')} fixes nothing")
            if u.get("package") in seen:
                fail(f"{u.get('package')} is upgraded twice")
            seen.add(u.get("package"))

    # 7. The plan starts with the Flutter SDK step.
    plan = report.get("plan") or []
    if not plan:
        fail("plan is empty")
    else:
        first = plan[0]
        text = " ".join(str(first.get(k, "")) for k in ("title", "detail")) + " " + " ".join(first.get("commands") or [])
        if "flutter" not in text.lower():
            fail(f"first plan step does not mention Flutter: {first.get('title')!r}")

    # 8. `--ascii` output is plain ASCII (for old consoles and TERM=dumb).
    if args.ascii_text:
        with open(args.ascii_text, "rb") as f:
            data = f.read()
        bad = [(n, line) for n, line in enumerate(data.splitlines(), 1) if any(b > 127 for b in line)]
        if not data:
            fail("--ascii output is empty")
        elif bad:
            n, line = bad[0]
            fail(f"--ascii output has non-ASCII bytes on {len(bad)} line(s), first at line {n}: "
                 f"{line.decode('utf-8', 'replace')}")

    # Summary.
    totals = report.get("totals") or {}
    print(
        f"{report.get('tool')} {report.get('tool_version')} (rules {report.get('rules_version')}) "
        f"on {project.get('name')}: Flutter {found}, {totals.get('packages')} packages, "
        f"{totals.get('plugins')} plugins, {len(plan)} plan steps"
    )
    for m, counts in sorted((totals.get("per_migration") or {}).items()):
        print(f"  {m}: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    if plan:
        print(f"  plan step 1: {plan[0].get('title')}")
    if failures:
        print(f"{len(failures)} check(s) failed")
        sys.exit(1)
    print("all report checks passed")


if __name__ == "__main__":
    main()
