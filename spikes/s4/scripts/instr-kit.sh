#!/usr/bin/env bash
# ED-S4-11: instructions per unit for every kit scenario (kod_bench), counted by valgrind
# cachegrind (Linux only; apt-get install valgrind).
#
# Each scenario's driver runs twice: setup + 0 units, and setup + `units` units. Setup is
# deterministic and single-threaded, so (I refs with units − I refs with 0) / units is the cost of
# one unit without the setup (two decimals: some units cost under 100 instructions). Writes a tab-separated file (scenario, units, I refs at 0,
# I refs at units, per unit) to $1 (default: stdout) and progress to stderr.
#
#   scripts/instr-kit.sh /tmp/instr-run1.tsv
#   scripts/instr-compare.py /tmp/instr-run*.tsv            # spread across runs (≤ 1 %)
#   KIT_ONLY=anchors scripts/instr-kit.sh                     # scenarios whose name contains it
set -euo pipefail
cd "$(dirname "$0")/.."

out=${1:-/dev/stdout}
cargo build --locked --release -p kod_bench --bin kod_bench_instr >&2
bin=target/release/kod_bench_instr
[ -x "$bin" ] || { echo "driver not found: $bin" >&2; exit 1; }

irefs() {
  valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null "$bin" "$@" 2>&1 |
    sed -n 's/.*I *refs: *\([0-9,]*\).*/\1/p' | tr -d ,
}

{
  printf 'scenario\tunits\tirefs_0\tirefs_units\tper_unit\n'
  "$bin" list | while IFS=$'\t' read -r name units counted; do
    [ "$counted" = yes ] || continue
    [ -z "${KIT_ONLY:-}" ] || [[ "$name" == *"$KIT_ONLY"* ]] || continue
    echo "  $name ($units units)" >&2
    zero=$(irefs "$name" 0)
    full=$(irefs "$name" "$units")
    [ -n "$zero" ] && [ -n "$full" ] || { echo "no I refs for $name" >&2; exit 1; }
    per=$(awk -v z="$zero" -v f="$full" -v u="$units" 'BEGIN { printf "%.2f", (f - z) / u }')
    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$units" "$zero" "$full" "$per"
  done
} >"$out"
