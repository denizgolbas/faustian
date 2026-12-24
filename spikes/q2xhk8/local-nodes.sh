#!/usr/bin/env bash
# S17: the two local probe nodes, started when the CI probe jobs start.
#   mac  = this Mac on its own network (home/office NAT)
#   dock = a Docker Desktop container (extra userspace NAT on the same Mac)
# After the mesh, `dock` runs a handover dial while its Docker network is
# swapped mid-stream (new interface and address, like a Wi-Fi change).
#
#   local-nodes.sh <prefix> <mac-bin> <linux-bin> <outdir>
set -u
PFX=$1 MACBIN=$2 LINBIN=$3 OUT=$4
HERE=$(cd "$(dirname "$0")" && pwd)
NODES="u1 u2 u3 arm w1 w2 mac dock"
mkdir -p "$OUT/mac" "$OUT/dock"

docker rm -f s17-dock >/dev/null 2>&1
docker network rm s17a s17b >/dev/null 2>&1
docker network create s17a >/dev/null && docker network create s17b >/dev/null
docker run -d --name s17-dock --network s17a \
  -v "$LINBIN":/fn:ro -v "$HERE":/spike:ro -v "$OUT/dock":/out -w /out \
  -e LISTEN_SECS=840 debian:bookworm-slim \
  bash /spike/probe-node.sh /fn "$PFX" dock $NODES >/dev/null

(cd "$OUT/mac" && LISTEN_SECS=840 "$HERE/probe-node.sh" "$MACBIN" "$PFX" mac $NODES >/dev/null 2>mac.err) &
MACPID=$!

# wait for the container's mesh phase to finish (results has 7 lines)
for _ in $(seq 1 120); do
  n=$(wc -l <"$OUT/dock/results.jsonl" 2>/dev/null || echo 0)
  [ "$n" -ge 7 ] && break
  sleep 5
done

ho() { # ho <to>
  local to=$1 at
  rm -f "$OUT/dock/switch"
  at=$(date +%s)
  docker exec s17-dock /fn dial "seed:$PFX-$to" --label "dock->$to" --secs 40 \
    --at "10=touch /out/switch" >"$OUT/dock/ho-$to.json" &
  local dpid=$!
  for _ in $(seq 1 1200); do [ -f "$OUT/dock/switch" ] && break; sleep 0.05; done
  local sw
  sw=$(python3 -c 'import time;print(time.time())')
  local cur new
  if docker inspect -f '{{json .NetworkSettings.Networks}}' s17-dock | grep -q '"s17a"'; then
    cur=s17a new=s17b
  else
    cur=s17b new=s17a
  fi
  docker network connect "$new" s17-dock && docker network disconnect "$cur" s17-dock
  local done_t
  done_t=$(python3 -c 'import time;print(time.time())')
  wait "$dpid"
  printf '{"from":"dock","to":"%s","kind":"handover-net-swap","wall":%s,"swap_wall":[%s,%s],"report":%s}\n' \
    "$to" "$at" "$sw" "$done_t" "$(cat "$OUT/dock/ho-$to.json")" >>"$OUT/dock/results.jsonl"
}
ho u1
ho mac
ho u2

wait "$MACPID"
docker logs s17-dock >"$OUT/dock/container.log" 2>&1
docker rm -f s17-dock >/dev/null
docker network rm s17a s17b >/dev/null
echo done
