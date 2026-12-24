#!/bin/bash
# Builds faustiand (Node SEA) and a minimal app bundle around it.
#   V2=<v2 extension dir> NODE_BIN=<node> ARCH=arm64|x86_64 ./build.sh [out]
set -euo pipefail
[ -n "${ORACLE_TRACE:-}" ] && set -x
HERE="$(cd "$(dirname "$0")" && pwd)"
V2="${V2:-$HOME/Projects/faustian/extension}"
NODE_BIN="${NODE_BIN:-$(command -v node)}"
OUT="${1:-$HERE/out}"
OS="$(uname -s)"
ARCH="${ARCH:-$(uname -m)}"
mkdir -p "$OUT"
cd "$HERE"
[ -d node_modules/esbuild ] || npm i --silent
# 1. one CommonJS file: entry + lock + the v2 hub, Link, jobs runner and tick
node_modules/.bin/esbuild entry.js --bundle --platform=node --format=cjs --target=node22 \
  --alias:@v2="$V2" --outfile="$OUT/faustiand.js" --log-level=warning
# 2. the SEA blob (code cache: faster start, bigger blob)
cat > "$OUT/sea-config.json" <<J
{ "main": "$OUT/faustiand.js", "output": "$OUT/faustiand.blob", "disableExperimentalSEAWarning": true, "useCodeCache": ${CODE_CACHE:-true}, "useSnapshot": false }
J
"$NODE_BIN" --experimental-sea-config "$OUT/sea-config.json" >/dev/null
# 3. a copy of node with the blob injected
if [ "$OS" = Darwin ]; then
  APP="$OUT/Faustian.app"; BIN="$APP/Contents/Resources/bin"; RES="$APP/Contents/Resources"
  rm -rf "$APP"; mkdir -p "$BIN" "$APP/Contents/MacOS"
  lipo -thin "$ARCH" "$NODE_BIN" -output "$BIN/faustiand" 2>/dev/null || cp "$NODE_BIN" "$BIN/faustiand"
  codesign --remove-signature "$BIN/faustiand"
  node_modules/.bin/postject "$BIN/faustiand" NODE_SEA_BLOB "$OUT/faustiand.blob" \
    --sentinel-fuse NODE_SEA_FUSE_fce680ab2cc467b6e072b8b5df1996b2 --macho-segment-name NODE_SEA >&2
  codesign -s - "$BIN/faustiand"
  cat > "$APP/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>dev.faustian.spike-nbhdjh</string>
<key>CFBundleName</key><string>FaustianSpike</string>
<key>CFBundleExecutable</key><string>faustian</string>
<key>LSUIElement</key><true/>
</dict></plist>
P
else
  RES="$OUT/faustian"; BIN="$RES/bin"; rm -rf "$RES"; mkdir -p "$BIN"
  cp "$NODE_BIN" "$BIN/faustiand"
  node_modules/.bin/postject "$BIN/faustiand" NODE_SEA_BLOB "$OUT/faustiand.blob" \
    --sentinel-fuse NODE_SEA_FUSE_fce680ab2cc467b6e072b8b5df1996b2 >&2
fi
# files the bundled v2 code reads next to itself (__dirname is the binary's folder in a SEA)
cp "$V2/jobs/schema.json" "$BIN/"
# the hub's phone pages (MEDIA = <bin>/../media)
mkdir -p "$RES/media"; cp -R "$V2/media/remote" "$RES/media/"; for f in "$V2"/media/chat*.{js,css} ; do [ -f "$f" ] && cp "$f" "$RES/media/"; done
echo "$BIN/faustiand"
