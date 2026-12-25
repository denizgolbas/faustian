#!/usr/bin/env python3
"""T1 smoke gate (plan/09 §4): wall-time medians of the PR head against its base.

    compare_wall.py base.json head.json [--pct 50] [--min-abs 5]

Both files are faustian-bench/1 results of the same scenarios on the same runner. Fails (exit 1)
when a metric's p50 is more than --pct % and more than --min-abs (in the metric's own unit)
above the base. Hosted runners are too noisy for finer checks (plan/09 C3, C4), so the default
is the coarse +50 %. A gated metric that misses its budget gate also fails.
"""
import argparse
import sys

from common import metrics, regressed


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("base")
    ap.add_argument("head")
    ap.add_argument("--pct", type=float, default=50.0)
    ap.add_argument("--min-abs", type=float, default=5.0)
    a = ap.parse_args(argv)

    base, head = metrics(a.base), metrics(a.head)
    failed = []
    print("| scenario | metric | unit | base p50 | head p50 | change |")
    print("|---|---|---|---:|---:|---:|")
    for key in sorted(head):
        h = head[key]
        b = base.get(key)
        if h.get("pass") is False:
            failed.append(f"{key[0]} {key[1]}: p95 {h['p95']} misses the budget gate {h.get('gate')}")
        if b is None:
            print(f"| {key[0]} | {key[1]} | {h['unit']} | — | {h['p50']:.3f} | new |")
            continue
        change = (h["p50"] - b["p50"]) / b["p50"] * 100 if b["p50"] else 0.0
        if regressed(b["p50"], h["p50"], a.pct, a.min_abs):
            failed.append(f"{key[0]} {key[1]}: {b['p50']:.3f} → {h['p50']:.3f} {h['unit']} ({change:+.1f} %, gate +{a.pct:g} %)")
        print(f"| {key[0]} | {key[1]} | {h['unit']} | {b['p50']:.3f} | {h['p50']:.3f} | {change:+.1f} % |")
    print()
    if failed:
        print("**FAILED:**")
        for f in failed:
            print(f"- {f}")
        return 1
    print(f"No p50 more than +{a.pct:g} % (and +{a.min_abs:g} units) above the base.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
