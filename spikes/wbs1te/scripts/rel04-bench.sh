#!/usr/bin/env bash
# REL-0.4 bench: the resumable updater against GitHub's real asset host.
# Usage: rel04-bench.sh <dir with wbs-upd and wbs-netem> <out dir> <scenario>
# Scenarios: badsig | throttle | cut | kill | stall
#
# The bad link is made by wbs-netem (a local CONNECT proxy), not by tc/pfctl: those need root and
# would throttle the whole machine. Only this client goes through the proxy.
set -euo pipefail
BIN=$1; OUT=$2; SCEN=$3
URL=https://github.com/zed-industries/zed/releases/download/v1.29.3/zed-remote-server-linux-x86_64.gz
SIZE=39358506
SHA=18b68ed5396fb05eb0b8df15c9bda465d54c43e8cb7e40e4b3f29b16fa3a44a1
HALF=$((SIZE / 2))
D=$OUT/$SCEN; rm -rf "$D"; mkdir -p "$D"

"$BIN/wbs-upd" keygen "$D/keys"
"$BIN/wbs-upd" mkfeed 3.0.1 "$URL" "$SIZE" "$SHA" "$D/feed.json"
"$BIN/wbs-upd" sign "$D/feed.json" "$D/keys/root.key"

NETEM_PID=
netem() { # proxy flags…
  "$BIN/wbs-netem" --port-file "$D/port" --stats "$D/netem-stats.json" "$@" > "$D/netem.jsonl" &
  NETEM_PID=$!
  for _ in $(seq 50); do [ -s "$D/port" ] && break; sleep 0.1; done
  PROXY=http://127.0.0.1:$(cat "$D/port")
}
stop_netem() { sleep 0.5; cp "$D/netem-stats.json" "$D/netem-final.json"; kill "$NETEM_PID" 2>/dev/null || true; wait "$NETEM_PID" 2>/dev/null || true; }
UPD_PID=
fetch_bg() { # log name, extra flags… → UPD_PID
  local log=$1; shift
  "$BIN/wbs-upd" fetch --feed "$D/feed.json" --pubkey "$D/keys/root.pub" --out "$D/dl" --proxy "$PROXY" "$@" > "$D/$log" &
  UPD_PID=$!
}
fetch() { # log name, extra flags…
  fetch_bg "$@"
  wait "$UPD_PID" || echo "exit=$?" >> "$D/$1.exit"
}
kill_upd() { kill -9 "$UPD_PID" 2>/dev/null || true; wait "$UPD_PID" 2>/dev/null || true; }

case $SCEN in
  badsig)
    # One byte of the signed feed changes after signing. Expect exit 3 and zero bytes via the proxy.
    netem
    sed -i.bak 's/3\.0\.1/3.0.2/' "$D/feed.json"
    fetch run1.jsonl
    stop_netem ;;
  throttle)
    # 1 Mbit/s = 125000 bytes/s. 40 s is enough to see the first second and the tick spacing.
    netem --rate-bps 125000
    fetch_bg run1.jsonl; sleep 40; kill_upd
    stop_netem ;;
  cut)
    # The link dies at 50% for 20 s: every connection closes and new ones are refused.
    netem --cut-at "$HALF" --cut-secs 20
    fetch run1.jsonl
    stop_netem ;;
  kill)
    # The process is killed (-9) at 50%, then started again.
    netem
    fetch_bg run1.jsonl
    while :; do
      done_now=$(grep -o '"done":[0-9]*' "$D/run1.jsonl" 2>/dev/null | tail -1 | cut -d: -f2 || true)
      [ "${done_now:-0}" -ge "$HALF" ] && break
      sleep 0.2
    done
    kill_upd
    ls -la "$D/dl" > "$D/after-kill.txt"
    fetch run2.jsonl
    stop_netem ;;
  stall)
    # At 8 MB the proxy keeps every socket open and passes nothing for 45 s. The 30 s timer must fire.
    netem --stall-at 8000000 --stall-secs 45
    fetch run1.jsonl
    stop_netem ;;
  *) echo "scenario: badsig | throttle | cut | kill | stall"; exit 2 ;;
esac
if [ -f "$D/dl/zed-remote-server-linux-x86_64.gz" ]; then
  shasum -a 256 "$D/dl/zed-remote-server-linux-x86_64.gz" | cut -d' ' -f1 > "$D/final.sha256"
  rm -f "$D/dl/zed-remote-server-linux-x86_64.gz"
fi
python3 "$(dirname "$0")/rel04-analyze.py" "$D" "$SIZE" "$SHA" | tee "$D/summary.json"
