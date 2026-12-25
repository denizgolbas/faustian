#!/usr/bin/env python3
"""'No test, no merge': a PR that changes product source must add or change a test in the same crate.

Product source: crates/<c>/src/**/*.rs, xtask/src/**/*.rs, hub/<d>/**/*.js (not *.test.*).
For each changed unit (crate or hub folder) the tests are read from the unit's files at the merge base
and at HEAD. Comments and string literals are stripped first, so a commented-out `#[test]` counts for
nothing. A Rust test is a `fn` carrying #[test] / #[tokio::test] / #[gpui::test] / #[rstest] /
#[proptest], or a `fn` inside `proptest! { }`; a non-empty file under tests/ without any such fn (a
`harness = false` binary) counts as one test for the whole file. A JS test is a test()/it() call.
Each test is (file, name, body hash). The check fails when, for a unit with changed source:
  - no test of that unit is new or changed, or
  - a test of that unit was removed (deleting or weakening tests needs a human; see the label below).
This is a token-level read, not a compile: cfg'd-out tests still count.
Escape hatch: the label `no-test-needed`, set by a human, plus a line `No-test reason: <text>` in the
PR body (the workflow reads the current labels from the API when the job runs).
"""
import argparse
import hashlib
import os
import re
import subprocess
import sys

SRC = re.compile(r"^(?:crates/([^/]+)/src/.+\.rs|(xtask)/src/.+\.rs|hub/([^/]+)/.+\.(?:js|mjs|cjs))$")
REASON = re.compile(r"^\s*No-test reason:\s*\S", re.I | re.M)
TEST_ATTR = re.compile(r"#\[\s*(?:test|tokio::test|gpui::test|rstest|proptest|async_std::test|wasm_bindgen_test)\b[^\]]*\]")
FN_NAME = re.compile(r"\bfn\s+([A-Za-z_]\w*)")
JS_TEST = re.compile(r"\b(?:test|it)(?:\.\w+)?\s*\(\s*(['\"`])(.*?)\1")
JS_FILE = re.compile(r"\.test\.(?:js|mjs|cjs)$")


def strip_rust(src):
    """Blank out comments, strings and char literals; keep length and newlines."""
    out, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i)); i = j
        elif src.startswith("/*", i):
            depth, j = 1, i + 2
            while j < n and depth:
                if src.startswith("/*", j): depth += 1; j += 2
                elif src.startswith("*/", j): depth -= 1; j += 2
                else: j += 1
            out.append(re.sub(r"[^\n]", " ", src[i:j])); i = j
        elif c == "r" and re.match(r'r#*"', src[i:i + 12]):
            m = re.match(r'r(#*)"', src[i:])
            end = src.find('"' + m.group(1), i + m.end())
            end = n if end < 0 else end + 1 + len(m.group(1))
            out.append(re.sub(r"[^\n]", " ", src[i:end])); i = end
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            j = min(j + 1, n)
            out.append(re.sub(r"[^\n]", " ", src[i:j])); i = j
        elif c == "'" and re.match(r"'(?:\\.[^']*|[^\\'])'", src[i:i + 12]):
            m = re.match(r"'(?:\\.[^']*|[^\\'])'", src[i:i + 12])
            out.append(" " * m.end()); i += m.end()
        else:
            out.append(c); i += 1
    return "".join(out)


def block_end(s, open_idx):
    depth = 0
    for k in range(open_idx, len(s)):
        if s[k] == "{": depth += 1
        elif s[k] == "}":
            depth -= 1
            if depth == 0:
                return k
    return len(s) - 1


def rust_tests(path, text):
    s = strip_rust(text)
    found = {}

    def add(name, body):
        found[(path, name)] = hashlib.sha1(re.sub(r"\s+", " ", body).encode()).hexdigest()

    for m in TEST_ATTR.finditer(s):
        f = FN_NAME.search(s, m.end())
        if not f:
            continue
        o = s.find("{", f.end())
        if o < 0:
            continue
        add(f.group(1), s[f.start():block_end(s, o) + 1])
    for m in re.finditer(r"\bproptest!\s*\{", s):
        o = m.end() - 1
        e = block_end(s, o)
        for f in FN_NAME.finditer(s, o, e):
            fo = s.find("{", f.end())
            if 0 < fo < e:
                add(f.group(1), s[f.start():block_end(s, fo) + 1])
    parts = path.split("/")
    if not found and "tests" in parts[:-1] and s.strip():
        add("(whole file)", s)
    return found


def js_tests(path, text):
    found = {}
    if not JS_FILE.search(path):
        return found
    h = hashlib.sha1(text.encode()).hexdigest()
    for m in JS_TEST.finditer(text):
        found[(path, m.group(2))] = h
    return found


def unit_of(path):
    m = SRC.match(path)
    if not m or JS_FILE.search(path):
        return None
    if m.group(1):
        return f"crates/{m.group(1)}"
    return "xtask" if m.group(2) else f"hub/{m.group(3)}"


def read_tests(files, show):
    tests = {}
    for p in files:
        if not (p.endswith(".rs") or JS_FILE.search(p)):
            continue
        text = show(p)
        if text is None:
            continue
        tests.update(rust_tests(p, text) if p.endswith(".rs") else js_tests(p, text))
    return tests


def evaluate(unit, base_files, head_files, base_show, head_show):
    """Returns (new_or_changed, removed) for one unit."""
    b = read_tests(base_files, base_show)
    h = read_tests(head_files, head_show)
    changed = sorted(k for k, v in h.items() if b.get(k) != v)
    removed = sorted(k for k in b if k not in h)
    return changed, removed


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--base", required=True)
    ap.add_argument("--head", default="HEAD")
    ap.add_argument("--label-by-human", action="store_true", help="no-test-needed label is set, by a human")
    a = ap.parse_args(argv)
    mb = git("merge-base", a.base, a.head).strip()
    changed = []
    for line in git("diff", "--name-status", "--no-renames", f"{mb}", a.head).splitlines():
        s, p = line.split("\t", 1)
        changed.append((s, p))
    units = sorted({u for s, p in changed if s != "D" for u in [unit_of(p)] if u})
    if not units:
        print("no-test check: ok (no product source changed)")
        return 0

    def show_at(ref):
        def f(p):
            r = subprocess.run(["git", "show", f"{ref}:{p}"], capture_output=True, text=True)
            return r.stdout if r.returncode == 0 else None
        return f

    problems = []
    for u in units:
        base_files = git("ls-tree", "-r", "--name-only", mb, "--", u).split()
        head_files = git("ls-tree", "-r", "--name-only", a.head, "--", u).split()
        ch, rm = evaluate(u, base_files, head_files, show_at(mb), show_at(a.head))
        if not ch:
            problems.append(f"{u}: source changed, but no test of this crate is new or changed")
        if rm:
            problems.append(f"{u}: test(s) removed: " + ", ".join(f"{f}::{n}" for f, n in rm))
        if ch:
            print(f"{u}: {len(ch)} new or changed test(s)")
    if not problems:
        print("no-test check: ok")
        return 0
    if a.label_by_human:
        if REASON.search(os.environ.get("PR_BODY", "")):
            print("no-test check: waived by label `no-test-needed` with a reason:")
            for p in problems:
                print(f"  {p}")
            return 0
        print("ERROR: label `no-test-needed` is set, but the PR body has no line 'No-test reason: <text>'.")
        return 1
    for p in problems:
        print(f"ERROR {p}")
    print("Add or change a test in the same crate (docs/testing-rules.md rules 1 and 4). A human may set the label\n"
          "`no-test-needed` (then re-run this job) and write 'No-test reason: ...' in the PR body.")
    return 1


if __name__ == "__main__":
    sys.exit(main())
