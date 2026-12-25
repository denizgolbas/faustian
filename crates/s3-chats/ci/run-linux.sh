#!/usr/bin/env bash
# Runs the S3 scenarios headless: Xvfb, no window manager, a session bus. No window is ever
# shown on a real screen.
#
#   run-linux.sh <binary> <v2 extension/media> <strings.json> <out-dir> [run ...]
#
# Runs (default: all): origin render render-style-attr stream switch scroll memory-shared memory-separate,
# memory-small (chats of 4 items: the engine's own cost per island), stream-separate and
# switch-separate (one web process per island; the default is one for all), and every run
# from stream on again as <run>-nocomp.
# render-style-attr is render with `style-src-attr 'unsafe-inline'` added to the plan's CSP.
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
    # "<run>-nocomp" is <run> with WebKitGTK's accelerated compositing off. A CI runner has
    # no GPU, so compositing runs on Mesa's software driver inside the web process, which
    # costs far more memory per web view than the page itself; this shows the other side.
    base="${run%-nocomp}"
    comp=""; [ "$base" != "$run" ] && comp=1
    case "$base" in
      memory-shared)   args=(--scenario memory --sharing shared) ;;
      memory-separate) args=(--scenario memory --sharing separate) ;;
      memory-small)    args=(--scenario memory --sharing shared --chat-items 4) ;;
      render-style-attr) args=(--scenario render --csp style-attr) ;;
      # One web process per island instead of one for all (related-view): six pages then
      # have six main threads.
      stream-separate) args=(--scenario stream --sharing separate) ;;
      switch-separate) args=(--scenario switch --sharing separate) ;;
      *)               args=(--scenario "$base") ;;
    esac
    [ -n "${MUTATE:-}" ] && args+=(--mutate "$MUTATE")
    echo "== $run"
    # shellcheck disable=SC2086
    env=(env -u WEBKIT_DISABLE_COMPOSITING_MODE); [ -n "$comp" ] && env=(env WEBKIT_DISABLE_COMPOSITING_MODE=1)
    "${env[@]}" timeout --signal=KILL 480 "$bin" "${args[@]}" --pages "$media" --strings "$strings" --out "$dir" \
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
[ $# -gt 0 ] || set -- origin render render-style-attr stream switch scroll memory-shared memory-separate \
  memory-small stream-separate switch-separate \
  stream-nocomp switch-nocomp scroll-nocomp memory-shared-nocomp memory-separate-nocomp \
  memory-small-nocomp stream-separate-nocomp switch-separate-nocomp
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
