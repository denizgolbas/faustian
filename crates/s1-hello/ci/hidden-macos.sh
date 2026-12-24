#!/usr/bin/env bash
# macOS hidden mode, the one local GUI checks use on a desk machine.
# usage: hidden-macos.sh <binary> <out-dir>
#  1. --hidden --screenshot: render_to_image still gives a frame, and LaunchServices never lists
#     the process as "Foreground" (a Dock app); it is sampled every ~20 ms while it runs.
#  2. --hidden alone: the default exit timer (30 s) quits the invisible process by itself.
set -euo pipefail
bin="$1"; out="$2"
mkdir -p "$out"

sample_types() {  # pid -> appends LaunchServices app types seen for that pid
  local pid=$1 file=$2
  while kill -0 "$pid" 2>/dev/null; do
    lsappinfo list 2>/dev/null | grep -oE "pid = $pid( [!a-z]+)* type=\"[A-Za-z]+\"" \
      | grep -oE 'type="[A-Za-z]+"' >>"$file" || true
    sleep 0.02
  done
}

# 1. screenshot + app type
types="$out/app-types.txt"; : >"$types"
"$bin" --hidden --screenshot "$out/shot.png" >"$out/screenshot.jsonl" 2>"$out/stderr.txt" &
pid=$!
sample_types "$pid" "$types"
wait "$pid" || true
cat "$out/screenshot.jsonl"
grep -q '"event":"screenshot".*"ok":true' "$out/screenshot.jsonl" || { echo "hidden screenshot failed"; cat "$out/stderr.txt"; exit 1; }
echo "app types seen: $(sort "$types" | uniq -c | tr '\n' ' ')"
if grep -q 'type="Foreground"' "$types"; then echo "hidden app was a Foreground (Dock) app"; exit 1; fi

# 2. default exit timer
start=$(date +%s)
"$bin" --hidden >"$out/timer.jsonl" 2>>"$out/stderr.txt" &
pid=$!
for _ in $(seq 1 90); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
if kill -0 "$pid" 2>/dev/null; then kill "$pid"; echo "hidden app still running after 45 s"; exit 1; fi
cat "$out/timer.jsonl"
grep -q '"timeout_quit"' "$out/timer.jsonl" || { echo "no timeout_quit event"; exit 1; }
echo "hidden app quit by itself after $(( $(date +%s) - start )) s"
