#!/usr/bin/env python3
"""The tests a pull request added or changed, as a nextest filter (ci-pr-full's stress job).

  changed_tests.py BASE      prints a nextest filter expression, or an empty line when no test
                             changed; why each test was taken, or why none was, goes to stderr

A test is a function under a `#[test]`-like attribute (`#[test]`, `#[tokio::test]`, ...) in a .rs
file under crates/ of the root workspace. Each .rs file the pull request changes (since the merge
base of BASE and HEAD; renames followed) is read at both ends and its tests compared by name, with
comments and white space left out:
  - a test that is new (or has a new name) or whose code differs is taken;
  - a test whose only change is in comments or spacing is not; a deleted test is gone;
  - when the file's other test code differs (a helper: everything outside the test functions in a
    file under tests/, benches/ or examples/, or inside a `#[cfg(test)]` module elsewhere), every
    test of the file is taken: rather too many than none.
Each one becomes `(package(<crate>) & test(/(^|::)<name>$/))`. Function and module ends are found
by counting braces outside strings, characters and comments; that is enough for test code.
Standard library only.
"""
import os
import re
import subprocess
import sys

ATTR = re.compile(r"^\s*#\[\s*(?:[A-Za-z_][\w:]*::)?test\s*(?:\(.*\))?\s*\]")
FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([A-Za-z_]\w*)")
CFG_TEST = re.compile(r"^\s*#\[\s*cfg\s*\(\s*test\s*\)\s*\]")
MOD = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+\w+\s*\{")
TEST_DIRS = ("tests", "benches", "examples")
CHAR = re.compile(r"'(\\.|[^\\'])'")


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def changed_files(base):
    """[(old path or None, new path)] of the .rs files under crates/ changed since the merge base;
    deleted files are left out."""
    out = []
    diff = git("diff", "--name-status", "-M", "--no-color", f"{base}...HEAD", "--", "crates")
    for line in diff.splitlines():
        cols = line.split("\t")
        kind = cols[0][:1]
        if kind == "D":
            continue
        if kind in "RC":
            old, new = cols[1], cols[2]
        else:
            old, new = (None if kind == "A" else cols[1]), cols[1]
        if new.endswith(".rs"):
            out.append((old, new))
    return out


def text_at(rev, path):
    if path is None:
        return ""
    r = subprocess.run(["git", "show", f"{rev}:{path}"], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else ""


def strip(line, state, keep_strings=False):
    """The line without comments, and without strings and characters unless `keep_strings` (then
    without the white space outside them instead); `state` carries a block comment or a string across lines ({"block": depth, "string": bool})."""
    out, i = [], 0
    while i < len(line):
        c, nxt = line[i], line[i + 1:i + 2]
        if state["block"]:
            if c == "*" and nxt == "/":
                state["block"] -= 1
                i += 2
            elif c == "/" and nxt == "*":
                state["block"] += 1
                i += 2
            else:
                i += 1
        elif state["string"]:
            step = 2 if c == "\\" else 1
            if keep_strings:
                out.append(line[i:i + step])
            if c == '"':
                state["string"] = False
            i += step
        elif c == "/" and nxt == "/":
            break
        elif c == "/" and nxt == "*":
            state["block"] = 1
            i += 2
        elif c == '"':
            state["string"] = True
            if keep_strings:
                out.append(c)
            i += 1
        elif c == "'" and (m := CHAR.match(line[i:i + 4])):
            if keep_strings:
                out.append(m.group(0))
            i += len(m.group(0))
        else:
            if not (keep_strings and c.isspace()):
                out.append(c)
            i += 1
    return "".join(out)


def block_end(lines, start):
    """The index of the line that closes the first `{` at or after line index `start`."""
    depth, state, k, opened = 0, {"block": 0, "string": False}, start, False
    while k < len(lines):
        c = strip(lines[k], state)
        depth += c.count("{") - c.count("}")
        opened = opened or "{" in c
        if opened and depth <= 0:
            return k
        k += 1
    return len(lines) - 1


def tests_in(text):
    """[(name, first line, last line)] of the test functions in `text` (lines from 1); the first
    line is the first attribute's."""
    lines = text.splitlines()
    found, i = [], 0
    while i < len(lines):
        if not ATTR.match(lines[i]):
            i += 1
            continue
        j = i
        while j < len(lines) and not FN.match(lines[j]):
            j += 1
        if j == len(lines):
            break
        k = block_end(lines, j)
        found.append((FN.match(lines[j]).group(1), i + 1, k + 1))
        i = k + 1
    return found


def test_spans(path, lines):
    """[(first, last)] line indexes of the file's test code: all of it in a test directory, else
    each `#[cfg(test)]` module."""
    if any(p in TEST_DIRS for p in path.split("/")[2:-1]):
        return [(0, len(lines) - 1)] if lines else []
    spans, i = [], 0
    while i < len(lines):
        if CFG_TEST.match(lines[i]):
            j = i + 1
            while j < len(lines) and lines[j].strip().startswith("#["):
                j += 1
            if j < len(lines) and MOD.match(lines[j]):
                k = block_end(lines, j)
                spans.append((i, k))
                i = k + 1
                continue
        i += 1
    return spans


def code(lines):
    """`lines` without comments and white space, strings kept: what a change must touch to count."""
    state = {"block": 0, "string": False}
    return "".join(strip(l, state, keep_strings=True) for l in lines)


def parts(path, text):
    """({test name: its code}, the code of the file's other test code)."""
    lines = text.splitlines()
    tests = tests_in(text)
    by_name = {n: code(lines[a - 1:b]) for n, a, b in tests}
    rest = set()
    for a, b in test_spans(path, lines):
        rest.update(range(a, b + 1))
    for _, a, b in tests:
        rest.difference_update(range(a - 1, b))
    return by_name, code(lines[i] for i in sorted(rest))


def crate_of(path):
    """The package name of the crate `path` is in (crates/<dir>/...), or None for a crate that is
    its own workspace (not in the root workspace's nextest run)."""
    manifest = os.path.join("crates", path.split("/")[1], "Cargo.toml")
    if not os.path.isfile(manifest):
        return None
    text = open(manifest, encoding="utf-8").read()
    if re.search(r"^\[workspace\]", text, re.M):
        return None
    m = re.search(r'^name\s*=\s*"([^"]+)"', text, re.M)
    return m.group(1) if m else None


def changed_tests(base, say=lambda s: None):
    """[(crate, test name)], sorted; `say` gets a line per file on why."""
    mb = git("merge-base", base, "HEAD").strip()
    files = changed_files(base)
    if not files:
        say("no .rs file under crates/ changed (deleted files aside)")
    picked = set()
    for old, new in files:
        crate = crate_of(new)
        if not crate:
            say(f"{new}: its crate is not in the root workspace, left out")
            continue
        before, before_rest = parts(old or new, text_at(mb, old))
        after, after_rest = parts(new, text_at("HEAD", new))
        if not after:
            say(f"{new}: has no tests")
            continue
        if after_rest != before_rest:
            say(f"{new}: test code outside its tests changed, all {len(after)} of its tests taken")
            picked.update((crate, n) for n in after)
            continue
        took = [n for n, c in after.items() if before.get(n) != c]
        for n in took:
            say(f"{new}: {n} {'is new' if n not in before else 'changed'}")
        if not took:
            say(f"{new}: none of its {len(after)} tests changed beyond comments or spacing")
        picked.update((crate, n) for n in took)
    return sorted(picked)


def filter_of(tests):
    return " | ".join(f"(package({c}) & test(/(^|::){n}$/))" for c, n in tests)


def main(argv):
    if len(argv) != 2:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    tests = changed_tests(argv[1], say=lambda s: print(s, file=sys.stderr))
    if not tests:
        print("no test changed: the stress steps are skipped", file=sys.stderr)
    print(filter_of(tests))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
