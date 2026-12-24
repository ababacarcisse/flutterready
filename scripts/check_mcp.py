#!/usr/bin/env python3
"""Smoke test of the MCP server (`ready mcp`) on a real Flutter app.

Usage: python3 -I scripts/check_mcp.py path/to/ready path/to/flutter_app [--timeout 300]

Sends `initialize`, `notifications/initialized`, `tools/list` and a
`tools/call` of `ready_scan` as newline-delimited JSON-RPC on stdin, closes
stdin so the server exits, then checks that each request got one JSON
response with a `result`. Standard library only.
"""
import argparse
import json
import os
import subprocess
import sys

# Windows consoles default to a legacy code page and -I ignores PYTHONUTF8:
# write UTF-8 so package names and paths never crash a print.
for _stream in (sys.stdout, sys.stderr):
    _stream.reconfigure(encoding="utf-8", errors="backslashreplace")

PROTOCOL = "2025-11-25"
EXPECTED_TOOLS = {"ready_check_package", "ready_explain", "ready_plan", "ready_scan", "ready_verify_build"}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("ready")
    ap.add_argument("app")
    ap.add_argument("--timeout", type=int, default=300, help="seconds before the server is killed")
    args = ap.parse_args()
    app = os.path.abspath(args.app)  # the tool asks for an absolute path

    requests = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": PROTOCOL, "capabilities": {},
                    "clientInfo": {"name": "flutterready-ci", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "tools/list"},
        {"jsonrpc": "2.0", "id": 3, "method": "tools/call",
         "params": {"name": "ready_scan", "arguments": {"project_path": app}}},
    ]
    stdin = "".join(json.dumps(r) + "\n" for r in requests)
    try:
        proc = subprocess.run([args.ready, "mcp"], input=stdin.encode(), capture_output=True, timeout=args.timeout)
    except subprocess.TimeoutExpired:
        sys.exit(f"::error::ready mcp did not exit within {args.timeout}s after stdin closed")
    if proc.stderr:
        sys.stderr.write(proc.stderr.decode(errors="replace"))
    if proc.returncode != 0:
        sys.exit(f"::error::ready mcp exited with code {proc.returncode}")

    failures = []
    responses = {}
    for n, line in enumerate(proc.stdout.decode("utf-8").splitlines(), 1):
        if not line.strip():
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError as e:
            failures.append(f"stdout line {n} is not JSON ({e}): {line[:200]}")
            continue
        responses[msg.get("id")] = msg

    def result(rid, what):
        msg = responses.get(rid)
        if msg is None:
            failures.append(f"no response to {what}")
            return None
        if "result" not in msg:
            failures.append(f"{what} returned no result: {json.dumps(msg)[:500]}")
            return None
        return msg["result"]

    init = result(1, "initialize")
    if init is not None:
        if init.get("protocolVersion") != PROTOCOL:
            failures.append(f"initialize answered protocolVersion {init.get('protocolVersion')!r}, expected {PROTOCOL}")
        info = init.get("serverInfo") or {}
        print(f"initialize: {info.get('name')} {info.get('version')}, protocol {init.get('protocolVersion')}")

    listed = result(2, "tools/list")
    if listed is not None:
        names = {t.get("name") for t in listed.get("tools") or []}
        if not EXPECTED_TOOLS <= names:
            failures.append(f"tools/list is missing {sorted(EXPECTED_TOOLS - names)}")
        print(f"tools/list: {', '.join(sorted(names))}")

    call = result(3, "tools/call ready_scan")
    if call is not None:
        if call.get("isError"):
            text = (call.get("content") or [{}])[0].get("text", "")
            failures.append(f"ready_scan returned isError: {text[:500]}")
        sc = call.get("structuredContent") or {}
        for key in ("project", "app", "packages", "totals", "plan"):
            if key not in sc:
                failures.append(f"ready_scan structuredContent has no {key!r}")
        if not (call.get("content") or [{}])[0].get("text"):
            failures.append("ready_scan returned no text content")
        errors = [p.get("name") for p in sc.get("packages") or [] if p.get("error")]
        if errors:
            failures.append(f"ready_scan package errors: {errors}")
        totals = sc.get("totals") or {}
        print(f"tools/call ready_scan: {totals.get('packages')} packages, {totals.get('plugins')} plugins, "
              f"{len(sc.get('plan') or [])} plan steps")

    # A notification must never get a response.
    extra = set(responses) - {1, 2, 3}
    if extra:
        failures.append(f"unexpected responses with ids {sorted(extra, key=str)}")

    for f in failures:
        print(f"::error::{f}")
    if failures:
        sys.exit(1)
    print("all MCP checks passed")


if __name__ == "__main__":
    main()
