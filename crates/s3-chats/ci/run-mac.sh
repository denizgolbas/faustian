#!/usr/bin/env bash
# Runs the S3 scenarios on a macOS CI runner (WKWebView), one process per run, in a window
# that is really shown: a hidden web view gets no animation frames. CI only. On a desk Mac
# use hidden-macos.sh, which is a functional try and not a measurement.
#
#   run-mac.sh <binary> <v2 extension/media> <strings.json> <out-dir> [run ...]
#
# Runs (default: all): origin render render-style-attr stream switch scroll memory memory-small
# MUTATE=<fault> adds `--mutate <fault>` (a test-hooks build only). EXTRA adds more arguments.
# Each run writes <out-dir>/<run>/{report.json,run.jsonl,stderr.txt,exit}. Exit 1 if a run failed.
set -uo pipefail
if [ "${GITHUB_ACTIONS:-}" != true ]; then
  echo "refusing to run outside GitHub Actions: this shows a window and brings it to the front"
  exit 2
fi
abs() { (cd "$(dirname "$1")" && printf '%s/%s\n' "$(pwd)" "$(basename "$1")"); }
bin=$(abs "$1"); media=$(abs "$2"); strings=$(abs "$3"); out="$4"; shift 4
[ $# -gt 0 ] || set -- origin render render-style-attr stream switch scroll memory memory-small
mkdir -p "$out"; out=$(cd "$out" && pwd)

failed=0
for run in "$@"; do
  dir="$out/$run"; mkdir -p "$dir"
  case "$run" in
    # There is no process lever on macOS; the name the self-check uses means the same run.
    memory|memory-shared) args=(--scenario memory) ;;
    memory-small)         args=(--scenario memory --chat-items 4) ;;
    render-style-attr)    args=(--scenario render --csp style-attr) ;;
    *)                    args=(--scenario "$run") ;;
  esac
  [ -n "${MUTATE:-}" ] && args+=(--mutate "$MUTATE")
  echo "== $run"
  # shellcheck disable=SC2086
  "$bin" "${args[@]}" --front --pages "$media" --strings "$strings" --out "$dir" \
    --exit-after-ms 420000 ${EXTRA:-} >"$dir/run.jsonl" 2>"$dir/stderr.txt" &
  pid=$!
  code=timeout
  shot=0
  for i in $(seq 1 960); do
    if ! kill -0 "$pid" 2>/dev/null; then wait "$pid"; code=$?; break; fi
    # One picture of the screen per run, 12 s in: evidence that the panes are where the
    # layout says and that the window is on screen.
    if [ "$shot" = 0 ] && [ "$i" -ge 24 ]; then screencapture -x "$dir/screen.png" 2>/dev/null || true; shot=1; fi
    sleep 0.5
  done
  [ "$code" = timeout ] && kill -9 "$pid" 2>/dev/null
  echo "$code" >"$dir/exit"
  grep '"event":"check"' "$dir/run.jsonl" | sed -E 's/.*"name":"([^"]*)".*"pass":(true|false).*/\2 \1/' \
    | sed -e 's/^true/PASS/' -e 's/^false/FAIL/'
  echo "-- $run: exit $code"
  [ "$code" = 0 ] || { failed=$((failed + 1)); tail -n 15 "$dir/stderr.txt"; }
  sleep 2
done

echo
echo "| run | exit | checks passed | failed |"; echo "|---|---|---|---|"
for run in "$@"; do
  log="$out/$run/run.jsonl"
  echo "| $run | $(cat "$out/$run/exit" 2>/dev/null) | $(grep '"event":"check"' "$log" 2>/dev/null | grep -c '"pass":true') | $(grep '"event":"check"' "$log" 2>/dev/null | grep -c '"pass":false') |"
done
[ "$failed" -eq 0 ]
