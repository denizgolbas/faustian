#!/usr/bin/env bash
# macOS: run the probe window hidden (Accessory app: no Dock icon, never activated, window never
# shown) and read its tree back through NSAccessibility from inside the process.
# While it runs, LaunchServices is sampled; a "Foreground" app type fails the run.
# usage: self-probe-macos.sh <binary> <out-dir>
set -euo pipefail
bin="$1"; out="$2"
mkdir -p "$out"
types="$out/app-types.txt"; : >"$types"
"$bin" --hidden --self-probe --exit-after-ms 20000 --dump-tree "$out/gpui-tree.json" \
  >"$out/self-probe.jsonl" 2>"$out/stderr.txt" &
pid=$!
while kill -0 "$pid" 2>/dev/null; do
  lsappinfo list 2>/dev/null | grep -oE "pid = $pid( [!a-z]+)* type=\"[A-Za-z]+\"" \
    | grep -oE 'type="[A-Za-z]+"' >>"$types" || true
  sleep 0.05
done
wait "$pid" || true
echo "app types seen: $(sort "$types" | uniq -c | tr '\n' ' ')"
if grep -q 'type="Foreground"' "$types"; then echo "probe app was a Foreground (Dock) app"; exit 1; fi
grep '"event":"check"' "$out/self-probe.jsonl" || true
grep -q '"self_probe_done"' "$out/self-probe.jsonl" || { echo "self-probe did not finish"; tail -40 "$out/stderr.txt"; exit 1; }
# A run that writes fewer checks than expected (e.g. no content view found) must not pass.
want=13  # macos_probe::CHECKS: 10 elements + field echo + button press + editor line
total=$(grep -c '"event":"check"' "$out/self-probe.jsonl" || true)
passed=$(grep '"event":"check"' "$out/self-probe.jsonl" | grep -c '"ok":true' || true)
echo "checks: $passed/$total passed, $want expected"
[ "$total" -eq "$want" ] && [ "$passed" -eq "$want" ] || { echo "macOS self-probe failed"; exit 1; }
echo "all macOS self-probe checks passed"
