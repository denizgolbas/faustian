#!/usr/bin/env python3
"""ED-S4-11: compare instruction-count runs of the kit (scripts/instr-kit.sh output).

    instr-compare.py run1.tsv run2.tsv run3.tsv [--spread 1.0] [--baseline base.tsv --gate 5.0]

Prints a Markdown table: instructions per unit in every run, the spread across runs
((max − min) / min, in %), and the change against the baseline (median of the runs vs the
baseline's per-unit count). Exits 1 if a spread is above --spread % (the ED-S4-11 acceptance:
≤ 1 % across 3 runs) or a scenario is more than --gate % above the baseline (plan/09 T1: fail at
+5 % instructions). A scenario missing from the baseline is reported, not failed.
"""
import argparse
import statistics
import sys

# Windows runners default to cp1252 on a pipe; the tables use "–", "µ" and "≤".
sys.stdout.reconfigure(encoding="utf-8")


def load(path):
    rows = {}
    with open(path, encoding="utf-8") as f:
        header = f.readline().rstrip("\n").split("\t")
        for line in f:
            if not line.strip():
                continue
            r = dict(zip(header, line.rstrip("\n").split("\t")))
            rows[r["scenario"]] = r
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--spread", type=float, default=1.0)
    ap.add_argument("--baseline")
    ap.add_argument("--gate", type=float, default=5.0)
    a = ap.parse_args()

    runs = [load(p) for p in a.runs]
    base = load(a.baseline) if a.baseline else {}
    names = list(runs[0])
    for r in runs[1:]:
        for n in r:
            if n not in names:
                names.append(n)

    failed = []
    cols = " | ".join(f"run {i + 1}" for i in range(len(runs)))
    print(f"| scenario | units | {cols} | spread | baseline | change |")
    print("|---|---:|" + "---:|" * len(runs) + "---:|---:|---:|")
    for n in names:
        vals = [float(r[n]["per_unit"]) for r in runs if n in r]
        if len(vals) != len(runs):
            failed.append(f"{n}: missing in a run")
        units = next(r[n]["units"] for r in runs if n in r)
        lo, hi = min(vals), max(vals)
        spread = (hi - lo) / lo * 100 if lo else 0.0
        if spread > a.spread:
            failed.append(f"{n}: spread {spread:.3f} % > {a.spread} %")
        med = statistics.median(vals)
        if n in base:
            b = float(base[n]["per_unit"])
            change = (med - b) / b * 100 if b else 0.0
            if change > a.gate:
                failed.append(f"{n}: +{change:.2f} % instructions vs baseline (gate {a.gate} %)")
            bcol, ccol = f"{b:,.2f}", f"{change:+.2f} %"
        else:
            bcol, ccol = "—", "—"
        cells = " | ".join(f"{v:,.2f}" for v in vals)
        print(f"| {n} | {int(units):,} | {cells} | {spread:.4f} % | {bcol} | {ccol} |")
    print()
    if failed:
        print("**FAILED:**")
        for f in failed:
            print(f"- {f}")
        sys.exit(1)
    print(f"All spreads ≤ {a.spread} %" + (f"; no scenario above +{a.gate} % of the baseline." if base else "."))


if __name__ == "__main__":
    main()
