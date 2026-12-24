#!/usr/bin/env bash
# Build the unsigned S8Hello.app for one arch.
#   package-mac.sh <arm64|x64> <version> <dir with the release binaries> <out dir>
# Result: <out>/darwin-<arch>/S8Hello.app
set -euo pipefail
arch="$1"; version="$2"; bins="$3"; out="$4"
here=$(cd "$(dirname "$0")" && pwd)
app="$out/darwin-$arch/S8Hello.app"
rm -rf "$out/darwin-$arch"; mkdir -p "$app/Contents/MacOS"
install -m 755 "$bins/s8-hello" "$bins/s8-rel" "$app/Contents/MacOS/"
sed "s/@VERSION@/$version/g" "$here/mac/Info.plist" >"$app/Contents/Info.plist"
printf 'APPL????' >"$app/Contents/PkgInfo"
echo "$app"
