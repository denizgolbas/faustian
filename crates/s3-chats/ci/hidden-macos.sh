#!/usr/bin/env bash
# A hidden try of one S3 scenario on a desk Mac (RULES.md UPDATE 2). Not a measurement: the
# window is never shown, so the web views may get no animation frames, and the machine is in
# use. Numbers for the report come from run-mac.sh on a CI runner.
#
#   hidden-macos.sh <binary> <v2 extension/media> <strings.json> <out-dir> <scenario> [args ...]
#
# Same method as crates/s1-island/ci/bridge-macos.sh: the binary never runs on its own. It is
# wrapped in a throwaway .app whose Info.plist sets LSUIElement (no Dock icon, never
# activated), signed ad hoc, and started with `open -g -j -n` (background, hidden, new
# instance) plus `--hidden` (a window that is never shown or focused). While it runs,
# LaunchServices is asked for the app's type and for the front application; every sample goes
# to ls-samples.txt. The app must never be a "Foreground" (Dock) app and never the front
# application, and a run with fewer than 20 samples fails: no samples is no evidence. The
# .app is deleted at the end.
set -euo pipefail
bin="$1"; media="$(cd "$2" && pwd)"; strings="$(cd "$(dirname "$3")" && pwd)/$(basename "$3")"; out="$4"; scenario="$5"; shift 5
mkdir -p "$out"
out="$(cd "$out" && pwd)"
work="$(mktemp -d)"
app="$work/FaustianS3Try.app"
trap 'pkill -f "$app/Contents/MacOS/" 2>/dev/null || true; rm -rf "$work"' EXIT

mkdir -p "$app/Contents/MacOS"
cp "$bin" "$app/Contents/MacOS/faustian-s3-chats"
plist="$app/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Add :CFBundleIdentifier string dev.faustian.s3-chats-try" \
  -c "Add :CFBundleExecutable string faustian-s3-chats" \
  -c "Add :CFBundleName string FaustianS3Try" \
  -c "Add :CFBundlePackageType string APPL" "$plist" >/dev/null
/usr/libexec/PlistBuddy -c "Add :LSUIElement bool true" "$plist"
codesign --force --deep -s - "$app" 2>/dev/null

samples="$out/ls-samples.txt"; : >"$samples"
: >"$out/run.jsonl"; : >"$out/stderr.txt"
open -g -j -n -a "$app" --stdout "$out/run.jsonl" --stderr "$out/stderr.txt" \
  --args --hidden --scenario "$scenario" --pages "$media" --strings "$strings" --out "$out" \
  --exit-after-ms 240000 "$@"

pid=""
for _ in $(seq 1 100); do
  pid="$(pgrep -f "$app/Contents/MacOS/faustian-s3-chats" | head -n 1 || true)"
  [ -n "$pid" ] && break
  sleep 0.05
done
[ -n "$pid" ] || { echo "FAIL: the test app did not start"; exit 1; }

asn_of() { grep -oE '0x[0-9a-f]+-0x[0-9a-f]+' | head -n 1; }
asn=""
for _ in $(seq 1 100); do
  asn="$(lsappinfo find pid="$pid" 2>/dev/null | asn_of || true)"
  [ -n "$asn" ] && break
  sleep 0.05
done
[ -n "$asn" ] || { echo "FAIL: LaunchServices does not know the test app"; exit 1; }

n=0
deadline=$((SECONDS + 260))
while kill -0 "$pid" 2>/dev/null && [ "$SECONDS" -lt "$deadline" ]; do
  type="$(lsappinfo info -only ApplicationType "ASN:$asn:" 2>/dev/null | grep -oE '"[A-Za-z]+"$' | tr -d '"' || true)"
  front="$(lsappinfo front 2>/dev/null | asn_of || true)"
  n=$((n + 1)); echo "$n ${type:-none} ${front:-none}" >>"$samples"
done
if kill -0 "$pid" 2>/dev/null; then echo "FAIL: still running after 260 s, killed"; kill "$pid"; fi
sleep 0.2

sed -i '' '$d' "$samples" # the sample taken as the app quit
count=$(wc -l <"$samples" | tr -d ' ')
echo "LaunchServices samples: $count; app types seen: $(cut -d' ' -f2 "$samples" | sort | uniq -c | tr '\n' ' ')"
fail=0
if [ "$count" -lt 20 ]; then echo "FAIL: only $count samples"; fail=1; fi
if cut -d' ' -f2 "$samples" | grep -qx Foreground; then echo "FAIL: the test app was a Foreground (Dock) app"; fail=1; fi
if cut -d' ' -f3 "$samples" | grep -qx "$asn"; then echo "FAIL: the test app became the front application"; fail=1; fi
grep '"event":"check"' "$out/run.jsonl" | sed -E 's/.*"name":"([^"]*)".*"pass":(true|false).*/\2 \1/' \
  | sed -e 's/^true/PASS/' -e 's/^false/FAIL/' || true
[ -s "$out/report.json" ] || { echo "FAIL: no report"; tail -n 15 "$out/stderr.txt"; fail=1; }
[ "$fail" = 0 ] && echo "hidden run finished (never Foreground, never front)"
exit "$fail"
