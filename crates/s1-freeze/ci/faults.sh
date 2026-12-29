#!/usr/bin/env bash
# Self-test of the freeze test: one run per deliberate fault (src/fault.rs), each of which must
# turn the check that guards against it red. A fault the test misses fails this script.
#
#   faults.sh <binary built with --features test-hooks> <out-dir> [runner]
#
# runner: how to run one case. Default: the x11-bare session of sessions.sh (Linux). On
# Windows pass "direct": the binary runs in the job's own desktop session. On macOS pass
# "mac": the same, with the window shown in front (`--front`, a CI runner only).
#
# macOS composites the web view beneath what GPUI paints after it (a `NativeView`), so a popup
# covers it whenever the view is hidden: hiding it late or showing it early cannot show the
# web view over the popup there. Those two faults are run and said, and are not counted.
set -u
bin=$1; out=$2; runner=${3:-x11-bare}
here=$(dirname "$(realpath "$0")")
mkdir -p "$out"

# fault | check that must go red
cases=(
  "no-underlay|no flash: no capture of an empty island slot, a blank web view or a torn frame"
  "late-hide|popup in its own frame: no capture with the popup's frame up and the popup covered"
  "early-show|popup in its own frame: no capture with the popup's frame up and the popup covered"
  "no-refocus|focus returns to the island field after the popup closes"
  "no-overlay-focus|frozen island gets no key: a key during the popup reaches the popup, not the page"
  "ignore-limit|cards: limit lowered to 4 applies without restart"
  "wrong-snapshot|snapshot shows the page (four quadrant colours)"
)
# Linux only: the X window background that showed black on every thaw.
case "$runner" in direct|mac) ;; *) cases+=("black-background|no flash: no capture of an empty island slot, a blank web view or a torn frame") ;; esac
harmless=""
[ "$runner" = mac ] && harmless="late-hide early-show"

missed=0
for c in "${cases[@]}"; do
  fault=${c%%|*}; want=${c#*|}
  dir="$out/$fault"; mkdir -p "$dir"
  echo "== fault: $fault"
  if [ "$runner" = direct ] || [ "$runner" = mac ]; then
    front=(); [ "$runner" = mac ] && front=(--front)
    "$bin" --fault "$fault" --cycles 3 --out "$dir" --exit-after-ms 90000 ${front[@]+"${front[@]}"} >"$dir/run.jsonl" 2>"$dir/stderr.txt"
    code=$?
  else
    FREEZE_ARGS="--fault $fault --cycles 3" "$here/sessions.sh" "$bin" "$dir/s" "$runner" >"$dir/sessions.log" 2>&1
    code=$?
    cp "$dir/s/$runner/report-checks.txt" "$dir/s/$runner/report.json" "$dir/" 2>/dev/null
  fi
  red=$(sed -n 's/^FAIL \(.*\)  \[.*$/\1/p' "$dir/report-checks.txt" 2>/dev/null)
  echo "$red" | sed 's/^/  red: /'
  if [ "$code" != 0 ] && grep -qxF "$want" <<<"$red"; then
    echo "-- caught: \"$want\" is red"
  elif [[ " $harmless " == *" $fault "* ]]; then
    echo "-- not counted (macOS): exit $code, \"$want\" not red"
  else
    echo "-- MISSED: exit $code, \"$want\" not red"
    missed=$((missed + 1))
  fi
done
echo "faults missed: $missed of ${#cases[@]}"
[ "$missed" = 0 ]
