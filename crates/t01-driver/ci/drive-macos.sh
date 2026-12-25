#!/usr/bin/env bash
# T-0.1 on macOS: the driver scenario against the demo app in the hidden mode, on a desk
# machine (no macOS CI runner takes jobs for free). The method is RULES.md UPDATE 2, as in
# crates/s1-island/ci/bridge-macos.sh (wqeph2):
#   usage: drive-macos.sh <faustian-t01 binary> <t01-drive binary> <out-dir> [t01-drive args...]
# The app binary is wrapped in a throwaway .app whose Info.plist sets LSUIElement (no Dock
# icon, never activated), signed ad hoc; t01-drive starts it with `open -g -j -n` and
# `--hidden` (Accessory policy, a window that is never shown or focused; frames are drawn by
# hand). While it runs, LaunchServices is asked for the app's type and for the front
# application's ASN; every sample goes to ls-samples.txt. The app must never be a Foreground
# (Dock) app and never the front application; fewer than 20 samples fails (no evidence).
set -euo pipefail
app_bin="$1"; drive_bin="$2"; out="$3"; shift 3
mkdir -p "$out"; out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
app="$work/FaustianT01DriverTest.app"
trap 'pkill -f "$app/Contents/MacOS/" 2>/dev/null || true; rm -rf "$work"' EXIT

mkdir -p "$app/Contents/MacOS"
cp "$app_bin" "$app/Contents/MacOS/faustian-t01"
plist="$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string dev.faustian.t01-driver-test" \
  -c "Add :CFBundleExecutable string faustian-t01" \
  -c "Add :CFBundleName string FaustianT01DriverTest" \
  -c "Add :CFBundlePackageType string APPL" "$plist" >/dev/null
/usr/libexec/PlistBuddy -c "Add :LSUIElement bool true" "$plist"
codesign --force --deep -s - "$app" 2>/dev/null

"$drive_bin" --open-app "$app" --out "$out" --app-arg --hidden "$@" >"$out/drive.txt" 2>&1 &
drive=$!

samples="$out/ls-samples.txt"; : >"$samples"
asn_of() { grep -oE '0x[0-9a-f]+-0x[0-9a-f]+' | head -n 1; }
n=0; asn=""; seen=0; deadline=$((SECONDS + 300))
while kill -0 "$drive" 2>/dev/null && [ "$SECONDS" -lt "$deadline" ]; do
  # Each repeat is a new app process; follow whichever one is running.
  pid="$(pgrep -f "$app/Contents/MacOS/faustian-t01" | head -n 1 || true)"
  [ -n "$pid" ] || { sleep 0.05; continue; } # between repeats: no app yet
  seen=1
  asn="$(lsappinfo find pid="$pid" 2>/dev/null | asn_of || true)"
  [ -n "$asn" ] || { sleep 0.05; continue; }
  type="$(lsappinfo info -only ApplicationType "ASN:$asn:" 2>/dev/null | grep -oE '"[A-Za-z]+"$' | tr -d '"' || true)"
  front="$(lsappinfo front 2>/dev/null | asn_of || true)"
  [ -n "$type" ] || continue # the app quit between the two calls
  n=$((n + 1)); echo "$n $type ${front:-none} $asn" >>"$samples"
done
if kill -0 "$drive" 2>/dev/null; then echo "FAIL: t01-drive still running after 300 s, killed"; kill "$drive"; fi
set +e; wait "$drive"; rc=$?; set -e
cat "$out/drive.txt"

count=$(wc -l <"$samples" | tr -d ' ')
echo "LaunchServices samples: $count; app types seen: $(cut -d' ' -f2 "$samples" | sort | uniq -c | tr '\n' ' ')"
fail=0
[ "$seen" = 1 ] || { echo "FAIL: the app never ran"; fail=1; }
if [ "$count" -lt 20 ]; then echo "FAIL: only $count samples"; fail=1; fi
if cut -d' ' -f2 "$samples" | grep -qx Foreground; then echo "FAIL: the test app was a Foreground (Dock) app"; fail=1; fi
if awk '$3 == $4 { found = 1 } END { exit !found }' "$samples"; then echo "FAIL: the test app became the front application"; fail=1; fi
[ "$rc" = 0 ] || { echo "FAIL: t01-drive exited $rc"; fail=1; }
[ "$fail" = 0 ] && echo "macOS run OK (never Foreground, never front)"
exit "$fail"
