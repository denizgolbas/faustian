#!/usr/bin/env bash
# The driver's self-test: run the scenario once per deliberate fault (src/mutate.rs, a
# `test-hooks` build) and require that the check guarding it goes red, and that the report
# still lists every check. A fault no check catches fails this script.
#   usage: mutations.sh <faustian-t01> <t01-drive> <out-dir> [macos]
# With `macos`, each run goes through drive-macos.sh (hidden, LSUIElement, never in front).
set -euo pipefail
app="$1"; drive="$2"; out="$3"; mode="${4:-direct}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
fail=0
hidden=(); [ "$(uname -s)" = Darwin ] && hidden=(--app-arg --hidden)
run() { # <fault> <expected red check>...
  local m="$1"; shift
  local args=(--mutate "$m")
  for c in "$@"; do args+=(--expect-red "$c"); done
  echo "== fault $m"
  if [ "$mode" = macos ]; then
    "$here/drive-macos.sh" "$app" "$drive" "$out/$m" "${args[@]}" || { echo "FAIL: fault $m not caught"; fail=1; }
  else
    "$drive" --app "$app" --out "$out/$m" ${hidden[@]+"${hidden[@]}"} "${args[@]}" || { echo "FAIL: fault $m not caught"; fail=1; }
  fi
}
refuse() { # <fault> <expected red refusal check>... (the app exits before any window)
  local m="$1"; shift
  local args=(--refusals --mutate "$m")
  for c in "$@"; do args+=(--expect-red "$c"); done
  echo "== fault $m (refusals)"
  "$drive" --app "$app" --out "$out/$m" "${args[@]}" || { echo "FAIL: fault $m not caught"; fail=1; }
}
run poll-wait "wait_for app event without polling" "wait_for does not block other calls"
run no-wake "wait_for app event without polling" "wait_for does not block other calls"
run click-off "native click"
run island-mute "island query" "island type" "island eval"
run redraw-poll "wait_for app event without polling" "wait_for does not block other calls"
run island-poll "island wait_for without polling"
run no-shift "island query"
run type-no-events "island type"
run quit-stays "quit"
run eval-any "island eval ignores blind answers"
run tick-poll "wait_for app event without polling"
run island-poll-counted "island wait_for without polling"
run no-island-deadline "island call without an answer fails by name"
# Review B1 is a macOS bug: a hidden window gets no frame from the system, so a frame GPUI
# defers is never drawn unless something else wakes the app. On Linux and Windows the platform
# asks for the next frame itself (at most 33 ms later), so pacing loses no frame there.
if [ "$(uname -s)" = Darwin ]; then
  run paced "wait right after input answers at once"
fi
refuse loopback-off "non-loopback address refused"
refuse real-home-off "real home refused"
# With the token check off the app goes on to open its window: on macOS that start would not
# go through `open -g -j` (RULES.md UPDATE 2), so this fault runs on Linux and Windows only.
if [ "$mode" != macos ]; then
  refuse auth-off "runner without the app's token refused"
fi
[ "$fail" = 0 ] && echo "self-test OK: every fault turned its check red"
exit "$fail"
