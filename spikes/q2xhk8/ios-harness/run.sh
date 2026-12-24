#!/usr/bin/env bash
# Build the Swift harness against the iOS-simulator static lib and run it in a
# throwaway, headless simulator (no Simulator.app window).
#   run.sh <ENDPOINT_ID> [secs] [relay]
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
CRATE=$(cd "$HERE/../../../crates/faustian-net" && pwd)
PROFILE=${PROFILE:-probe}
LIB="$CRATE/target/aarch64-apple-ios-sim/$PROFILE/libfaustian_net.a"
OUT=${OUT:-/tmp/s17-ios-harness}
mkdir -p "$OUT"
xcrun -sdk iphonesimulator swiftc -target arm64-apple-ios17.0-simulator -O \
  -I "$CRATE/include" \
  "$HERE/../expo-faustian-net/ios/FaustianNetCore.swift" "$HERE/main.swift" \
  "$LIB" -framework SystemConfiguration -framework Security -framework Network -framework CoreFoundation -lresolv \
  -o "$OUT/harness"
codesign -f -s - "$OUT/harness" 2>/dev/null
UDID=$(xcrun simctl create s17-net-harness com.apple.CoreSimulator.SimDeviceType.iPhone-17e)
trap 'xcrun simctl shutdown "$UDID" >/dev/null 2>&1; xcrun simctl delete "$UDID"' EXIT
xcrun simctl boot "$UDID"
xcrun simctl bootstatus "$UDID" -b >/dev/null
xcrun simctl spawn "$UDID" "$OUT/harness" "$@"
