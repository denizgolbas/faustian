#!/usr/bin/env bash
# Self-test of the scenario checks: one run per deliberate fault (src/mutate.rs, a test-hooks
# build). Each fault must turn its guarding check red and make the run exit 1; a fault the
# checks miss fails this script. A run that dies without a report does not count as caught.
#
#   mutations.sh <test-hooks binary> <v2 extension/media> <strings.json> <out-dir>
#
# RUNNER is the script that runs one scenario: run-linux.sh (the default) or run-mac.sh.
set -uo pipefail
bin="$1"; media="$2"; strings="$3"; out="$4"
here=$(cd "$(dirname "$0")" && pwd)
runner="${RUNNER:-$here/run-linux.sh}"
mkdir -p "$out"

# fault | run | words of the check that must fail
cases=(
  "page-error|render|no script error, failed resource or unhandled rejection"
  "page-error|render-style-attr|nothing a console would show as an error"
  "no-full-update|render|every chat page drew its chat"
  "drop-updates|stream|every streamed update reached the page"
  "short-chat|scroll|every item was drawn"
  "blind-sampler|memory-shared|the sampler sees the engine's processes"
)
missed=0
for c in "${cases[@]}"; do
  IFS='|' read -r fault run words <<<"$c"
  dir="$out/$fault-$run"
  # The memory run is shortened: the fault shows in the first sample.
  extra=""; [ "$run" = memory-shared ] && extra="--settle-ms 500 --steady-ms 500"
  MUTATE="$fault" EXTRA="$extra" "$runner" "$bin" "$media" "$strings" "$dir" "$run" >"$out/$fault-$run.txt" 2>&1
  code=$(cat "$dir/$run/exit" 2>/dev/null || echo none)
  red=$(grep '"event":"check"' "$dir/$run/run.jsonl" 2>/dev/null | grep '"pass":false' | grep -c -F "$words")
  wrote=$([ -s "$dir/$run/report.json" ] && echo yes || echo no)
  if [ "$code" = 1 ] && [ "$red" -ge 1 ] && [ "$wrote" = yes ]; then
    echo "CAUGHT $fault in $run: \"$words\" is red ($red check(s)), exit 1"
  else
    echo "MISSED $fault in $run: exit $code, red checks with \"$words\": $red, report written: $wrote"
    tail -n 20 "$out/$fault-$run.txt"
    missed=$((missed + 1))
  fi
done
[ "$missed" -eq 0 ]
