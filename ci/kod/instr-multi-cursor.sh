#!/usr/bin/env bash
# ED-S4-07: instructions per keystroke at N cursors, counted by valgrind (Linux only).
#
# Each case runs the multi_cursor bench binary twice under cachegrind (no cache simulation):
# once with 0 measured keystrokes and once with K. Setup is identical and deterministic, so
# (I refs with K - I refs with 0) / K is the cost of one keystroke, without setup.
# Prints a Markdown table. Needs valgrind (apt-get install valgrind).
set -euo pipefail
cd "$(dirname "$0")/../.."

bin=$(cargo bench --locked -p kod_select --bench multi_cursor --no-run --message-format=json 2>/dev/null |
  grep '"executable":"[^"]' | grep multi_cursor | sed 's/.*"executable":"\([^"]*\)".*/\1/' | tail -1)
[ -x "$bin" ] || { echo "bench binary not found" >&2; exit 1; }

irefs() {
  valgrind --tool=cachegrind --cache-sim=no --cachegrind-out-file=/dev/null "$bin" --instr "$@" 2>&1 |
    sed -n 's/.*I *refs: *\([0-9,]*\).*/\1/p' | tr -d ,
}

# file history cursors kind keys
cases=(
  "large fresh 1 type 200"
  "large fresh 10 type 200"
  "large fresh 100 type 200"
  "large edited 1 type 200"
  "large edited 10 type 200"
  "large edited 100 type 200"
  "large edited 100 backspace 200"
  "large edited 1000 type 20"
)

echo "### ED-S4-07: instructions per keystroke (valgrind cachegrind, $(uname -m))"
echo
echo "| file | history | cursors | key | keystrokes | instructions per keystroke | per cursor |"
echo "|---|---|---:|---|---:|---:|---:|"
for c in "${cases[@]}"; do
  read -r file history cursors kind keys <<<"$c"
  zero=$(irefs "$file" "$history" "$cursors" "$kind" 0)
  full=$(irefs "$file" "$history" "$cursors" "$kind" "$keys")
  per=$(((full - zero) / keys))
  echo "| $file | $history | $cursors | $kind | $keys | $per | $((per / cursors)) |"
done
