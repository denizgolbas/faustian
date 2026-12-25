#!/usr/bin/env bash
# UI-S1.7 on macOS: the scripted focus test (s1-focus) in the hidden mode, on a desk machine.
# There is no macOS CI runner on pull requests, so this is how it is run by hand.
#   macos.sh <binary> <out-dir> <key table>
#
# Same method as crates/s1-island/ci/bridge-macos.sh (RULES.md UPDATE 2): the binary never
# runs on its own. It is wrapped in a throwaway .app whose Info.plist sets LSUIElement (no Dock
# icon, never activated), signed ad hoc, and started with `open -g -j -n` (background, hidden,
# new instance) plus `--hidden` (Accessory policy, a window that is never shown or focused).
# The test's keys are NSEvents the app makes for its own window; nothing is typed anywhere
# else. While it runs, LaunchServices is asked for the app's type and for the front
# application's ASN as fast as two `lsappinfo` calls allow; every sample goes to
# ls-samples.txt (`<n> <type> <front ASN>`). The app must never be a "Foreground" (Dock) app
# and never the front application; a run with fewer than 20 samples, or a sample without a
# type, fails: no samples is no evidence. The .app is deleted at the end.
set -euo pipefail
bin="$1"; out="$2"; keys="$3"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
app="$work/FaustianFocusTest.app"
trap 'pkill -f "$app/Contents/MacOS/" 2>/dev/null || true; rm -rf "$work"' EXIT

mkdir -p "$app/Contents/MacOS"
cp "$bin" "$app/Contents/MacOS/faustian-focus"
plist="$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string dev.faustian.s1-focus-test" \
  -c "Add :CFBundleExecutable string faustian-focus" \
  -c "Add :CFBundleName string FaustianFocusTest" \
  -c "Add :CFBundlePackageType string APPL" "$plist" >/dev/null
/usr/libexec/PlistBuddy -c "Add :LSUIElement bool true" "$plist"
codesign --force --deep -s - "$app" 2>/dev/null

samples="$out/ls-samples.txt"; : >"$samples"
: >"$out/run.jsonl"; : >"$out/stderr.txt"
open -g -j -n -a "$app" --stdout "$out/run.jsonl" --stderr "$out/stderr.txt" \
  --args --hidden --keys "$keys" --focus-test --exit-after-ms 90000

pid=""
for _ in $(seq 1 100); do
  pid="$(pgrep -f "$app/Contents/MacOS/faustian-focus" | head -n 1 || true)"
  [ -n "$pid" ] && break
  sleep 0.05
done
[ -n "$pid" ] || { echo "FAIL: the test app did not start"; exit 1; }

# The app's LaunchServices ASN ("0x0-0x…"); `lsappinfo front` prints the front app's in the
# same form.
asn_of() { grep -oE '0x[0-9a-f]+-0x[0-9a-f]+' | head -n 1; }
asn=""
for _ in $(seq 1 100); do
  asn="$(lsappinfo find pid="$pid" 2>/dev/null | asn_of || true)"
  [ -n "$asn" ] && break
  sleep 0.05
done
[ -n "$asn" ] || { echo "FAIL: LaunchServices does not know the test app"; exit 1; }
echo "test app ASN: $asn" >"$out/ls-asn.txt"

n=0; started=$(python3 -c 'import time; print(time.time())')
deadline=$((SECONDS + 100))
while kill -0 "$pid" 2>/dev/null && [ "$SECONDS" -lt "$deadline" ]; do
  type="$(lsappinfo info -only ApplicationType "ASN:$asn:" 2>/dev/null | grep -oE '"[A-Za-z]+"$' | tr -d '"' || true)"
  front="$(lsappinfo front 2>/dev/null | asn_of || true)"
  # The last sample may race the app's exit; it is dropped below.
  n=$((n + 1)); echo "$n ${type:-none} ${front:-none}" >>"$samples"
done
took=$(python3 -c "import time; print(round(time.time() - $started, 2))")
if kill -0 "$pid" 2>/dev/null; then echo "FAIL: still running after 100 s, killed"; kill "$pid"; fi
sleep 0.2

sed -i '' '$d' "$samples" # the sample taken as the app quit
count=$(wc -l <"$samples" | tr -d ' ')
echo "LaunchServices samples: $count in $took s"
echo "app types seen: $(cut -d' ' -f2 "$samples" | sort | uniq -c | tr '\n' ' ')"
fail=0
if [ "$count" -lt 20 ]; then echo "FAIL: only $count samples"; fail=1; fi
if cut -d' ' -f2 "$samples" | grep -qx none; then echo "FAIL: a sample without the app's type"; fail=1; fi
if cut -d' ' -f2 "$samples" | grep -qx Foreground; then echo "FAIL: the test app was a Foreground (Dock) app"; fail=1; fi
if cut -d' ' -f3 "$samples" | grep -qx "$asn"; then echo "FAIL: the test app became the front application"; fail=1; fi
report="$(grep '"event":"focus_test"' "$out/run.jsonl" || true)"
if [ -z "$report" ]; then
  echo "FAIL: no focus_test report"; tail -n 20 "$out/run.jsonl" "$out/stderr.txt"; fail=1
else
  printf '%s\n' "$report" >"$out/focus.json"
  python3 -c '
import json, sys
r = json.load(open(sys.argv[1]))
for c in r["checks"]:
    ms = "" if c.get("ms") is None else " (%s ms)" % c["ms"]
    print(("PASS" if c["pass"] else "FAIL") + " focus: " + c["name"] + ms + ("" if c["pass"] else " -- " + c.get("detail", "")))
print("focus test pass:", r["pass"], "keys:", r["keys"], "keyboard:", r["keyboard"])
sys.exit(0 if r["pass"] else 1)
' "$out/focus.json" || fail=1
fi
[ "$fail" = 0 ] && echo "focus run OK (never Foreground, never front)"
exit "$fail"
