#!/usr/bin/env bash
# macOS hidden-mode run of the S1.2 island spike, as used on a desk machine.
# usage: hidden-macos.sh <binary> <out-dir> [extra args...]
#  - runs `--hidden --resize-test` (bridge pings, then the resize sweep) and keeps its JSONL;
#  - samples LaunchServices every ~20 ms while it runs: the process must never be a
#    "Foreground" (Dock) app and must never be the front application;
#  - fails if the island never got ready or no lag summary came out.
set -euo pipefail
bin="$1"; out="$2"; shift 2
mkdir -p "$out"
types="$out/app-types.txt"; fronts="$out/front-pids.txt"; : >"$types"; : >"$fronts"

"$bin" --hidden --resize-test --exit-after-ms 120000 "$@" >"$out/run.jsonl" 2>"$out/stderr.txt" &
pid=$!
while kill -0 "$pid" 2>/dev/null; do
  lsappinfo list 2>/dev/null | grep -oE "pid = $pid( [!a-z]+)* type=\"[A-Za-z]+\"" \
    | grep -oE 'type="[A-Za-z]+"' >>"$types" || true
  lsappinfo info -only pid "$(lsappinfo front 2>/dev/null)" 2>/dev/null \
    | grep -oE '[0-9]+' >>"$fronts" || true
  sleep 0.02
done
status=0; wait "$pid" || status=$?
cat "$out/run.jsonl"
echo "exit status: $status"
echo "app types seen: $(sort "$types" | uniq -c | tr '\n' ' ')"
fail=0
if grep -q 'type="Foreground"' "$types"; then echo "FAIL: hidden app was a Foreground (Dock) app"; fail=1; fi
if grep -qx "$pid" "$fronts"; then echo "FAIL: hidden app became the front application"; fail=1; fi
grep -q '"event":"ready"' "$out/run.jsonl" || { echo "FAIL: island never sent sys.ready"; fail=1; }
grep -q '"event":"resize_lag"' "$out/run.jsonl" || { echo "FAIL: no resize_lag summary"; fail=1; }
[ "$fail" = 0 ] && echo "hidden run OK (never Foreground, never front)"
exit "$fail"
