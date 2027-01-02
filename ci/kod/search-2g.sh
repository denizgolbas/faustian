#!/usr/bin/env bash
# ED-S4-11, §8 "search across a 2 GB monorepo (vs rg)": generates the tree, then times a plain
# Rust scan (kod_bench search_probe) and ripgrep on it: 3 runs each with a warm page cache. With
# `cold` (Linux, passwordless sudo) each tool first gets one run right after the page cache is
# dropped.
#
#   ci/kod/search-2g.sh <dir> [bytes, default 2 GiB] [cold]
set -euo pipefail
cd "$(dirname "$0")/../.."
dir=$1
bytes=${2:-2147483648}
mode=${3:-warm}
rg=${RG:-rg}
"$rg" --version | head -1 >&2
cargo build --locked --release -p kod_bench --example search_probe >&2
probe=target/release/examples/search_probe
rm -rf "$dir"
"$probe" gen "$dir" "$bytes"
if [ "$mode" = cold ]; then
  for tool in ours rg; do
    sync
    echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null
    "$probe" run "$dir" 1 "$rg" "$tool" cold
  done
fi
"$probe" run "$dir" 3 "$rg" both warm
rm -rf "$dir"
