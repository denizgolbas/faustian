#!/usr/bin/env bash
# Runs the S3 scenarios headless: Xvfb, no window manager, a session bus. No window is ever
# shown on a real screen.
#
#   run-linux.sh <binary> <v2 extension/media> <strings.json> <out-dir> [run ...]
#
# Runs (default: all): origin render stream switch scroll memory-shared memory-separate
# MUTATE=<fault> adds `--mutate <fault>` (a test-hooks build only). EXTRA adds more arguments.
# Each run writes <out-dir>/<run>/{report.json,run.jsonl,stderr.txt,exit}. Exit 1 if a run failed.
# Needs: xvfb x11-utils dbus dbus-x11 (and the packages the binary links: gtk3, webkit2gtk-4.1).
set -uo pipefail

if [ "${1:-}" = "--inner" ]; then
  shift
  bin="$1"; media="$2"; strings="$3"; out="$4"; shift 4
  failed=0
  for run in "$@"; do
    dir="$out/$run"; mkdir -p "$dir"
    case "$run" in
      memory-shared)   args=(--scenario memory --sharing shared) ;;
      memory-separate) args=(--scenario memory --sharing separate) ;;
      origin)          args=(--scenario origin) ;;
      *)               args=(--scenario "$run") ;;
    esac
    [ -n "${MUTATE:-}" ] && args+=(--mutate "$MUTATE")
    echo "== $run"
    # shellcheck disable=SC2086
    timeout --signal=KILL 480 "$bin" "${args[@]}" --pages "$media" --strings "$strings" --out "$dir" \
      --exit-after-ms 420000 ${EXTRA:-} >"$dir/run.jsonl" 2>"$dir/stderr.txt"
    code=$?
    echo "$code" >"$dir/exit"
    grep '"event":"check"' "$dir/run.jsonl" | sed -E 's/.*"name":"([^"]*)".*"pass":(true|false).*/\2 \1/' \
      | sed -e 's/^true/PASS/' -e 's/^false/FAIL/'
    echo "-- $run: exit $code"
    [ "$code" = 0 ] || { failed=$((failed + 1)); tail -n 15 "$dir/stderr.txt"; }
  done
  echo "$failed" >"$out/failed"
  exit 0
fi

bin=$(realpath "$1"); media=$(realpath "$2"); strings=$(realpath "$3"); out="$4"; shift 4
[ $# -gt 0 ] || set -- origin render stream switch scroll memory-shared memory-separate
mkdir -p "$out"; out=$(realpath "$out")
self=$(realpath "$0")

if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
  exec dbus-run-session -- "$self" "$bin" "$media" "$strings" "$out" "$@"
fi
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$(mktemp -d)}"
chmod 700 "$XDG_RUNTIME_DIR"
export NO_AT_BRIDGE=1
unset WAYLAND_DISPLAY
export DISPLAY=":${S3_DISPLAY:-97}"
Xvfb "$DISPLAY" -screen 0 1400x900x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null' EXIT
for _ in $(seq 1 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
xdpyinfo >/dev/null 2>&1 || { echo "Xvfb did not start"; exit 1; }
dbus-update-activation-environment DISPLAY || true

rm -f "$out/failed"
"$self" --inner "$bin" "$media" "$strings" "$out" "$@"
failed=$(cat "$out/failed" 2>/dev/null || echo 1)
echo
echo "| run | exit | checks passed | failed |"; echo "|---|---|---|---|"
for run in "$@"; do
  log="$out/$run/run.jsonl"
  echo "| $run | $(cat "$out/$run/exit" 2>/dev/null) | $(grep '"event":"check"' "$log" 2>/dev/null | grep -c '"pass":true') | $(grep '"event":"check"' "$log" 2>/dev/null | grep -c '"pass":false') |"
done
[ "$failed" = 0 ]
