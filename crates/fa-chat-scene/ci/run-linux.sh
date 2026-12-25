#!/usr/bin/env bash
# Runs the chat scene once, headless: Xvfb, no window manager, a session bus. No window is ever
# shown on a real screen.
#
#   run-linux.sh <fa-chat-scene binary> <v2 extension/media> <strings.json> <out-dir>
#
# strings.json: crates/s3-chats/ci/prepare.sh. Compositing is off (no GPU on a runner; see
# crates/fa-islands-e2e/ci/run-linux.sh). Writes <out-dir>/{scene.json,run.jsonl,stderr.txt,
# answer.png,back.png,exit}; exits with the binary's code.
# Needs: xvfb x11-utils dbus imagemagick (and gtk3, webkit2gtk-4.1).
set -uo pipefail

bin=$(realpath "$1"); media=$(realpath "$2"); strings=$(realpath "$3"); out="$4"
mkdir -p "$out"; out=$(realpath "$out")
self=$(realpath "$0")

if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
  exec dbus-run-session -- "$self" "$bin" "$media" "$strings" "$out"
fi
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$(mktemp -d)}"
chmod 700 "$XDG_RUNTIME_DIR"
export NO_AT_BRIDGE=1
unset WAYLAND_DISPLAY
export DISPLAY=":${SCENE_DISPLAY:-97}"
export WEBKIT_DISABLE_COMPOSITING_MODE=1
Xvfb "$DISPLAY" -screen 0 1000x760x24 >/dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null' EXIT
for _ in $(seq 1 50); do xdpyinfo >/dev/null 2>&1 && break; sleep 0.1; done
xdpyinfo >/dev/null 2>&1 || { echo "Xvfb did not start"; exit 3; }
dbus-update-activation-environment DISPLAY >/dev/null 2>&1 || true

timeout --signal=KILL 240 "$bin" --media "$media" --strings "$strings" --out "$out" \
  >"$out/run.jsonl" 2>"$out/stderr.txt"
code=$?
echo "$code" >"$out/exit"
grep '"check"' "$out/run.jsonl" | sed -E 's/.*"check":"([^"]*)".*"pass":(true|false).*/\2 \1/' \
  | sed -e 's/^true/PASS/' -e 's/^false/FAIL/'
echo "-- exit $code"
[ "$code" = 0 ] || tail -n 20 "$out/stderr.txt"
exit "$code"
