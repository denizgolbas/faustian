#!/usr/bin/env python3
"""ED-S4-11: Markdown table from criterion's results of `cargo bench -p kod_bench --bench s4`.

    bench-table.py [target dir, default target]

Reads target/criterion/s4/<scenario>/new/estimates.json (one criterion iteration = one batch of
`units` units) and the units per batch from `target/release/kod_bench_instr list` (build it
first). Prints the batch median, the 95 % confidence interval of the batch mean, and the median
per unit.
"""
import json
import os
import subprocess
import sys

# Windows runners default to cp1252 on a pipe; the tables use "–", "µ" and "≤".
sys.stdout.reconfigure(encoding="utf-8")

target = sys.argv[1] if len(sys.argv) > 1 else "target"
exe = os.path.join(target, "release", "kod_bench_instr" + (".exe" if os.name == "nt" else ""))
units = {}
listing = subprocess.run([exe, "list"], capture_output=True, text=True, check=True).stdout
for line in listing.splitlines():
    name, n, _ = line.split("\t")
    units[name] = int(n)


def fmt(ns):
    for unit, div in (("s", 1e9), ("ms", 1e6), ("µs", 1e3)):
        if ns >= div:
            return f"{ns / div:.3g} {unit}"
    return f"{ns:.3g} ns"


root = os.path.join(target, "criterion", "s4")
print("| scenario | units per batch | batch: median | batch: 95 % CI of the mean | per unit: median |")
print("|---|---:|---:|---:|---:|")
for name in units:
    path = os.path.join(root, name, "new", "estimates.json")
    if not os.path.exists(path):
        continue
    with open(path, encoding="utf-8") as f:
        e = json.load(f)
    med = e["median"]["point_estimate"]
    lo = e["mean"]["confidence_interval"]["lower_bound"]
    hi = e["mean"]["confidence_interval"]["upper_bound"]
    print(f"| {name} | {units[name]:,} | {fmt(med)} | {fmt(lo)} – {fmt(hi)} | {fmt(med / units[name])} |")
