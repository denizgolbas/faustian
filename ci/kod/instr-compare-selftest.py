#!/usr/bin/env python3
"""ED-S4-11: shows that instr-compare.py goes red when it should (CI runs this before the real
comparison).

    instr-compare-selftest.py <baseline.tsv>

Builds three synthetic run files from the baseline (every scenario exactly at its baseline count,
measured over 10^9 setup instructions), changes them per case, and checks the exit code of
instr-compare.py. Exits 1 if any case gives the wrong verdict.
"""
import os
import subprocess
import sys
import tempfile

sys.stdout.reconfigure(encoding="utf-8")

HERE = os.path.dirname(os.path.abspath(__file__))
COMPARE = os.path.join(HERE, "instr-compare.py")
HEADER = "scenario\tunits\tirefs_0\tirefs_units\tper_unit\n"


def read_baseline(path):
    rows = []
    with open(path, encoding="utf-8") as f:
        f.readline()
        for line in f:
            if line.strip():
                name, units, _, _, per = line.rstrip("\n").split("\t")
                rows.append([name, int(units), float(per)])
    return rows


def write(path, rows):
    with open(path, "w", encoding="utf-8") as f:
        f.write(HEADER)
        for name, units, per in rows:
            zero = 1_000_000_000
            full = zero + round(per * units)
            f.write(f"{name}\t{units}\t{zero}\t{full}\t{(full - zero) / units:.2f}\n")


def scaled(rows, name, factor):
    return [[n, u, p * factor if n == name else p] for n, u, p in rows]


def main():
    baseline = sys.argv[1]
    base = read_baseline(baseline)
    pick = "anchors_10k_mixed"
    assert any(r[0] == pick for r in base), f"{pick} not in the baseline"
    same = [list(r) for r in base]
    renamed = [["anchors_10k_shuffled" if n == pick else n, u, p * 1.5 if n == pick else p] for n, u, p in base]
    removed = [r for r in base if r[0] != pick]
    added = same + [["brand_new", 10, 3_000_000.0]]
    tiny = [[n, 1 if n == "snapshot_clone_1mb" else u, p] for n, u, p in base]

    # name, (run1, run2, run3) rows or None for an empty run, baseline path override, expect pass
    cases = [
        ("identical runs", (same, same, same), None, True),
        ("+4.99 % in all runs", (scaled(base, pick, 1.0499),) * 3, None, True),
        ("+5.01 % in all runs", (scaled(base, pick, 1.0501),) * 3, None, False),
        ("+6 % in all runs", (scaled(base, pick, 1.06),) * 3, None, False),
        ("+6 % in one run", (same, same, scaled(base, pick, 1.06)), None, False),
        ("spread 0.99 %", (same, same, scaled(base, pick, 1.0099)), None, True),
        ("spread 1.5 %", (same, same, scaled(base, pick, 1.015)), None, False),
        ("missing in one run", (same, same, removed), None, False),
        ("removed from all runs", (removed,) * 3, None, False),
        ("renamed and +50 %", (renamed,) * 3, None, False),
        ("new scenario, no baseline line", (added,) * 3, None, False),
        ("runs with a header and no rows", (None, None, None), None, False),
        ("baseline file missing", (same, same, same), "missing.tsv", False),
        ("measured total under the floor", (tiny,) * 3, None, False),
    ]
    wrong = 0
    with tempfile.TemporaryDirectory() as d:
        for name, runs, override, expect_pass in cases:
            paths = []
            for i, rows in enumerate(runs):
                p = os.path.join(d, f"r{i}.tsv")
                write(p, rows or [])
                paths.append(p)
            b = os.path.join(d, override) if override else baseline
            rc = subprocess.run(
                [sys.executable, COMPARE, *paths, "--baseline", b],
                capture_output=True,
                text=True,
                encoding="utf-8",
            ).returncode
            ok = (rc == 0) == expect_pass
            wrong += not ok
            verdict = "pass" if rc == 0 else "fail"
            print(f"| {name} | expected {'pass' if expect_pass else 'fail'} | got {verdict} | {'ok' if ok else '**WRONG**'} |")
    if wrong:
        print(f"\n**{wrong} case(s) gave the wrong verdict.**")
        sys.exit(1)
    print(f"\nAll {len(cases)} cases gave the expected verdict.")


if __name__ == "__main__":
    main()
