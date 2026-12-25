#!/usr/bin/env bash
# Self-test of the focus test: run it once per deliberate fault and require that the check
# guarding against that fault runs and goes red, and that the report still lists every check.
#
#   mutations.sh <binary built with --features test-hooks> <out-dir> <key table>
#
# The faults and the check each must turn red come from the binary itself
# (`--list-faults`, s1-focus/src/mutate.rs); only a test-hooks build has them. Each run is the
# x11-bare session of sessions.sh with FOCUS_ARGS="--mutate <fault>". A clean run comes first:
# it must pass, and it gives the number of checks every faulty run must still list.
set -u
bin=$1; out=$2; keys=$3
here=$(dirname "$(realpath "$0")")
mkdir -p "$out"

listed() { grep -cE '^(PASS|FAIL) focus: ' "$1" 2>/dev/null || true; }

echo "== no fault ($keys)"
"$here/sessions.sh" "$bin" "$out/clean" "$keys" x11-bare >"$out/clean.log" 2>&1
clean_code=$?
want=$(listed "$out/clean/x11-bare/checks.txt"); want=${want:-0}
if [ "$clean_code" != 0 ] || [ "$want" -lt 20 ]; then
  echo "-- the clean run failed (exit $clean_code, $want checks); a self-test on top of it means nothing"
  cat "$out/clean/x11-bare/checks.txt" 2>/dev/null
  exit 1
fi
echo "-- clean: $want checks, all green"

faults=$("$bin" --list-faults) || { echo "this binary has no --list-faults: not a test-hooks build"; exit 1; }
missed=0; total=0
while IFS='|' read -r fault guard; do
  [ -n "$fault" ] || continue
  total=$((total + 1))
  dir="$out/$fault"
  echo "== fault: $fault"
  FOCUS_ARGS="--mutate $fault" "$here/sessions.sh" "$bin" "$dir" "$keys" x11-bare >"$out/$fault.log" 2>&1
  code=$?
  checks="$dir/x11-bare/checks.txt"
  n=$(listed "$checks"); n=${n:-0}
  grep -E '^FAIL focus: ' "$checks" 2>/dev/null | sed 's/^FAIL focus: /  red: /' | cut -c1-160
  # Red because it ran and failed, not because the test gave up before reaching it.
  not_run=no
  grep -qF "\"name\":\"$guard\",\"pass\":false,\"detail\":\"not run" "$dir/x11-bare/focus.json" 2>/dev/null && not_run=yes
  if [ "$code" != 0 ] && grep -qF "FAIL focus: $guard" "$checks" 2>/dev/null && [ "$n" = "$want" ] && [ "$not_run" = no ]; then
    echo "-- caught: \"$guard\" ran and is red, $n checks listed"
  else
    echo "-- MISSED: sessions.sh exit $code, \"$guard\" not red (or never run: $not_run), or $n of $want checks listed"
    missed=$((missed + 1))
  fi
done <<<"$faults"
echo "faults missed: $missed of $total ($keys)"
[ "$missed" = 0 ] && [ "$total" -ge 8 ]
