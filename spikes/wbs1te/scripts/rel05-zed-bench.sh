#!/usr/bin/env bash
# REL-0.5 bench: per-file deltas between real Zed Linux x64 releases (the pairs of plan §3.9).
# Usage: rel05-zed-bench.sh <wbs-delta binary> <dir with 1.29.2/ 1.29.3/ 1.32.0/ 1.33.0/ trees> <out dir>
# Each step runs under /usr/bin/time so the peak memory is on record.
set -euo pipefail
BIN=$1; Z=$2; OUT=$3
mkdir -p "$OUT"
timed() { # label, command…
  local label=$1; shift
  if [ "$(uname)" = Darwin ]; then /usr/bin/time -l "$@" 2> "$OUT/$label.time" > "$OUT/$label.json"
  else /usr/bin/time -v "$@" 2> "$OUT/$label.time" > "$OUT/$label.json"; fi
  echo "== $label"; cat "$OUT/$label.json"; grep -E "real|maximum resident|Maximum resident|Elapsed" "$OUT/$label.time" || true
}
pair() { # name, from, to, algo, extra args…
  local name=$1 from=$2 to=$3 algo=$4; shift 4
  rm -rf "$OUT/$name-$algo.staging"
  timed "$name-$algo-build" "$BIN" build "$algo" "$Z/$from" "$Z/$to" "$OUT/$name-$algo.tar" "$@"
  timed "$name-$algo-apply" "$BIN" apply "$Z/$from" "$OUT/$name-$algo.tar" "$OUT/$name-$algo.staging"
  diff -r "$Z/$to" "$OUT/$name-$algo.staging" && echo "== $name-$algo: staging tree is identical to $to"
  rm -rf "$OUT/$name-$algo.staging"
}
case "${4:-all}" in
  hotfix-bidiff) pair hotfix 1.29.2 1.29.3 bidiff ;;
  weekly-bidiff) pair weekly 1.32.0 1.33.0 bidiff ;;
  hotfix-bidiff-par) pair hotfix-par 1.29.2 1.29.3 bidiff 8 4194304 ;;
  weekly-bidiff-par) pair weekly-par 1.32.0 1.33.0 bidiff 8 4194304 ;;
  hotfix-qbsdiff) pair hotfix 1.29.2 1.29.3 qbsdiff ;;
  weekly-qbsdiff) pair weekly 1.32.0 1.33.0 qbsdiff ;;
  full) timed full-1.29.3 "$BIN" fullsize "$Z/1.29.3"; timed full-1.33.0 "$BIN" fullsize "$Z/1.33.0" ;;
  all) echo "pick one step"; exit 2 ;;
  *) echo "step: hotfix-bidiff | weekly-bidiff | hotfix-bidiff-par | weekly-bidiff-par | hotfix-qbsdiff | weekly-qbsdiff | full"; exit 2 ;;
esac
