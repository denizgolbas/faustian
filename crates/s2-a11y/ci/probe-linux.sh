#!/usr/bin/env bash
# Linux CI: Xvfb + a private D-Bus session + the AT-SPI bus with accessibility switched on (what
# a desktop does when Orca starts), then the probe window, then the AT-SPI probe.
# usage: probe-linux.sh <binary> <out-dir>       (CI runners only: it types with xdotool)
set -euo pipefail
bin="$(realpath "$1")"; out="$(realpath -m "$2")"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
export DISPLAY=:99
Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 &
xvfb=$!
for _ in $(seq 1 50); do xdpyinfo -display :99 >/dev/null 2>&1 && break; sleep 0.1; done
unset WAYLAND_DISPLAY

rc=0
dbus-run-session -- bash -s "$bin" "$out" "$here" <<'INNER' || rc=$?
set -euo pipefail
bin="$1"; out="$2"; here="$3"
launcher=""
for c in /usr/libexec/at-spi-bus-launcher /usr/lib/at-spi2-core/at-spi-bus-launcher; do
  [ -x "$c" ] && { launcher="$c"; break; }
done
[ -n "$launcher" ] || { echo "no at-spi-bus-launcher" >&2; exit 1; }
echo "at-spi bus launcher: $launcher"
"$launcher" --launch-immediately >"$out/at-spi-bus.log" 2>&1 &
for _ in $(seq 1 50); do
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.a11y.Bus.GetAddress >/dev/null 2>&1 && break
  sleep 0.1
done
# Screen readers flip this on; AccessKit's Linux adapter only registers while it is true.
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>'
gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
  --method org.freedesktop.DBus.Properties.Get org.a11y.Status IsEnabled | tee "$out/is-enabled.txt"

echo "starting probe window"
"$bin" --exit-after-ms 90000 --dump-tree "$out/gpui-tree.json" >"$out/app.jsonl" 2>"$out/app-stderr.txt" &
app=$!
rc=0
python3 "$here/probe-linux.py" "$app" "$out" || rc=$?
kill "$app" 2>/dev/null || true
wait "$app" 2>/dev/null || true
exit $rc
INNER
kill "$xvfb" 2>/dev/null || true
wait "$xvfb" 2>/dev/null || true   # the next run (mutations.sh) reuses :99
exit $rc
