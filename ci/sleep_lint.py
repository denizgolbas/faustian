#!/usr/bin/env python3
"""No fixed sleeps in test code (docs/testing-rules.md, rule 3).

Scans product test code: Rust under crates/ and xtask/ (files in tests/ or benches/, tests.rs,
and everything after the first #[cfg(test)] in a source file) and JS tests under hub/.
Files listed in ci/sleep-allowlist.txt are exempt; that list may only shrink (--base REF fails
when a line was added compared with REF).

A sleep that really needs time (a fake server that throttles on purpose, a "nothing happens while
paused" check) carries a reason in a comment:
    tokio::time::sleep(d).await; // sleep-ok: the fake server throttles on purpose
    // sleep-ok: the fake server throttles on purpose      <- a comment line of its own, directly above
The marker counts only (a) in the comment at the end of the sleep's own line, or (b) on the line
directly above when that line is only a comment. The reason has at least 8 characters and at least two
words with letters. Every honoured marker is printed as `file:line: reason` with a total; with --base
the markers a change adds are listed again (log and step summary) so a reviewer sees them.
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
SLEEP_OK = re.compile(r"sleep-ok:(.*)$")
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


def split_line(line, js, in_block):
    """Split one line into (code, lead, tail, in_block).

    `code` is the line without comments (a block comment becomes one space, so `/**/sleep(..)` still
    shows the sleep); `lead` is comment text before the first code character, `tail` comment text after
    it. Only `//` ends the code part; a `/*` is skipped up to its `*/`, which may be on a later line
    (`in_block` carries that over). String literals are respected.
    """
    quotes = "\"'`" if js else "\""
    code, lead, tail = [], [], []
    q = None
    i = 0
    while i < len(line):
        if in_block:
            end = line.find("*/", i)
            text = line[i:] if end < 0 else line[i:end]
            (tail if "".join(code).strip() else lead).append(text)
            if end < 0:
                return "".join(code), " ".join(lead), " ".join(tail), True
            in_block = False
            code.append(" ")
            i = end + 2
            continue
        c = line[i]
        if q:
            code.append(c)
            if c == "\\" and i + 1 < len(line):
                code.append(line[i + 1])
                i += 1
            elif c == q:
                q = None
        elif c in quotes:
            q = c
            code.append(c)
        elif line.startswith("//", i):
            (tail if "".join(code).strip() else lead).append(line[i + 2:])
            return "".join(code), " ".join(lead), " ".join(tail), False
        elif line.startswith("/*", i):
            in_block = True
            i += 2
            continue
        else:
            code.append(c)
        i += 1
    return "".join(code), " ".join(lead), " ".join(tail), False


def marker_reason(comment):
    """The reason of a valid `sleep-ok:` marker in a comment, else None."""
    m = SLEEP_OK.search(comment)
    if not m:
        return None
    reason = m.group(1).strip()
    words = [w for w in reason.split() if any(ch.isalpha() for ch in w)]
    if len(reason) >= 8 and len(words) >= 2:
        return reason
    return None


def scan(path, text):
    """(hits, markers): sleeps that fail, and honoured markers as (line, reason)."""
    hits, markers = [], []
    js = is_js_scope(path)
    pats = JS if js else RUST
    in_test = js or whole_file_is_test(path)
    if pats is RUST:
        pats = list(RUST)
        for m in SLEEP_IMPORT.finditer(text):
            for name in ("sleep", m.group(1), m.group(2)):
                if name:
                    pats.append(re.compile(r"(?<![\w:.])" + re.escape(name) + r"\s*\("))
    lines = text.splitlines()
    parsed, in_block = [], False
    for line in lines:
        code, lead, tail, in_block = split_line(line, js, in_block)
        parsed.append((code, lead, tail))
    for no, line in enumerate(lines, 1):
        if not in_test and CFG_TEST.match(re.sub(r'"[^"]*"', '""', line.strip())):
            in_test = True
        if not in_test:
            continue
        code, lead, tail = parsed[no - 1]
        if not any(p.search(code) for p in pats):
            continue
        # (a) a comment after the sleep's code on its own line, or (b) a comment-only line directly above
        reason = marker_reason(tail) if tail else None
        if reason is None and no > 1:
            above_code, above_lead, above_tail = parsed[no - 2]
            if not above_code.strip():
                reason = marker_reason(above_lead + " " + above_tail)
        if reason:
            markers.append((no, reason))
        else:
            hits.append((no, line.strip()))
    return hits, markers


def scan_text(path, text):
    return scan(path, text)[0]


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


def base_reasons(root, base, path):
    old = subprocess.run(["git", "show", f"{base}:{path}"], cwd=root, capture_output=True, text=True)
    if old.returncode != 0:
        return []
    return [r for _, r in scan(path, old.stdout)[1]]


def report_markers(a, markers):
    """Print every honoured `sleep-ok` marker with its reason, and (with --base) the ones this change adds."""
    out = [f"sleep-ok markers honoured: {len(markers)}"]
    out += [f"  {p}:{no}: {reason}" for p, no, reason in markers]
    added = []
    if a.base:
        seen = {}
        for p, no, reason in markers:
            if p not in seen:
                seen[p] = list(base_reasons(a.root, a.base, p))
            if reason in seen[p]:
                seen[p].remove(reason)
            else:
                added.append((p, no, reason))
        out.append(f"sleep-ok markers added by this change: {len(added)}")
        out += [f"  {p}:{no}: {reason}" for p, no, reason in added]
    print("\n".join(out))
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write("### sleep-ok markers\n\n" + "\n".join(
                ("- " + l.strip()) if l.startswith("  ") else l + "\n" for l in out) + "\n")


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
    all_markers = []
    for p in tracked(a.root):
        if not (is_rust_scope(p) or is_js_scope(p)) or p in allow:
            continue
        full = os.path.join(a.root, p)
        if not os.path.isfile(full):
            continue
        text = open(full, encoding="utf-8", errors="replace").read()
        found, marks = scan(p, text)
        all_markers += [(p, no, reason) for no, reason in marks]
        for no, line in found:
            print(f"ERROR {p}:{no}: fixed sleep in test code: {line}\n"
                  f"      Wait on a condition or use a fake clock (docs/testing-rules.md rule 3).")
            bad += 1
    report_markers(a, all_markers)
    if bad:
        print(f"sleep lint: {bad} problem(s)")
        return 1
    print("sleep lint: ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
