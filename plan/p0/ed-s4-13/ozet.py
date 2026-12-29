"""ED-S4-13: one set's per-run p50 / p95 and the medians of them, as a Markdown table.

Usage: python3 -I plan/p0/ed-s4-13/ozet.py plan/p0/ed-s4-13/intel-52504544167
"""

import glob
import json
import statistics
import sys

IDS = [
    "key_to_presented_ms",
    "key_to_present_call_ms",
    "burst_first_to_presented_ms",
    "burst_second_to_presented_ms",
    "burst_first_to_present_call_ms",
    "burst_second_to_present_call_ms",
    "refresh_interval_ms",
    "keys_not_presented",
]


def main(folder):
    runs = []
    for path in sorted(glob.glob(folder + "/run*.json")):
        with open(path) as f:
            runs.append({m["id"]: m for m in json.load(f)["metrics"]})
    print("| ölçü | " + " | ".join(f"run{i + 1} p50 / p95" for i in range(len(runs))) + " | ortanca |")
    print("|---" * (len(runs) + 2) + "|")
    for id in IDS:
        got = [r.get(id) for r in runs]
        cells = ["—" if m is None else f"{m['p50']:.1f} / {m['p95']:.1f}" for m in got]
        have = [m for m in got if m]
        mid = (
            f"{statistics.median(m['p50'] for m in have):.1f} / "
            f"{statistics.median(m['p95'] for m in have):.1f}"
            if have
            else "—"
        )
        print(f"| {id} | " + " | ".join(cells) + f" | {mid} |")


if __name__ == "__main__":
    main(sys.argv[1])
