#!/bin/bash
# The HUB-02 / T-0.4 matrix: v2's tests, unchanged, against {Node hub, SEA hub} × {Node MCP, Rust MCP over sock, http, acp}.
#   oracle/matrix.sh <out dir>
set -u
HERE="$(cd "$(dirname "$0")/.." && pwd)"
OUT="${1:-/tmp/nbhdjh-matrix}"; mkdir -p "$OUT"
run() { local name="$1"; shift; node "$HERE/oracle/run.js" "$@" > "$OUT/$name.txt" 2>&1; echo "$name exit $?"; sed -n '/=== summary/,$p' "$OUT/$name.txt" | grep -E "^(FAIL|oracle)"; }
run sea-hub        --hub=sea --suite=hub
run sea-rust-sock  --hub=sea --mcp=rust --suite=mcp --mcp-args="stdio"
run sea-rust-http  --hub=sea --mcp=rust --suite=mcp --mcp-args="stdio --via=http"
run sea-rust-acp   --hub=sea --mcp=rust --suite=mcp --mcp-args="stdio --via=acp"
run node-rust-sock --hub=node --mcp=rust --suite=mcp --mcp-args="stdio"
run node-rust-http --hub=node --mcp=rust --suite=mcp --mcp-args="stdio --via=http"
run node-rust-acp  --hub=node --mcp=rust --suite=mcp --mcp-args="stdio --via=acp"
