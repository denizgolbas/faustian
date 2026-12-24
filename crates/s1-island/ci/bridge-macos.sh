#!/usr/bin/env bash
# UI-S1.6 on macOS: the scripted bridge test (s1-bridge) in the hidden mode, on a desk
# machine. There is no macOS CI runner for this, so this is the only way it runs.
# usage: [MODE=probe] bridge-macos.sh <binary> <out-dir>
#   MODE=probe runs the probe page instead (`--resize-test`: bridge pings, then the resize
#   sweep) and checks that it got ready and wrote its lag summary.
#
# The binary never runs on its own: it is wrapped in a throwaway .app whose Info.plist sets
# LSUIElement (no Dock icon, never activated), signed ad hoc, and started with
# `open -g -j -n` (background, hidden, new instance), plus `--hidden` (Accessory policy, a
# window that is never shown or focused). LaunchServices is sampled every ~20 ms while it
# runs: the app must never be a "Foreground" (Dock) app and never the front application.
# The .app is deleted at the end.
set -euo pipefail
bin="$1"; out="$2"; mode="${MODE:-bridge}"
case "$mode" in
  bridge) run_args=(--bridge-test) ;;
  probe) run_args=(--resize-test) ;;
  *) echo "unknown MODE: $mode"; exit 2 ;;
esac
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
app="$work/FaustianIslandBridgeTest.app"
trap 'pkill -f "$app/Contents/MacOS/" 2>/dev/null || true; rm -rf "$work"' EXIT

mkdir -p "$app/Contents/MacOS"
cp "$bin" "$app/Contents/MacOS/faustian-island"
plist="$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string dev.faustian.s1-island-bridge-test" \
  -c "Add :CFBundleExecutable string faustian-island" \
  -c "Add :CFBundleName string FaustianIslandBridgeTest" \
  -c "Add :CFBundlePackageType string APPL" "$plist" >/dev/null
/usr/libexec/PlistBuddy -c "Add :LSUIElement bool true" "$plist"
codesign --force --deep -s - "$app" 2>/dev/null

types="$out/app-types.txt"; fronts="$out/front-pids.txt"; : >"$types"; : >"$fronts"
: >"$out/run.jsonl"; : >"$out/stderr.txt"
open -g -j -n -a "$app" --stdout "$out/run.jsonl" --stderr "$out/stderr.txt" \
  --args --hidden "${run_args[@]}" --exit-after-ms 90000

pid=""
for _ in $(seq 1 100); do
  pid="$(pgrep -f "$app/Contents/MacOS/faustian-island" | head -n 1 || true)"
  [ -n "$pid" ] && break
  sleep 0.05
done
[ -n "$pid" ] || { echo "FAIL: the test app did not start"; exit 1; }

deadline=$((SECONDS + 100))
while kill -0 "$pid" 2>/dev/null && [ "$SECONDS" -lt "$deadline" ]; do
  lsappinfo list 2>/dev/null | grep -oE "pid = $pid( [!a-z]+)* type=\"[A-Za-z]+\"" \
    | grep -oE 'type="[A-Za-z]+"' >>"$types" || true
  lsappinfo info -only pid "$(lsappinfo front 2>/dev/null)" 2>/dev/null \
    | grep -oE '[0-9]+' >>"$fronts" || true
  sleep 0.02
done
if kill -0 "$pid" 2>/dev/null; then echo "FAIL: still running after 100 s, killed"; kill "$pid"; fi
sleep 0.2

echo "app types seen: $(sort "$types" | uniq -c | tr '\n' ' ')"
fail=0
if grep -q 'type="Foreground"' "$types"; then echo "FAIL: the test app was a Foreground (Dock) app"; fail=1; fi
if grep -qx "$pid" "$fronts"; then echo "FAIL: the test app became the front application"; fail=1; fi
report="$(grep '"event":"bridge_test"' "$out/run.jsonl" || true)"
if [ "$mode" = probe ]; then
  for event in ready bridge_ping resize_lag island_state; do
    grep -q "\"event\":\"$event\"" "$out/run.jsonl" || { echo "FAIL: no $event event"; fail=1; }
  done
  grep -E '"event":"(ready|bridge_ping|island_state|navigation_denied|bad_message)"' "$out/run.jsonl" || true
elif [ -z "$report" ]; then
  echo "FAIL: no bridge_test report"; tail -n 20 "$out/run.jsonl" "$out/stderr.txt"; fail=1
else
  printf '%s\n' "$report" >"$out/bridge.json"
  python3 -c '
import json, sys
r = json.load(open(sys.argv[1]))
for c in r["checks"]:
    print(("PASS" if c["pass"] else "FAIL") + " bridge: " + c["name"] + ("" if c["pass"] else " -- " + c["detail"]))
print("bridge test pass:", r["pass"])
sys.exit(0 if r["pass"] else 1)
' "$out/bridge.json" || fail=1
fi
[ "$fail" = 0 ] && echo "$mode run OK (never Foreground, never front)"
exit "$fail"
