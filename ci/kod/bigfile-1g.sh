#!/usr/bin/env bash
# ED-S4-09: 1 GB fixture run of the kod_bigfile probe. Run from the repository root.
#   ci/kod/bigfile-1g.sh <out-dir> [bytes] [cold]
# The fixture goes into a fresh temp dir (never the repo) and is deleted at the end.
# With "cold", the page cache is dropped before the second run (needs passwordless sudo:
# GitHub's Linux and macOS runners have it; Windows has no equivalent and skips it).
set -euo pipefail
out=$1; bytes=${2:-1073741824}; cold=${3:-}
base=${RUNNER_TEMP:-${TMPDIR:-/tmp}}
if command -v cygpath > /dev/null; then out=$(cygpath -u "$out"); base=$(cygpath -u "$base"); fi
mkdir -p "$out"
cargo build --locked --release -p kod_bigfile --example bigfile_probe
probe=target/release/examples/bigfile_probe
[ -x "$probe" ] || probe=$probe.exe
tmp=$(mktemp -d "$base/kod-bigfile.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
fixture=$tmp/fixture-1g.log
load() { (uptime 2>/dev/null || echo "uptime n/a") | sed 's/^ *//'; }
os=$(uname -s)
{
  echo "date_utc: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "uname: $(uname -srm)"
  echo "fixture: system temp dir, deleted after"
  echo "load_before_gen: $(load)"
} > "$out/machine.txt"
case "$os" in
  Darwin) sysctl -n machdep.cpu.brand_string hw.ncpu hw.memsize >> "$out/machine.txt" ;;
  Linux) { nproc; grep -m1 'model name' /proc/cpuinfo; grep MemTotal /proc/meminfo; df -h "$tmp" | tail -1; } >> "$out/machine.txt" ;;
  *) { echo "NUMBER_OF_PROCESSORS=${NUMBER_OF_PROCESSORS:-?}"; echo "PROCESSOR_IDENTIFIER=${PROCESSOR_IDENTIFIER:-?}"; } >> "$out/machine.txt" ;;
esac

"$probe" gen "$fixture" "$bytes" 2>> "$out/machine.txt"
drop_cache() {
  case "$os" in
    Linux) sync && echo 3 | sudo -n tee /proc/sys/vm/drop_caches > /dev/null ;;
    Darwin) sync && sudo -n purge ;;
    *) return 1 ;;
  esac
}
: > "$out/runs.jsonl"
echo "load_before_runs: $(load)" >> "$out/machine.txt"
"$probe" run "$fixture" warm-after-gen 4 | tee -a "$out/runs.jsonl"
if [ "$cold" = cold ]; then
  if drop_cache; then
    "$probe" run "$fixture" cold 4 | tee -a "$out/runs.jsonl"
  else
    echo "cold: page cache could not be dropped on $os; skipped" | tee -a "$out/machine.txt"
  fi
fi
"$probe" run "$fixture" warm 4 | tee -a "$out/runs.jsonl"
echo "load_after_runs: $(load)" >> "$out/machine.txt"
"$probe" truncate "$fixture" 4 | tee "$out/truncate.json"
