#!/usr/bin/env bash
# Builds faustian-listen, voice mode's speech helper (extension/voice/listen.swift): Turkish speech
# recognition on the Mac itself (SFSpeechRecognizer, on-device only). Its Info.plist, with the
# microphone and speech recognition usage texts macOS asks with, is embedded in the binary, and it
# is signed ad hoc with its own identifier; build/macos/sign.sh signs it again with the app.
#
# Usage: build/macos/voice-helper.sh <arm64|x64> <output path>
# Needs swiftc (Xcode or its command line tools); the macOS runners have it.
set -euo pipefail

ARCH="${1:?arch required: arm64 or x64}"
OUT="${2:?output path required}"
HERE="$(cd "$(dirname "$0")" && pwd)"
VOICE="$HERE/../../extension/voice"

case "$ARCH" in
  arm64) TRIPLE=arm64-apple-macos11 ;;
  x64) TRIPLE=x86_64-apple-macos11 ;;
  *) echo "unknown arch: $ARCH" >&2; exit 1 ;;
esac

mkdir -p "$(dirname "$OUT")"
swiftc -O -target "$TRIPLE" -o "$OUT" "$VOICE/listen.swift" \
  -Xlinker -sectcreate -Xlinker __TEXT -Xlinker __info_plist -Xlinker "$VOICE/listen-Info.plist"
codesign --force --sign - --identifier dev.faustian.listen "$OUT"
echo "Built $OUT ($ARCH)"
