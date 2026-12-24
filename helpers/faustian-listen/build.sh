#!/usr/bin/env bash
# Builds faustian-listen (listen.swift), voice mode's on-device Turkish speech helper.
# Info.plist (identifier dev.faustian.listen and the microphone usage text) is embedded in the
# binary, and it is signed ad hoc with that identifier. The release signs it again (inside out,
# hardened runtime); check-identity.sh proves the identifier survives that.
#
# Usage: helpers/faustian-listen/build.sh <arm64|x64|universal> <output path>
# Needs swiftc with the macOS 26 SDK (Xcode 26 or its command line tools).
set -euo pipefail

ARCH="${1:?arch required: arm64, x64 or universal}"
OUT="${2:?output path required}"
HERE="$(cd "$(dirname "$0")" && pwd)"
MIN="${FAUSTIAN_LISTEN_MIN_MACOS:-11.0}"

one() {
  local triple="$1" out="$2"
  swiftc -O -target "$triple" -o "$out" "$HERE/listen.swift" \
    -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$HERE/Info.plist"
}

mkdir -p "$(dirname "$OUT")"
case "$ARCH" in
  arm64) one "arm64-apple-macos$MIN" "$OUT" ;;
  x64) one "x86_64-apple-macos$MIN" "$OUT" ;;
  universal)
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    one "arm64-apple-macos$MIN" "$tmp/arm64"
    one "x86_64-apple-macos$MIN" "$tmp/x64"
    lipo -create -output "$OUT" "$tmp/arm64" "$tmp/x64"
    ;;
  *) echo "unknown arch: $ARCH" >&2; exit 1 ;;
esac
codesign --force --sign - --identifier dev.faustian.listen "$OUT"
echo "Built $OUT ($ARCH)"
