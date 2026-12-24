#!/bin/bash
# CLI-0.1 / 0.3 / 0.5 on macOS and Linux: the Rust client against the v2 Node hub and the Node SEA hub,
# the corpus replay (v2 itself, then the Rust subset) and the cookie challenge.
#   unix-checks.sh <faustian binary> <v2 extension dir> <SEA dir (build.sh output)> <out dir>
set -uo pipefail
EXE="$1"; V2="$2"; SEA="$3"; OUT="$4"; HOOKS="${5:-$1}"   # HOOKS: a build with --features test-hooks (the cookie test needs it)
HERE="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$OUT"; OUT="$(cd "$OUT" && pwd)"
FAIL=0
step() { echo; echo "=== $*"; }
note() { echo "RESULT $1: $2" | tee -a "$OUT/results.txt"; [ "$2" = ok ] || FAIL=1; }

for kind in node sea; do
  H="/tmp/nf7h-$kind"; rm -rf "$H" "$H-down"; mkdir -p "$H" "$H-down/.faustian/remote"
  step "hub: $kind"
  SEA_DIR="$SEA" node "$HERE/harness/serve.js" --home "$H" --hub "$kind" --v2 "$V2" > "$OUT/hub-$kind.log" 2>&1 &
  HUB=$!
  for i in $(seq 1 200); do grep -q READY "$OUT/hub-$kind.log" 2>/dev/null && break; sleep 0.1; done
  grep -q READY "$OUT/hub-$kind.log" || { cat "$OUT/hub-$kind.log"; note "hub-$kind-up" FAIL; kill $HUB 2>/dev/null; continue; }
  node "$HERE/harness/parity.js" --rust "$EXE" --v2 "$V2" --home "$H" --down-home "$H-down" | tee "$OUT/parity-$kind.txt" | tail -4
  [ "${PIPESTATUS[0]}" = 0 ] && note "parity-$kind" ok || note "parity-$kind" FAIL
  node "$HERE/harness/bench.js" --rust "$EXE" --home "$H" --v2 "$V2" --runs 100 --out "$OUT/bench-$kind.json" | tee "$OUT/bench-$kind.txt"
  kill $HUB 2>/dev/null; wait $HUB 2>/dev/null
done

step "corpus: v2 replays its own recording"
(cd "$HERE/corpus" && npm ci --silent && node verify.js --v2 "$V2" --schema-only | tee "$OUT/corpus-schema.txt" | tail -2)
[ "${PIPESTATUS[0]}" = 0 ] && note corpus-schema ok || note corpus-schema FAIL
(cd "$HERE/corpus" && node verify.js --v2 "$V2" --cli "$(command -v node) $V2/cli/faustian.js" --jobs 3 | tee "$OUT/corpus-v2-replay.txt" | tail -5)
[ "${PIPESTATUS[0]}" = 0 ] && note corpus-v2-replay ok || note corpus-v2-replay FAIL
step "corpus: the Rust subset"
(cd "$HERE/corpus" && node verify.js --v2 "$V2" --cli "$EXE" --groups status,chats,chats-empty,version | tee "$OUT/corpus-rust.txt" | tail -3)
[ "${PIPESTATUS[0]}" = 0 ] && note corpus-rust ok || note corpus-rust FAIL

step "cookie challenge"
H="/tmp/nf7h-auth"; rm -rf "$H"; mkdir -p "$H"
node "$HERE/auth/test.js" --rust "$HOOKS" --release-exe "$EXE" --v2 "$V2" --home "$H" | tee "$OUT/auth.txt" | tail -4
[ "${PIPESTATUS[0]}" = 0 ] && note auth ok || note auth FAIL
step "scratch-HOME guard"
node "$HERE/auth/scratch-home.test.js" | tee "$OUT/scratch-home.txt" | tail -2
[ "${PIPESTATUS[0]}" = 0 ] && note scratch-home ok || note scratch-home FAIL
exit $FAIL
