#!/usr/bin/env python3
"""No fixed sleeps in test code (docs/testing-rules.md, rule 3).

Scans product test code: Rust under crates/ and xtask/ (files in tests/ or benches/, tests.rs,
and everything after the first #[cfg(test)] in a source file) and JS tests under hub/.
Files listed in ci/sleep-allowlist.txt are exempt; that list may only shrink (--base REF fails
when a line was added compared with REF).

A sleep that really needs time (a fake server that throttles on purpose, a "nothing happens while
paused" check) carries a reason in a comment on the same line or the line above:
    // sleep-ok: the fake server throttles on purpose
The reason must have at least 8 characters; a bare `sleep-ok:` does not count.
"""
import argparse
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ALLOWLIST = "ci/sleep-allowlist.txt"
DUR = r"(?:std::time::|core::time::|time::)?Duration::from_\w+\(\s*\d"
RUST = [
    re.compile(r"\bthread::sleep\s*\("),
    re.compile(r"\btime::sleep(?:_until)?\s*\("),
    re.compile(r"\bsleep\s*\(\s*" + DUR),
    re.compile(r"\.timer\s*\(\s*(?:" + DUR + r"|[A-Z][A-Z0-9_]*\s*\))"),
    re.compile(r"\bTimer::after\s*\("),
]
# `use std::thread::sleep;` / `use tokio::time::{sleep, ..}` / `sleep as nap`: a bare call is a sleep.
SLEEP_IMPORT = re.compile(r"\buse\s+[\w:]*(?:thread|time)::(?:\{[^}]*\bsleep(?:\s+as\s+(\w+))?[^}]*\}|sleep(?:\s+as\s+(\w+))?)")
CFG_TEST = re.compile(r"^#\[cfg\((?!not\()(?:all|any)?\(?[^\]]*\btest\b")
TEST_HELPER = re.compile(r"(?:^|/)(?:test_?utils?|test_?support|test_?helpers?|testing)\.rs$|/(?:testutils?|testing)/")
JS = [
    re.compile(r"\bsetTimeout\s*\(.*,\s*[\w.]+\s*\)"),
    re.compile(r"\bsleep\s*\(\s*\d"),
]
SLEEP_OK = re.compile(r"(?://|/\*)\s*sleep-ok:\s*\S.{6,}")
JS_TEST = re.compile(r"(?:\.test\.(?:js|mjs|cjs|ts)$|/(?:helpers?|test-?utils?)\.(?:js|mjs|cjs|ts)$)")


def tracked(root):
    out = subprocess.run(["git", "ls-files"], cwd=root, check=True, capture_output=True, text=True)
    return out.stdout.splitlines()


def is_rust_scope(p):
    return p.endswith(".rs") and (p.startswith("crates/") or p.startswith("xtask/"))


def is_js_scope(p):
    return p.startswith("hub/") and JS_TEST.search(p) is not None


def whole_file_is_test(p):
    parts = p.split("/")
    return ("tests" in parts[:-1] or "benches" in parts[:-1] or parts[-1] == "tests.rs"
            or TEST_HELPER.search(p) is not None)


def scan_text(path, text):
    hits = []
    pats = JS if is_js_scope(path) else RUST
    in_test = is_js_scope(path) or whole_file_is_test(path)
    if pats is RUST:
        pats = list(RUST)
        for m in SLEEP_IMPORT.finditer(text):
            for name in ("sleep", m.group(1), m.group(2)):
                if name:
                    pats.append(re.compile(r"(?<![\w:.])" + re.escape(name) + r"\s*\("))
    lines = text.splitlines()
    for no, line in enumerate(lines, 1):
        if not in_test and CFG_TEST.match(re.sub(r'"[^"]*"', '""', line.strip())):
            in_test = True
        if not in_test:
            continue
        code = line if is_js_scope(path) else line.split("//", 1)[0]
        if any(p.search(code) for p in pats):
            if SLEEP_OK.search(line) or (no > 1 and SLEEP_OK.search(lines[no - 2].strip())):
                continue
            hits.append((no, line.strip()))
    return hits


def read_allowlist(root):
    path = os.path.join(root, ALLOWLIST)
    if not os.path.exists(path):
        return set()
    entries = set()
    for raw in open(path, encoding="utf-8"):
        line = raw.split("#", 1)[0].strip()
        if line:
            entries.add(line)
    return entries


def allowlist_growth(root, base):
    cur = read_allowlist(root)
    old = subprocess.run(["git", "show", f"{base}:{ALLOWLIST}"], cwd=root, capture_output=True, text=True)
    if old.returncode != 0:
        return []  # the list is being introduced by this change; later changes may only shrink it
    prev = set()
    for raw in old.stdout.splitlines():
        line = raw.split("#", 1)[0].strip()
        if line:
            prev.add(line)
    return sorted(cur - prev)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=ROOT)
    ap.add_argument("--base", help="git ref to compare the allow-list with (it may only shrink)")
    a = ap.parse_args()
    bad = 0
    if a.base:
        for entry in allowlist_growth(a.root, a.base):
            print(f"ERROR {ALLOWLIST}: new allow-list entry '{entry}'. The list may only shrink; "
                  f"fix the sleep instead (docs/testing-rules.md rule 3).")
            bad += 1
    allow = read_allowlist(a.root)
    for p in tracked(a.root):
        if not (is_rust_scope(p) or is_js_scope(p)) or p in allow:
            continue
        full = os.path.join(a.root, p)
        if not os.path.isfile(full):
            continue
        for no, line in scan_text(p, open(full, encoding="utf-8", errors="replace").read()):
            print(f"ERROR {p}:{no}: fixed sleep in test code: {line}\n"
                  f"      Wait on a condition or use a fake clock (docs/testing-rules.md rule 3).")
            bad += 1
    if bad:
        print(f"sleep lint: {bad} problem(s)")
        return 1
    print("sleep lint: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
