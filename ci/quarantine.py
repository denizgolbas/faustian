#!/usr/bin/env python3
"""quarantine.toml: flaky tests that do not block, with an owner and a 7-day limit.

  quarantine.py check [--expire]   validate the file; --expire also fails on entries older than 7 days
  quarantine.py skip               nextest filter expression that leaves quarantined tests out
  quarantine.py report OUT_DIR junit.xml ...   one row per quarantined test: pass, FAIL or not run, days left
  quarantine.py only               nextest filter expression that selects only quarantined tests

Format is a TOML subset: repeated [[test]] tables with string keys name, owner, since, reason.
Limits (plan/10 §7.3 rule 8): at most 10 entries, 7 days each, and a quarantined test must not be
named under acceptance/ (it cannot be the proof of a parity row or a gate item).
"""
import datetime
import os
import re
import sys

import json
import xml.etree.ElementTree as ET

ROOT = os.environ.get("QUARANTINE_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MAX_ENTRIES = 10
MAX_DAYS = 7
KEYS = ("name", "owner", "since", "reason")


def parse(text):
    entries, cur = [], None
    for no, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line == "[[test]]":
            cur = {"_line": no}
            entries.append(cur)
            continue
        m = re.match(r'^(\w+)\s*=\s*"((?:[^"\\]|\\.)*)"\s*(?:#.*)?$', line)
        if not m or cur is None:
            raise ValueError(f"quarantine.toml:{no}: cannot read line: {raw}")
        cur[m.group(1)] = m.group(2).replace('\\"', '"').replace("\\\\", "\\")
    return entries


def load(root=ROOT):
    path = os.path.join(root, "quarantine.toml")
    if not os.path.exists(path):
        return []
    return parse(open(path, encoding="utf-8").read())


def check(entries, today, expire, acceptance_text=""):
    errs = []
    if len(entries) > MAX_ENTRIES:
        errs.append(f"{len(entries)} quarantined tests; the limit is {MAX_ENTRIES}")
    seen = set()
    for e in entries:
        where = f"quarantine.toml:{e['_line']}"
        for k in KEYS:
            if not e.get(k):
                errs.append(f"{where}: missing '{k}'")
        name = e.get("name", "")
        if name in seen:
            errs.append(f"{where}: '{name}' listed twice")
        seen.add(name)
        if re.search(r'["()&|!]', name):
            errs.append(f"{where}: unsupported characters in name '{name}'")
        try:
            since = datetime.date.fromisoformat(e.get("since", ""))
        except ValueError:
            errs.append(f"{where}: 'since' must be YYYY-MM-DD")
            continue
        age = (today - since).days
        if age < 0:
            errs.append(f"{where}: 'since' is in the future")
        if expire and age > MAX_DAYS:
            errs.append(f"{where}: '{name}' has been quarantined {age} days (limit {MAX_DAYS}); fix it or delete it with a human's approval")
        if name and name in acceptance_text:
            errs.append(f"{where}: '{name}' is named under acceptance/; a quarantined test cannot prove a parity row or gate item")
    return errs


def acceptance_blob(root=ROOT):
    parts = []
    for d, _, files in os.walk(os.path.join(root, "acceptance")):
        for f in files:
            if f.endswith((".yaml", ".yml", ".md", ".json")):
                parts.append(open(os.path.join(d, f), encoding="utf-8", errors="replace").read())
    return "\n".join(parts)


def one(name):
    """'binary_id test_name' (as `cargo nextest list` prints it) or just 'test_name'."""
    if " " in name:
        binary, test = name.split(None, 1)
        return f"(binary_id(={binary}) & test(={test.strip()}))"
    return f"test(={name})"


def expr(entries):
    return " | ".join(one(e["name"]) for e in entries)


def results(junit_paths):
    """{(classname, name): 'pass'|'fail'} from nextest JUnit files."""
    out = {}
    for path in junit_paths:
        if not os.path.exists(path):
            continue
        for case in ET.parse(path).getroot().iter("testcase"):
            bad = any(c.tag in ("failure", "error") for c in case)
            out[(case.get("classname", ""), case.get("name", ""))] = "fail" if bad else "pass"
    return out


def report_rows(entries, res, today):
    rows = []
    for e in entries:
        binary, _, test = e["name"].rpartition(" ") if " " in e["name"] else ("", "", e["name"])
        hits = [v for (c, n), v in res.items() if n == test and (not binary or c == binary)]
        status = "not run" if not hits else ("FAIL" if "fail" in hits else "pass")
        try:
            left = MAX_DAYS - (today - datetime.date.fromisoformat(e["since"])).days
        except (KeyError, ValueError):
            left = None
        rows.append({"name": e["name"], "owner": e.get("owner", ""), "status": status, "days_left": left,
                     "reason": e.get("reason", "")})
    return rows


def render_rows(rows):
    if not rows:
        return "### Quarantine: empty\n"
    lines = ["### Quarantine", "", "| test | status | days left | owner |", "|---|---|---|---|"]
    for r in rows:
        lines.append(f"| `{r['name']}` | {r['status']} | {r['days_left']} | {r['owner']} |")
    return "\n".join(lines) + "\n"


def main(argv):
    cmd = argv[1] if len(argv) > 1 else "check"
    try:
        entries = load()
    except ValueError as err:
        print(f"ERROR {err}")
        return 1
    if cmd == "check":
        errs = check(entries, datetime.date.today(), "--expire" in argv, acceptance_blob())
        for e in errs:
            print(f"ERROR {e}")
        print(f"quarantine: {len(entries)} entr{'y' if len(entries) == 1 else 'ies'}, {'FAILED' if errs else 'ok'}")
        return 1 if errs else 0
    if cmd == "skip":
        print(f"not ({expr(entries)})" if entries else "all()")
        return 0
    if cmd == "only":
        print(f"({expr(entries)})" if entries else "none()")
        return 0
    if cmd == "report" and len(argv) >= 3:
        rows = report_rows(entries, results(argv[3:]), datetime.date.today())
        md = render_rows(rows)
        print(md)
        os.makedirs(argv[2], exist_ok=True)
        open(os.path.join(argv[2], "quarantine.json"), "w").write(json.dumps(rows, indent=2))
        open(os.path.join(argv[2], "quarantine.md"), "w").write(md)
        if os.environ.get("GITHUB_STEP_SUMMARY"):
            open(os.environ["GITHUB_STEP_SUMMARY"], "a").write(md)
        return 0
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
