#!/usr/bin/env bash
# Sign an .app inside-out (08-deep §3.5): loose Mach-O first, then the main executable with its
# entitlements, then the bundle. Every signature has the hardened runtime.
#   sign-mac.sh <S8Hello.app>
# MAC_SIGN_IDENTITY: a "Developer ID Application: …" identity in the keychain. Unset: ad hoc
# ("-"), which Gatekeeper refuses for a downloaded app but which proves the order and the flags.
set -euo pipefail
app="$1"
here=$(cd "$(dirname "$0")" && pwd)
id="${MAC_SIGN_IDENTITY:--}"
# A secure timestamp needs a real certificate; ad hoc signatures cannot carry one.
if [ "$id" = "-" ]; then ts="--timestamp=none"; else ts="--timestamp"; fi
codesign --force --options runtime $ts -s "$id" "$app/Contents/MacOS/s8-rel"
codesign --force --options runtime $ts -s "$id" --entitlements "$here/mac/entitlements.plist" "$app/Contents/MacOS/s8-hello"
codesign --force --options runtime $ts -s "$id" --entitlements "$here/mac/entitlements.plist" "$app"
codesign --verify --deep --strict "$app"
echo "signed $app with ${id/#-/ad hoc}"
