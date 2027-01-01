#!/usr/bin/env bash
# UI-1.28 (vzc23z), Linux: the app's GPUI skeleton (examples/skeleton_probe.rs) read through
# AT-SPI, the API Orca reads. Xvfb, a private D-Bus session and the AT-SPI bus with
# accessibility switched on (what a desktop does when Orca starts), then the window, then
# probe-linux.py. CI runners only.
# usage: probe-linux.sh <skeleton_probe binary> <out-dir> [--break live|band]
set -euo pipefail
bin="$(realpath "$1")"; out="$(realpath -m "$2")"; shift 2
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
export DISPLAY=:98
Xvfb :98 -screen 0 1280x800x24 >/dev/null 2>&1 &
xvfb=$!
for _ in $(seq 1 50); do xdpyinfo -display :98 >/dev/null 2>&1 && break; sleep 0.1; done
unset WAYLAND_DISPLAY

rc=0
dbus-run-session -- bash -s "$bin" "$out" "$here" "$@" <<'INNER' || rc=$?
set -euo pipefail
bin="$1"; out="$2"; here="$3"; shift 3
launcher=""
for c in /usr/libexec/at-spi-bus-launcher /usr/lib/at-spi2-core/at-spi-bus-launcher; do
  [ -x "$c" ] && { launcher="$c"; break; }
done
[ -n "$launcher" ] || { echo "no at-spi-bus-launcher" >&2; exit 1; }
"$launcher" --launch-immediately >"$out/at-spi-bus.log" 2>&1 &
for _ in $(seq 1 50); do
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.a11y.Bus.GetAddress >/dev/null 2>&1 && break
  sleep 0.1
done
# A screen reader switches this on; AccessKit's Linux adapter registers only while it is true.
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
"$bin" --exit-after-ms 60000 --dump-tree "$out/gpui-tree.json" "$@" >"$out/app.jsonl" 2>"$out/app-stderr.txt" &
app=$!
rc=0
python3 "$here/probe-linux.py" "$app" "$out" || rc=$?
kill "$app" 2>/dev/null || true
wait "$app" 2>/dev/null || true
exit $rc
INNER
kill "$xvfb" 2>/dev/null || true
wait "$xvfb" 2>/dev/null || true
exit $rc
