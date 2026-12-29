#!/usr/bin/env python3
"""S12: the v2 baseline's per-run numbers and their medians, from the v2-baseline artifact.

Usage: python3 -I ozet.py <artifact folder> [<artifact folder> ...]

Each folder is one workflow run's artifact (`run1/ … run5/`, each with `v2-<scenario>.json`, and
`machine.txt`). For each metric it prints one value per run (the run's own p95, or p50 where the
budget is a median) and the median of those runs, with the runner it came from.
"""
import json
import pathlib
import statistics
import sys

# (scenario, metric id, budget, which number of a run counts, gate as written in plan/09)
ROWS = [
    ("type-200", "key_to_frame_composer_ms", "B6", "p95", "p95 ≤ 16 ms"),
    ("scroll-chat-5000", "dropped_frames", "B8", "p50", "0 dropped at 120 Hz"),
    ("scroll-chat-5000", "frame_interval_ms", "B8", "p50", "(the pace seen)"),
    ("scroll-chat-5000", "frame_work_ms", "B8", "p95", "(main-thread work per frame)"),
    ("open-1gb", "jump_last_ms", "B10", "p50", "≤ 300 ms"),
    ("open-1gb", "search_ms", "B10", "p50", "≤ 2 s warm"),
    ("idle-cpu", "cpu_pct", "B16", "p50", "≤ 0.5 % of one core"),
    ("idle-cpu", "wakeups_per_s", "B16", "p50", "≤ 10 wakeups/s"),
    # Measured by the same scenarios, outside S12's four budgets.
    ("type-200", "key_to_frame_small_ms", "B4b", "p95", "p95 ≤ 10 ms"),
    ("type-200", "key_to_frame_100k_ms", "B5b", "p95", "p95 ≤ 10 ms"),
    ("open-1gb", "first_screen_ms", "B9", "p50", "≤ 500 ms"),
    ("open-1gb", "mem_added_mb", "B11", "p50", "≤ 100 MB"),
]


def runs(folder):
    out = []
    for d in sorted(folder.glob("run*"), key=lambda p: int(p.name[3:])):
        res = {}
        for f in d.glob("v2-*.json"):
            r = json.loads(f.read_text())
            res[r["scenario"]] = r
        out.append((d.name, res))
    return out


def main():
    for arg in sys.argv[1:]:
        folder = pathlib.Path(arg)
        machine = (folder / "machine.txt").read_text().strip() if (folder / "machine.txt").exists() else "?"
        rs = runs(folder)
        print(f"## {folder.name}: {machine}")
        print(f"| bütçe | ölçü | sayı | " + " | ".join(n for n, _ in rs) + " | ortanca | kapı |")
        print("|---|---|---|" + "---|" * len(rs) + "---|---|")
        for scen, mid, budget, which, gate in ROWS:
            vals = []
            for _, res in rs:
                m = next((m for m in res.get(scen, {}).get("metrics", []) if m["id"] == mid), None)
                vals.append(m[which] if m and m.get(which) is not None else None)
            got = [v for v in vals if v is not None]
            med = statistics.median(got) if got else None
            cell = lambda v: "—" if v is None else f"{v:.2f}"
            print(f"| {budget} | {mid} | {which} | " + " | ".join(cell(v) for v in vals) + f" | {cell(med)} | {gate} |")
        print()
        for name, res in rs:
            for scen, r in sorted(res.items()):
                front = [n for n in r.get("notes", []) if "front" in n]
                if front:
                    print(f"- {name} {scen}: {front[-1]}")
        print()


if __name__ == "__main__":
    main()
