#!/usr/bin/env python3
"""ED-S4-11: compare instruction-count runs of the kit (scripts/instr-kit.sh output).

    instr-compare.py run1.tsv run2.tsv run3.tsv [--spread 1.0] [--min-total 20000000]
                     [--baseline base.tsv --gate 5.0]

Prints a Markdown table: instructions per unit in every run, the spread across runs
((max − min) / min, in %), and the change against the baseline (median of the runs vs the
baseline's per-unit count). Exits 1 if:
- a run has no scenarios, a row cannot be read, or a scenario is missing from some run;
- a spread is above --spread % (the ED-S4-11 acceptance: ≤ 1 % across 3 runs);
- a scenario's measured total (I refs with `units` − I refs with 0) is under --min-total in a run:
  the per-process noise of a few ten thousand instructions (kod_text's randomly seeded HashMap,
  CPU-dependent libc paths) must stay far below 1 % of what is measured;
- with --baseline: the file is missing, the set of scenarios in the runs differs from the set in
  the baseline (a scenario renamed, removed or added fails; the change that does it updates the
  baseline too), or a scenario is more than --gate % above the baseline (plan/09 T1: fail at +5 %
  instructions).
"""
import argparse
import os
import statistics
import sys

# Windows runners default to cp1252 on a pipe; the tables use "–", "µ" and "≤".
sys.stdout.reconfigure(encoding="utf-8")

COLUMNS = ("scenario", "units", "irefs_0", "irefs_units", "per_unit")


class Bad(Exception):
    pass


def load(path):
    rows = {}
    with open(path, encoding="utf-8") as f:
        header = f.readline().rstrip("\n").split("\t")
        if tuple(header) != COLUMNS:
            raise Bad(f"{path}: header is {header}, expected {list(COLUMNS)}")
        for no, line in enumerate(f, start=2):
            if not line.strip():
                continue
            cells = line.rstrip("\n").split("\t")
            if len(cells) != len(COLUMNS):
                raise Bad(f"{path}:{no}: {len(cells)} cells, expected {len(COLUMNS)}")
            r = dict(zip(COLUMNS, cells))
            try:
                float(r["per_unit"])
                int(r["units"])
            except ValueError as e:
                raise Bad(f"{path}:{no}: {e}") from None
            if r["scenario"] in rows:
                raise Bad(f"{path}:{no}: {r['scenario']} twice")
            rows[r["scenario"]] = r
    return rows


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("runs", nargs="+")
    ap.add_argument("--spread", type=float, default=1.0)
    ap.add_argument("--min-total", type=int, default=20_000_000)
    ap.add_argument("--baseline")
    ap.add_argument("--gate", type=float, default=5.0)
    a = ap.parse_args()

    failed = []
    try:
        runs = [load(p) for p in a.runs]
        if a.baseline is not None and not os.path.isfile(a.baseline):
            raise Bad(f"baseline {a.baseline} does not exist")
        base = load(a.baseline) if a.baseline is not None else None
    except (OSError, Bad) as e:
        print(f"**FAILED:** {e}")
        sys.exit(1)
    for path, r in zip(a.runs, runs):
        if not r:
            failed.append(f"{path}: no scenarios")

    names = []
    for r in runs:
        for n in r:
            if n not in names:
                names.append(n)
    if base is not None:
        for n in base:
            if n not in names:
                failed.append(f"{n}: in the baseline, in no run (renamed or removed? update the baseline)")
        for n in names:
            if n not in base:
                failed.append(f"{n}: not in the baseline (new or renamed? add it to the baseline)")

    cols = " | ".join(f"run {i + 1}" for i in range(len(runs)))
    print(f"| scenario | units | {cols} | spread | baseline | change |")
    print("|---|---:|" + "---:|" * len(runs) + "---:|---:|---:|")
    for n in names:
        present = [r[n] for r in runs if n in r]
        if len(present) != len(runs):
            failed.append(f"{n}: missing in {len(runs) - len(present)} of {len(runs)} runs")
        vals = [float(r["per_unit"]) for r in present]
        for r in present:
            if r["irefs_0"] != "-" and r["irefs_units"] != "-":
                total = int(r["irefs_units"]) - int(r["irefs_0"])
                if total < a.min_total:
                    failed.append(f"{n}: measured total {total:,} < {a.min_total:,} instructions; raise its units")
        units = present[0]["units"]
        lo, hi = min(vals), max(vals)
        spread = (hi - lo) / lo * 100 if lo else float("inf")
        if spread > a.spread:
            failed.append(f"{n}: spread {spread:.3f} % > {a.spread} %")
        med = statistics.median(vals)
        if base is not None and n in base:
            b = float(base[n]["per_unit"])
            change = (med - b) / b * 100 if b else float("inf")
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
    msg = f"All spreads ≤ {a.spread} %; every measured total ≥ {a.min_total:,} instructions"
    if base is not None:
        msg += f"; the runs and the baseline have the same {len(names)} scenarios; none above +{a.gate} % of the baseline"
    print(msg + ".")


if __name__ == "__main__":
    main()
