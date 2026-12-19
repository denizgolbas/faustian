#!/usr/bin/env bash
# Signs Faustian.app. With FAUSTIAN_SIGN_IDENTITY (a "Developer ID Application: …" identity in the
# keychain) it signs every binary inside out under the hardened runtime, with a secure timestamp,
# as notarization requires. Without it the app is signed ad hoc, as before: it runs, but macOS
# blocks the first launch of a downloaded copy.
#
# Usage: build/macos/sign.sh <path/to/Faustian.app>
# FAUSTIAN_SIGN_HARDENED_ADHOC=1 signs ad hoc but with the hardened runtime and entitlements, to
# check on a machine without a certificate that the app still runs under the hardened runtime.
set -euo pipefail

APP="${1:?app path required}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ENTITLEMENTS="$HERE/entitlements.plist"
IDENTITY="${FAUSTIAN_SIGN_IDENTITY:-}"

if [ -z "$IDENTITY" ] && [ -z "${FAUSTIAN_SIGN_HARDENED_ADHOC:-}" ]; then
  echo "Signing ad hoc (no FAUSTIAN_SIGN_IDENTITY)"
  codesign --force --deep --sign - "$APP"
  exit 0
fi

if [ -n "$IDENTITY" ]; then
  FLAGS=(--force --sign "$IDENTITY" --timestamp --options runtime)
  if [ -n "${FAUSTIAN_SIGN_KEYCHAIN:-}" ]; then FLAGS+=(--keychain "$FAUSTIAN_SIGN_KEYCHAIN"); fi
  echo "Signing with a Developer ID"
else
  FLAGS=(--force --sign - --options runtime)
  echo "Signing ad hoc under the hardened runtime (a check, not for release)"
fi

sign() { codesign "${FLAGS[@]}" "$@"; }

# Inside out: loose Mach-O files first (native modules, dylibs, executables in Resources such as
# ripgrep and node-pty's spawn-helper), then frameworks and helper apps, then the app itself.
# A bundle is sealed over its contents, so anything inside must be signed before it.
while IFS= read -r -d '' file; do
  if file -b "$file" | grep -q 'Mach-O'; then sign --entitlements "$ENTITLEMENTS" "$file"; fi
done < <(find "$APP/Contents/Resources" "$APP/Contents/Frameworks" -type f \( -perm -u+x -o -name '*.node' -o -name '*.dylib' -o -name '*.so' \) -not -path '*.framework/*' -not -path '*/Contents/Frameworks/*.app/*' -print0)

# Frameworks: their versioned binaries are sealed with the framework.
for fw in "$APP/Contents/Frameworks/"*.framework; do
  [ -d "$fw" ] || continue
  while IFS= read -r -d '' file; do
    if file -b "$file" | grep -q 'Mach-O'; then sign "$file"; fi
  done < <(find "$fw/Versions" -type f \( -perm -u+x -o -name '*.dylib' \) -not -path '*/Resources/*' -print0 2>/dev/null)
  for helper in "$fw"/Versions/*/Helpers/*.app; do [ -d "$helper" ] && sign --entitlements "$ENTITLEMENTS" "$helper"; done
  sign "$fw"
done

for helper in "$APP/Contents/Frameworks/"*.app; do
  [ -d "$helper" ] || continue
  sign --entitlements "$ENTITLEMENTS" "$helper"
done

sign --entitlements "$ENTITLEMENTS" "$APP"
codesign --verify --deep --strict --verbose=1 "$APP"
echo "Signed: $APP"
