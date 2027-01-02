#!/usr/bin/env bash
# ED-S4-03: run the kod_rope `open` bench at every CHUNK_MAX and chunk layout.
# One build at a time; each result file records the load average before and after its run.
# Layouts: inline / boxed chunks, with (`-wide`, feature wide-bits) or without the 4-byte-char
# bitmap. Since z10zfo "inline" has no bitmap; before it, it had one (and "-nowide" had none).
#
#   ci/kod/rope-open-sweep.sh <out-dir> [sizes] [layouts]
#   ci/kod/rope-open-sweep.sh spikes/zw4cd2/sonuclar/yerel-macos "64 128 256 512 1024" "inline boxed"
set -euo pipefail
cd "$(dirname "$0")/../.."
out=${1:?usage: rope-open-sweep.sh <out-dir> [sizes] [layouts]}
sizes=${2:-64 128 256 512 1024}
layouts=${3:-inline boxed}
mkdir -p "$out"

load() {
  if [ -r /proc/loadavg ]; then cut -d' ' -f1-3 /proc/loadavg
  elif command -v sysctl >/dev/null 2>&1 && sysctl -n vm.loadavg >/dev/null 2>&1; then sysctl -n vm.loadavg | tr -d '{}' | xargs
  else echo n/a; fi
}

for layout in $layouts; do
  case $layout in
    inline) features=--features= ;;
    boxed) features=--features=boxed-chunks ;;
    inline-wide) features=--features=wide-bits ;;
    boxed-wide) features=--features=boxed-chunks,wide-bits ;;
    *) echo "unknown layout $layout (inline, boxed, inline-wide, boxed-wide)" >&2; exit 2 ;;
  esac
  for n in $sizes; do
    file="$out/chunk-$n-$layout.md"
    # Build first, so the load line below is not taken during compilation.
    KOD_ROPE_CHUNK_MAX=$n cargo bench --locked -q -p kod_rope "$features" --bench open --no-run 2>/dev/null
    {
      echo "load average before: $(load)"
      echo
      KOD_ROPE_CHUNK_MAX=$n cargo bench --locked -q -p kod_rope "$features" --bench open 2>/dev/null
      echo
      echo "load average after: $(load)"
    } > "$file"
    echo "wrote $file"
  done
done
