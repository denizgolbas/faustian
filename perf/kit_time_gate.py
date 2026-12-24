#!/usr/bin/env python3
"""T1 coarse time check for the jb9f44 measurement kit (criterion), head against base.

    kit_time_gate.py BASE_CRITERION_DIR HEAD_CRITERION_DIR [--pct 50]

Each directory is a copy of target/criterion/s4 (one folder per scenario, with
new/estimates.json). Fails (exit 1) when a scenario's median is more than --pct % above the
base. Scenarios present on one side only are listed, not failed.
"""
import argparse
import json
import os
import sys


def medians(root):
    out = {}
    for name in sorted(os.listdir(root)):
        p = os.path.join(root, name, "new", "estimates.json")
        if os.path.isfile(p):
            with open(p, encoding="utf-8") as f:
                out[name] = json.load(f)["median"]["point_estimate"]
    return out


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("base")
    ap.add_argument("head")
    ap.add_argument("--pct", type=float, default=50.0)
    a = ap.parse_args(argv)
    base, head = medians(a.base), medians(a.head)
    failed = []
    print("| scenario | base batch median (ns) | head (ns) | change |")
    print("|---|---:|---:|---:|")
    for n, h in head.items():
        b = base.get(n)
        if not b:
            print(f"| {n} | — | {h:,.0f} | new |")
            continue
        change = (h - b) / b * 100
        if change > a.pct:
            failed.append(f"{n}: {change:+.1f} % (gate +{a.pct:g} %)")
        print(f"| {n} | {b:,.0f} | {h:,.0f} | {change:+.1f} % |")
    print()
    if failed:
        print("**FAILED:**")
        for f in failed:
            print(f"- {f}")
        return 1
    print(f"No scenario more than +{a.pct:g} % above the base (hosted runner: coarse check only).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
