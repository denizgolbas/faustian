#!/usr/bin/env bash
# Self-test of the scene's checks: one run per deliberate fault (src/fault.rs, a test-hooks
# build). Each fault must turn its guarding check red and make the run exit 1 with a report; a
# fault the checks miss fails this script.
#
#   mutations.sh <test-hooks binary> <v2 extension/media> <strings.json> <out-dir>
set -uo pipefail
bin="$1"; media="$2"; strings="$3"; out="$4"
here=$(dirname "$(realpath "$0")")
mkdir -p "$out"

# fault | words of the check that must fail
cases=(
  "no-freeze|hidden web views ≤ 2"
  "cap-ignored|shown chat web views ≤ ui.liveIslands"
  "budget-blind|the budget holds or its breach is reported"
  "slow-island|no frame over 16 ms from island work"
)
missed=0
for c in "${cases[@]}"; do
  IFS='|' read -r fault words <<<"$c"
  dir="$out/$fault"
  "$here/run-linux.sh" "$bin" "$media" "$strings" "$dir" --mutate "$fault" --steady-ms 3000 \
    >"$out/$fault.txt" 2>&1
  code=$(cat "$dir/exit" 2>/dev/null || echo none)
  red=$(grep '"event":"check"' "$dir/run.jsonl" 2>/dev/null | grep '"pass":false' | grep -c -F "$words")
  wrote=$([ -s "$dir/report.json" ] && echo yes || echo no)
  if [ "$code" = 1 ] && [ "$red" -ge 1 ] && [ "$wrote" = yes ]; then
    echo "CAUGHT $fault: \"$words\" is red ($red check(s)), exit 1"
  else
    echo "MISSED $fault: exit $code, red checks with \"$words\": $red, report written: $wrote"
    tail -n 20 "$out/$fault.txt"
    missed=$((missed + 1))
  fi
done
[ "$missed" -eq 0 ]
