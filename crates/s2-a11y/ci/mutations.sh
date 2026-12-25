#!/usr/bin/env bash
# Self-test of an OS probe: run it once per deliberate tree defect (S2_A11Y_BREAK, see
# src/view.rs `Break`) and require that it FAILS every time. A probe that stays green with a
# broken tree is a hole in the probe, so this script then fails. A run counts as caught only if
# the probe exits non-zero AND writes at least one failing check; a crash without a failing
# check (no display, no bus) is reported as "error" and counts as a hole too.
# usage: mutations.sh <out-dir> <probe command...>   ("{out}" in the command is replaced by a
#        per-mutation output directory)
set -uo pipefail
out="$1"; shift
mkdir -p "$out"
log="$out/mutations.jsonl"; : >"$log"
names=(list-label list-as-group item-names items-as-group button-role button-password
       status-as-label editor-label caret-node heading-label)
holes=0
for name in "${names[@]}"; do
  dir="$out/$name"
  cmd=("${@//\{out\}/$dir}")
  S2_A11Y_BREAK="$name" "${cmd[@]}" >"$out/$name.txt" 2>&1
  rc=$?
  failed=$(cat "$dir"/*.jsonl 2>/dev/null | grep -E '"event": ?"check"' | grep -E '"ok": ?false' \
    | grep -oE '"name": ?"[^"]*"' | sed -E 's/"name": ?//' | tr '\n' ' ')
  if [ "$rc" -ne 0 ] && [ -n "$failed" ]; then verdict=red
  elif [ "$rc" -ne 0 ]; then verdict=error; holes=$((holes + 1))
  else verdict=GREEN; holes=$((holes + 1)); fi
  printf '%-18s %-5s failed checks: %s\n' "$name" "$verdict" "${failed:-none}"
  printf '{"event":"mutation","name":"%s","probe_exit":%d,"caught":%s,"failed_checks":"%s"}\n' \
    "$name" "$rc" "$([ "$verdict" = red ] && echo true || echo false)" "$(echo "$failed" | sed 's/"/\\"/g')" >>"$log"
done
echo "mutations not caught: $holes of ${#names[@]}"
[ "$holes" -eq 0 ]
