#!/usr/bin/env python3
"""Cross-checks the scanner against real pub.dev packages.

1. Builds the index (`ready index build`) for popular plugins.
2. Extracts the same archives into a throwaway pub cache and writes a
   pubspec.lock that depends on all of them.
3. Runs `ready scan` on that app and checks that the local-directory analysis
   matches the in-memory archive analysis for every package.

Usage: python3 -I scripts/real_world_check.py path/to/ready [--top 300]
Needs network access to pub.dev. Uses a temporary directory, removed at the end.
"""
import argparse, concurrent.futures as cf, io, json, os, shutil, subprocess, sys, tarfile, tempfile, time, urllib.request

ap = argparse.ArgumentParser()
ap.add_argument("ready")
ap.add_argument("--top", type=int, default=300)
args = ap.parse_args()
work = tempfile.mkdtemp(prefix="flutterready-check-")
try:
    site = os.path.join(work, "site")
    subprocess.run([args.ready, "index", "build", "--top", str(args.top), "--out", site], check=True)
    idx = json.load(open(os.path.join(site, "index.json")))
    root = os.path.join(work, "cache", "hosted", "pub.dev")

    def fetch(p):
        d = os.path.join(root, f"{p['name']}-{p['version']}")
        url = f"https://pub.dev/api/archives/{p['name']}-{p['version']}.tar.gz"
        data = urllib.request.urlopen(url, timeout=120).read()
        os.makedirs(d)
        with tarfile.open(fileobj=io.BytesIO(data)) as t:
            t.extractall(d, filter="data")

    with cf.ThreadPoolExecutor(4) as ex:
        list(ex.map(fetch, idx["packages"]))
    app = os.path.join(work, "app")
    os.makedirs(os.path.join(app, "lib"))
    lines = ["packages:"]
    for p in sorted(idx["packages"], key=lambda p: p["name"]):
        lines += [f"  {p['name']}:", "    dependency: transitive", "    description:", f"      name: {p['name']}",
                  '      sha256: "00"', '      url: "https://pub.dev"', "    source: hosted", f"    version: \"{p['version']}\""]
    open(os.path.join(app, "pubspec.lock"), "w").write("\n".join(lines) + "\n")
    open(os.path.join(app, "pubspec.yaml"), "w").write("name: big_app\nversion: 1.0.0\n")
    t0 = time.time()
    out = subprocess.run([args.ready, "scan", app, "--pub-cache", os.path.join(work, "cache"), "--format", "json"],
                         check=True, capture_output=True).stdout
    elapsed = time.time() - t0
    r = json.loads(out)
    by_name = {p["name"]: p["summary"] for p in idx["packages"]}
    diff = [p["name"] for p in r["packages"] if p["summary"] != by_name.get(p["name"])]
    errors = [p["name"] for p in r["packages"] if p.get("error")]
    print(f"{len(r['packages'])} packages scanned in {elapsed:.2f}s, {len(errors)} errors, {len(diff)} mismatches")
    if diff or errors:
        print("mismatches:", diff, "errors:", errors)
        sys.exit(1)
finally:
    shutil.rmtree(work, ignore_errors=True)
