#!/usr/bin/env bash
# S17: one probe node. Listens for the whole run, dials every other node once
# (mesh phase), then optionally runs one handover dial with UDP cut mid-stream.
#
#   probe-node.sh <bin> <prefix> <self> <peers...>
#
# Env: HANDOVER_TO=<node>  (Linux only; needs passwordless sudo for iptables)
#      NETNS_TO=<node>     (Linux only; dial from a netns whose uplink is
#                           swapped mid-stream, see netns.sh)
#      RELAY_TO=<node>     (one extra dial with --relay-only, as a baseline)
#      TUNE="--path-idle-ms 1500"  (extra flags for listen and every dial)
#      LISTEN_SECS, MESH_SECS, RETRY_SECS, HANDOVER_AFTER (s since start),
#      START_DELAY (s to wait before dialing, so local nodes can join)
# Output: results.jsonl (one dial report per line), listen.log
set -u
BIN=$1 PFX=$2 SELF=$3
shift 3
PEERS=("$@")
LISTEN_SECS=${LISTEN_SECS:-720}
MESH_SECS=${MESH_SECS:-12}
RETRY_SECS=${RETRY_SECS:-150}
HANDOVER_AFTER=${HANDOVER_AFTER:-330}
T0=$(date +%s)
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck disable=SC2206
TUNE_ARGS=(${TUNE:-})

"$BIN" listen --seed "$PFX-$SELF" --secs "$LISTEN_SECS" "${TUNE_ARGS[@]}" >listen.id 2>listen.log &
LPID=$!
sleep "${START_DELAY:-8}"

dial() { # dial <to> <kind> [extra args...]
  local to=$1 kind=$2
  shift 2
  local at
  at=$(date +%s)
  local out
  out=$(${PRE:-} "$BIN" dial "seed:$PFX-$to" --label "$SELF->$to" --secs "$MESH_SECS" \
    --retry-secs "$RETRY_SECS" "${TUNE_ARGS[@]}" "$@" || true)
  [ -z "$out" ] && out='{"error":"no output"}'
  printf '{"from":"%s","to":"%s","kind":"%s","wall":%s,"report":%s}\n' \
    "$SELF" "$to" "$kind" "$at" "$out" | tee -a results.jsonl
}

for p in "${PEERS[@]}"; do
  [ "$p" = "$SELF" ] && continue
  dial "$p" mesh
done

if [ -n "${RELAY_TO:-}" ]; then
  dial "$RELAY_TO" relay-only --relay-only
fi

if [ -n "${HANDOVER_TO:-}" ]; then
  wait_s=$((T0 + HANDOVER_AFTER - $(date +%s)))
  [ "$wait_s" -gt 0 ] && sleep "$wait_s"
  R="-p udp ! --dport 53 -j DROP"
  RI="-p udp ! --sport 53 -j DROP"
  CUT="sudo iptables -I OUTPUT $R && sudo iptables -I INPUT $RI && sudo ip6tables -I OUTPUT $R && sudo ip6tables -I INPUT $RI"
  RESTORE="sudo iptables -D OUTPUT $R; sudo iptables -D INPUT $RI; sudo ip6tables -D OUTPUT $R; sudo ip6tables -D INPUT $RI"
  MESH_SECS=40 dial "$HANDOVER_TO" handover-udp-cut --at "10=$CUT" --at "25=$RESTORE"
  eval "$RESTORE" 2>/dev/null || true
fi

if [ -n "${NETNS_TO:-}" ]; then
  if "$HERE/netns.sh" up; then
    PRE="sudo ip netns exec cli" MESH_SECS=40 dial "$NETNS_TO" handover-netns \
      --at "10=$HERE/netns.sh wifi-to-cell" --at "25=$HERE/netns.sh cell-to-wifi"
  else
    echo '{"from":"'"$SELF"'","to":"'"$NETNS_TO"'","kind":"handover-netns","report":{"error":"netns setup failed"}}' >>results.jsonl
  fi
  "$HERE/netns.sh" down
fi

# keep listening until the listener's own timer ends
wait "$LPID" 2>/dev/null || true
