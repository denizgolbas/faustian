#!/bin/bash
# HUB-05 on Linux: builds the SEA inside a node:24 container from the same bundle (out/faustiand.js)
# and runs lock-test.js there. Needs Docker; nothing is installed on the host.
#   sea/linux-docker.sh   (after build.sh)
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
IMG="${IMG:-node:24-bookworm-slim}"
docker run --rm -v "$HERE":/sea:ro "$IMG" bash -c '
set -e
W=/tmp/w; mkdir -p $W/faustian/bin $W/faustian/media
cp /sea/out/faustiand.js /sea/lock.js $W/
cat > $W/sea.json <<J
{ "main": "/tmp/w/faustiand.js", "output": "/tmp/w/faustiand.blob", "disableExperimentalSEAWarning": true, "useCodeCache": true }
J
node --experimental-sea-config $W/sea.json >/dev/null
cp "$(command -v node)" $W/faustian/bin/faustiand
node /sea/node_modules/postject/dist/cli.js $W/faustian/bin/faustiand NODE_SEA_BLOB $W/faustiand.blob --sentinel-fuse NODE_SEA_FUSE_fce680ab2cc467b6e072b8b5df1996b2 >/dev/null
cp /sea/out/Faustian.app/Contents/Resources/bin/schema.json $W/faustian/bin/
cp -R /sea/out/Faustian.app/Contents/Resources/media/. $W/faustian/media/
echo "linux $(uname -m), node $(node -v), faustiand $(du -h $W/faustian/bin/faustiand | cut -f1)"
cp /sea/lock-test.js $W/
node $W/lock-test.js $W/faustian/bin/faustiand
'
