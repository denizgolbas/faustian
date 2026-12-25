#!/usr/bin/env python3
"""T2 nightly gate (plan/09 §4): this night's results against the budget and a rolling baseline.

    t2_history.py CURRENT.json [--history PREV.json ...] [--pct 10] [--min-abs 5] [--window 7]

CURRENT.json is a faustian-bench/1 file (one result or an array). Each --history file is an
earlier night's file, newest last. Fails (exit 1) when a gated metric misses its budget gate
(p95 above the gate), or a metric's p50 is more than --pct % (and --min-abs) above the median of
the last --window nights. With no history only the budget gate applies. Metrics whose results
carry no gate (the headless stand-in) are compared with the baseline only.
"""
import argparse
import sys

from common import median, metrics, regressed


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("current")
    ap.add_argument("--history", nargs="*", default=[])
    ap.add_argument("--pct", type=float, default=10.0)
    ap.add_argument("--min-abs", type=float, default=5.0)
    ap.add_argument("--window", type=int, default=7)
    a = ap.parse_args(argv)

    cur = metrics(a.current)
    prev = [metrics(p) for p in a.history[-a.window:]]
    failed = []
    print(f"| scenario | metric | budget | unit | p50 | p95 | gate | baseline p50 (median of {len(prev)} nights) | change |")
    print("|---|---|---|---|---:|---:|---:|---:|---:|")
    for key in sorted(cur):
        m = cur[key]
        if m.get("pass") is False:
            failed.append(f"{key[0]} {key[1]}: p95 {m['p95']:.3f} is above the budget gate {m['gate']}")
        olds = [p[key]["p50"] for p in prev if key in p]
        if olds:
            base = median(olds)
            change = (m["p50"] - base) / base * 100 if base else 0.0
            if regressed(base, m["p50"], a.pct, a.min_abs):
                failed.append(f"{key[0]} {key[1]}: p50 {base:.3f} → {m['p50']:.3f} {m['unit']} ({change:+.1f} %, gate +{a.pct:g} %)")
            bcol, ccol = f"{base:.3f}", f"{change:+.1f} %"
        else:
            bcol, ccol = "—", "—"
        gate = m.get("gate")
        print(f"| {key[0]} | {key[1]} | {m.get('budget') or '—'} | {m['unit']} | {m['p50']:.3f} | {m['p95']:.3f} | {gate if gate is not None else '—'} | {bcol} | {ccol} |")
    print()
    if failed:
        print("**FAILED:**")
        for f in failed:
            print(f"- {f}")
        return 1
    print("Within budget and within +%g %% of the rolling baseline." % a.pct)
    return 0


if __name__ == "__main__":
    sys.exit(main())
