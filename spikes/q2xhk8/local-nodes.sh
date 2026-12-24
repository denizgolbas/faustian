#!/usr/bin/env bash
# S17: the two local probe nodes. Start them BEFORE the CI probe jobs dial
# (the jobs wait START_DELAY s); local dials retry until runners are up.
#   mac  = this Mac on its own network (home/office NAT)
#   dock = a Docker Desktop container (extra userspace NAT on the same Mac)
# After the mesh, `dock` runs handover dials while its Docker network is
# swapped mid-stream (new interface and address).
#
#   local-nodes.sh <prefix> <mac-bin> <linux-arm64-bin> <outdir>
# Env: NODES (same as CI), TUNE (same as CI), IMAGE (default ubuntu:24.04), HO_TARGETS
set -u
PFX=$1 MACBIN=$2 LINBIN=$3 OUT=$4
HERE=$(cd "$(dirname "$0")" && pwd)
NODES=${NODES:-"u1 u2 u3 arm w1 w2 mac dock"}
NPEERS=$(($(echo $NODES | wc -w) - 1))
TUNE=${TUNE:-}
mkdir -p "$OUT/mac" "$OUT/dock"

docker rm -f s17-dock >/dev/null 2>&1
docker network rm s17a s17b >/dev/null 2>&1
docker network create s17a >/dev/null && docker network create s17b >/dev/null
docker run -d --name s17-dock --network s17a \
  -v "$LINBIN":/fn:ro -v "$HERE":/spike:ro -v "$OUT/dock":/out -w /out \
  -v /etc/ssl/cert.pem:/etc/ssl/certs/ca-certificates.crt:ro \
  -e LISTEN_SECS=1500 -e RETRY_SECS=600 -e TUNE="$TUNE" "${IMAGE:-ubuntu:24.04}" \
  bash /spike/probe-node.sh /fn "$PFX" dock $NODES >/dev/null

(cd "$OUT/mac" && LISTEN_SECS=1500 RETRY_SECS=600 TUNE="$TUNE" \
  "$HERE/probe-node.sh" "$MACBIN" "$PFX" mac $NODES >/dev/null 2>mac.err) &
MACPID=$!

# wait for the container's mesh phase to finish (one line per peer)
for _ in $(seq 1 240); do
  n=$(wc -l <"$OUT/dock/results.jsonl" 2>/dev/null || echo 0)
  [ "$n" -ge "$NPEERS" ] && break
  sleep 5
done

now() { python3 -c 'import time;print(time.time())'; }
ho() { # ho <to>
  local to=$1 at sw done_t cur new
  rm -f "$OUT/dock/switch"
  at=$(date +%s)
  # shellcheck disable=SC2086
  docker exec s17-dock /fn dial "seed:$PFX-$to" --label "dock->$to" --secs 40 \
    --retry-secs 30 $TUNE --at "10=touch /out/switch" >"$OUT/dock/ho-$to.json" &
  local dpid=$!
  for _ in $(seq 1 1600); do [ -f "$OUT/dock/switch" ] && break; sleep 0.05; done
  sw=$(now)
  if docker inspect -f '{{json .NetworkSettings.Networks}}' s17-dock | grep -q '"s17a"'; then
    cur=s17a new=s17b
  else
    cur=s17b new=s17a
  fi
  docker network connect "$new" s17-dock && docker network disconnect "$cur" s17-dock
  done_t=$(now)
  wait "$dpid"
  printf '{"from":"dock","to":"%s","kind":"handover-net-swap","wall":%s,"swap_wall":[%s,%s],"report":%s}\n' \
    "$to" "$at" "$sw" "$done_t" "$(cat "$OUT/dock/ho-$to.json")" >>"$OUT/dock/results.jsonl"
}
for t in ${HO_TARGETS:-u1 mac}; do ho "$t"; done

wait "$MACPID"
docker logs s17-dock >"$OUT/dock/container.log" 2>&1
docker rm -f s17-dock >/dev/null
docker network rm s17a s17b >/dev/null
echo done
