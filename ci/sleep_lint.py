#!/usr/bin/env python3
"""No fixed sleeps in test code (docs/testing-rules.md, rule 3).

Scans product test code: Rust under crates/ and xtask/ (files in tests/ or benches/, tests.rs,
and everything after the first #[cfg(test)] in a source file) and JS tests under hub/.
Files listed in ci/sleep-allowlist.txt are exempt; that list may only shrink (--base REF fails
when a line was added compared with REF).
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
    re.compile(r"\.timer\s*\(\s*" + DUR),
]
JS = [
    re.compile(r"\bsetTimeout\s*\(.*,\s*\d"),
    re.compile(r"\bsleep\s*\(\s*\d"),
]
JS_TEST = re.compile(r"\.test\.(?:js|mjs|cjs|ts)$")


def tracked(root):
    out = subprocess.run(["git", "ls-files"], cwd=root, check=True, capture_output=True, text=True)
    return out.stdout.splitlines()


def is_rust_scope(p):
    return p.endswith(".rs") and (p.startswith("crates/") or p.startswith("xtask/"))


def is_js_scope(p):
    return p.startswith("hub/") and JS_TEST.search(p) is not None


def whole_file_is_test(p):
    parts = p.split("/")
    return "tests" in parts[:-1] or "benches" in parts[:-1] or parts[-1] == "tests.rs"


def scan_text(path, text):
    hits = []
    pats = JS if is_js_scope(path) else RUST
    in_test = is_js_scope(path) or whole_file_is_test(path)
    for no, line in enumerate(text.splitlines(), 1):
        if not in_test and line.strip().startswith("#[cfg(test)]"):
            in_test = True
        if not in_test:
            continue
        code = line.split("//", 1)[0] if pats is RUST else line
        if any(p.search(code) for p in pats):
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
    prev = set()
    if old.returncode == 0:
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
