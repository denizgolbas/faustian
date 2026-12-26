#!/usr/bin/env python3
"""The tests a pull request added or changed, as a nextest filter (ci-pr-full's stress job).

  changed_tests.py BASE      prints a nextest filter expression, or nothing when no test changed

A test is a function under a `#[test]`-like attribute (`#[test]`, `#[tokio::test]`, ...) in a .rs
file under crates/ of the root workspace; it changed when a line of its body or of its attributes
is among the lines `git diff BASE...HEAD` adds or changes. Each one becomes
`(package(<crate>) & test(/(^|::)<name>$/))`. The function's end is found by counting braces,
leaving out strings, characters and comments; that is enough for test code. Standard library only.
"""
import os
import re
import subprocess
import sys

ATTR = re.compile(r"^\s*#\[\s*(?:[A-Za-z_][\w:]*::)?test\s*(?:\(.*\))?\s*\]")
FN = re.compile(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([A-Za-z_]\w*)")
HUNK = re.compile(r"^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@")


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, text=True, check=True).stdout


def changed_lines(base):
    """{path: set of new-file line numbers added or changed}, for .rs files under crates/."""
    out, path = {}, None
    for line in git("diff", "-U0", "--no-color", f"{base}...HEAD", "--", "crates").splitlines():
        if line.startswith("+++ "):
            name = line[4:]
            path = name[2:] if name.startswith("b/") and name.endswith(".rs") else None
        elif path and (m := HUNK.match(line)):
            start, count = int(m.group(1)), int(m.group(2) if m.group(2) is not None else 1)
            out.setdefault(path, set()).update(range(start, start + count))
    return out


def strip(line, state):
    """The line without strings, characters and comments; `state` carries a block comment or a
    string across lines ({"block": depth, "string": bool})."""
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
            if c == "\\":
                i += 2
            elif c == '"':
                state["string"] = False
                i += 1
            else:
                i += 1
        elif c == "/" and nxt == "/":
            break
        elif c == "/" and nxt == "*":
            state["block"] = 1
            i += 2
        elif c == '"':
            state["string"] = True
            i += 1
        elif c == "'" and re.match(r"'(\\.|[^\\'])'", line[i:i + 4]):
            i += len(re.match(r"'(\\.|[^\\'])'", line[i:i + 4]).group(0))
        else:
            out.append(c)
            i += 1
    return "".join(out)


def tests_in(text):
    """[(name, first line, last line)] of the test functions in `text` (lines from 1); the first
    line is the first attribute's."""
    lines = text.splitlines()
    found, i = [], 0
    while i < len(lines):
        if not ATTR.match(lines[i]):
            i += 1
            continue
        first = i
        j = i
        while j < len(lines) and not FN.match(lines[j]):
            j += 1
        if j == len(lines):
            break
        name = FN.match(lines[j]).group(1)
        depth, state, k, opened = 0, {"block": 0, "string": False}, j, False
        while k < len(lines):
            code = strip(lines[k], state)
            depth += code.count("{") - code.count("}")
            opened = opened or "{" in code
            if opened and depth <= 0:
                break
            k += 1
        found.append((name, first + 1, k + 1))
        i = k + 1
    return found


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


def changed_tests(base):
    picked = []
    for path, lines in sorted(changed_lines(base).items()):
        if not os.path.isfile(path):
            continue
        crate = crate_of(path)
        if not crate:
            continue
        for name, first, last in tests_in(open(path, encoding="utf-8").read()):
            if any(first <= n <= last for n in lines):
                picked.append((crate, name))
    return sorted(set(picked))


def filter_of(tests):
    return " | ".join(f"(package({c}) & test(/(^|::){n}$/))" for c, n in tests)


def main(argv):
    if len(argv) != 2:
        print(__doc__.strip().splitlines()[2].strip(), file=sys.stderr)
        return 2
    tests = changed_tests(argv[1])
    for c, n in tests:
        print(f"changed test: {c} {n}", file=sys.stderr)
    print(filter_of(tests))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
