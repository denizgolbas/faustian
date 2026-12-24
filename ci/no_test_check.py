#!/usr/bin/env python3
"""'No test, no merge': a PR that changes product source must also change or add a test.

Product source: crates/*/src/**/*.rs, xtask/src/**/*.rs, hub/**/*.js (not *.test.*).
A test change is: a file under crates/*/tests/ or xtask/tests/, a hub/**/*.test.* file, or an
added line in a source file with #[test], #[cfg(test)], #[gpui::test], #[tokio::test] or proptest!.
Escape hatch: the label `no-test-needed`, set by a human (the workflow checks who set it), plus a
line `No-test reason: <text>` in the PR body.
"""
import argparse
import os
import re
import subprocess
import sys

SRC = re.compile(r"^(?:crates/[^/]+/src/.+\.rs|xtask/src/.+\.rs|hub/.+\.(?:js|mjs|cjs))$")
TESTFILE = re.compile(r"^(?:crates/[^/]+/tests/.+|xtask/tests/.+|hub/.+\.test\.(?:js|mjs|cjs))$")
ADDED_TEST = re.compile(r"^\+.*(?:#\[(?:test|cfg\(test\)|gpui::test|tokio::test)\]|proptest!)")
REASON = re.compile(r"^\s*No-test reason:\s*\S", re.I | re.M)


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def classify(changed, diff_for):
    """changed: list of (status, path). diff_for(path) -> unified diff text."""
    src = [p for s, p in changed if SRC.match(p) and not re.search(r"\.test\.", p) and s != "D"]
    if not src:
        return [], True
    for s, p in changed:
        if TESTFILE.match(p):
            return src, True
    for p in src:
        if any(ADDED_TEST.match(l) for l in diff_for(p).splitlines()):
            return src, True
    return src, False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--head", default="HEAD")
    ap.add_argument("--label-by-human", action="store_true", help="no-test-needed label is set, by a human")
    a = ap.parse_args()
    rng = f"{a.base}...{a.head}"
    changed = []
    for line in git("diff", "--name-status", "--no-renames", rng).splitlines():
        s, p = line.split("\t", 1)
        changed.append((s, p))
    src, ok = classify(changed, lambda p: git("diff", "-U0", rng, "--", p))
    if ok:
        print("no-test check: ok" + ("" if src else " (no product source changed)"))
        return 0
    if a.label_by_human:
        if REASON.search(os.environ.get("PR_BODY", "")):
            print("no-test check: ok, waived by label `no-test-needed` with a reason")
            return 0
        print("ERROR: label `no-test-needed` is set, but the PR body has no line 'No-test reason: <text>'.")
        return 1
    print("ERROR: product source changed and no test was added or changed:")
    for p in src:
        print(f"  {p}")
    print("Add a test in the same PR (docs/testing-rules.md rule 1), or ask a human to set the label\n"
          "`no-test-needed` and write 'No-test reason: ...' in the PR body.")
    return 1


if __name__ == "__main__":
    sys.exit(main())
