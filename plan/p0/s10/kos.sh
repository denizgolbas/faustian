#!/usr/bin/env bash
# S10: v3 (GPUI texture) and v2 (preview chain), alternating, N runs of SECS each, sampled by olc.py.
# usage: S10=<spike folder> KARELER=<frames dir> kos.sh <out dir> [runs=5] [secs=60]
# The spike (crates/sim_kare: s10-gpui and kareler; v2/: hub.js, exthost.js, page.html) is throwaway
# code outside this repository (s10-simulator-dokusu.md). Build it with `cargo build --release
# --bins` in its folder; make the frames with `target/release/kareler <screenshot.png> <dir>`.
set -u
here="$(cd "$(dirname "$0")" && pwd)"
spike="${S10:?S10: the spike folder}"; frames="${KARELER:?KARELER: the frames folder}"
out="$1"; runs="${2:-5}"; secs="${3:-60}"
mkdir -p "$out"; : > "$out/sonuc.jsonl"; : > "$out/yuk.txt"
# The front app once a second: shows that no process of the run came to the front.
( while true; do p=$(lsappinfo info -only pid "$(lsappinfo front)" | grep -o '[0-9]*'); echo "$(date +%T) $p $(ps -o comm= -p "$p" | cut -c1-80)"; sleep 1; done ) > "$out/on-uygulama.log" 2>&1 &
watcher=$!
trap 'kill $watcher 2>/dev/null' EXIT
for i in $(seq 1 "$runs"); do
  echo "$(date +%T) v3 #$i yuk $(sysctl -n vm.loadavg)" >> "$out/yuk.txt"
  python3 "$here/olc.py" v3-gpui 3 "$out/sonuc.jsonl" -- "$spike/target/release/s10-gpui" --frames "$frames" --secs "$secs" --warmup 3 >/dev/null 2>&1
  echo "$(date +%T) v2 #$i yuk $(sysctl -n vm.loadavg)" >> "$out/yuk.txt"
  python3 "$here/olc.py" v2-chain 3 "$out/sonuc.jsonl" -- node "$spike/v2/exthost.js" "$frames" --secs "$secs" --warmup 3 >/dev/null 2>&1
done
echo "$(date +%T) bitti yuk $(sysctl -n vm.loadavg)" >> "$out/yuk.txt"
