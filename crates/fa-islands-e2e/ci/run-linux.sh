#!/usr/bin/env bash
# Runs the chats-5 scene once, headless: Xvfb, no window manager, a session bus. No window is
# ever shown on a real screen.
#
#   run-linux.sh <binary> <v2 extension/media> <strings.json> <out-dir> [more arguments]
#
# WebKitGTK's accelerated compositing is off (WEBKIT_DISABLE_COMPOSITING_MODE=1) unless
# E2E_COMPOSITING=1: a CI runner has no GPU, so compositing runs on Mesa's software driver in
# the web process, which S3 measured costs far more memory and frames than the page itself
# (spikes/psd1cs/RAPOR.md §4, §5).
# Writes <out-dir>/{report.json,run.jsonl,stderr.txt,exit}; exits with the binary's code.
# Needs: xvfb x11-utils dbus dbus-x11 (and gtk3, webkit2gtk-4.1).
set -uo pipefail

bin=$(realpath "$1"); media=$(realpath "$2"); strings=$(realpath "$3"); out="$4"; shift 4
mkdir -p "$out"; out=$(realpath "$out")
self=$(realpath "$0")

if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
  exec dbus-run-session -- "$self" "$bin" "$media" "$strings" "$out" "$@"
fi
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$(mktemp -d)}"
chmod 700 "$XDG_RUNTIME_DIR"
export NO_AT_BRIDGE=1
unset WAYLAND_DISPLAY
export DISPLAY=":${E2E_DISPLAY:-96}"
if [ "${E2E_COMPOSITING:-}" = 1 ]; then unset WEBKIT_DISABLE_COMPOSITING_MODE; else export WEBKIT_DISABLE_COMPOSITING_MODE=1; fi
Xvfb "$DISPLAY" -screen 0 1400x900x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null' EXIT
for _ in $(seq 1 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
xdpyinfo >/dev/null 2>&1 || { echo "Xvfb did not start"; exit 3; }
dbus-update-activation-environment DISPLAY >/dev/null 2>&1 || true

timeout --signal=KILL 480 "$bin" --pages "$media" --strings "$strings" --out "$out" \
  --exit-after-ms 420000 "$@" >"$out/run.jsonl" 2>"$out/stderr.txt"
code=$?
echo "$code" >"$out/exit"
grep '"event":"check"' "$out/run.jsonl" | sed -E 's/.*"name":"([^"]*)".*"pass":(true|false).*/\2 \1/' \
  | sed -e 's/^true/PASS/' -e 's/^false/FAIL/'
echo "-- exit $code"
[ "$code" = 0 ] || tail -n 20 "$out/stderr.txt"
exit "$code"
