#!/usr/bin/env python3
"""Flaky-test report from nextest JUnit files (profile ci, retries = 2).

A test that failed and then passed on a retry has <flakyFailure>/<flakyError> children in the
JUnit file. The run stays green; this prints a Markdown report (for $GITHUB_STEP_SUMMARY) and
writes flaky.json. Usage: flake_report.py OUT_DIR junit.xml [junit.xml ...]
"""
import json
import os
import sys
import xml.etree.ElementTree as ET


def flaky_tests(paths):
    found = []
    for path in paths:
        if not os.path.exists(path):
            continue
        for case in ET.parse(path).getroot().iter("testcase"):
            tries = [c for c in case if c.tag in ("flakyFailure", "flakyError")]
            if tries:
                found.append({
                    "test": f"{case.get('classname', '')} {case.get('name', '')}".strip(),
                    "failed_attempts": len(tries),
                    "message": (tries[0].get("message") or tries[0].get("type") or "")[:300],
                })
    return sorted(found, key=lambda f: f["test"])


def render(found, label):
    if not found:
        return f"### Flaky tests ({label}): none\n"
    lines = [f"### Flaky tests ({label}): {len(found)}", "",
             "These passed only on a retry. The run is green; each one needs a fix or a place in quarantine.toml.", "",
             "| test | failed attempts | first failure |", "|---|---|---|"]
    for f in found:
        lines.append(f"| `{f['test']}` | {f['failed_attempts']} | {f['message'].replace('|', '/')} |")
    return "\n".join(lines) + "\n"


def main(argv):
    if len(argv) < 3:
        print(__doc__)
        return 2
    out, paths = argv[1], argv[2:]
    os.makedirs(out, exist_ok=True)
    found = flaky_tests(paths)
    label = os.environ.get("FLAKE_LABEL", "this run")
    md = render(found, label)
    print(md)
    open(os.path.join(out, "flaky.json"), "w").write(json.dumps(found, indent=2))
    open(os.path.join(out, "flaky.md"), "w").write(md)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        open(summary, "a").write(md)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
