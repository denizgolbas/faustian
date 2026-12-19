#!/usr/bin/env bash
# Sends a signed Faustian.app to Apple's notary service, waits for the verdict, staples the ticket
# to the app and makes the release zip again, so the app opens on any Mac without a warning, even
# offline. Needs an App Store Connect API key (Team Key, "Developer" access or above):
#   FAUSTIAN_NOTARY_KEY       path to the AuthKey_XXXX.p8 file
#   FAUSTIAN_NOTARY_KEY_ID    its key id
#   FAUSTIAN_NOTARY_ISSUER    the issuer id shown above the keys list
# Without them it does nothing.
#
# Usage: build/macos/notarize.sh <path/to/Faustian.app> <path/to/release.zip>
set -euo pipefail

APP="${1:?app path required}"
OUT="${2:?zip path required}"

if [ -z "${FAUSTIAN_NOTARY_KEY:-}" ] || [ -z "${FAUSTIAN_NOTARY_KEY_ID:-}" ] || [ -z "${FAUSTIAN_NOTARY_ISSUER:-}" ]; then
  echo "Not notarizing (no App Store Connect API key given)"
  exit 0
fi

SUBMIT="$(mktemp -d)/Faustian-notarize.zip"
ditto -c -k --keepParent "$APP" "$SUBMIT"
echo "Submitting to Apple's notary service; this usually takes a few minutes"
RESULT="$(xcrun notarytool submit "$SUBMIT" --key "$FAUSTIAN_NOTARY_KEY" --key-id "$FAUSTIAN_NOTARY_KEY_ID" --issuer "$FAUSTIAN_NOTARY_ISSUER" --wait --timeout 60m --output-format json)"
echo "$RESULT"
STATUS="$(node -p "JSON.parse(process.argv[1]).status" "$RESULT")"
if [ "$STATUS" != "Accepted" ]; then
  ID="$(node -p "JSON.parse(process.argv[1]).id" "$RESULT")"
  # The log says which file was refused and why.
  xcrun notarytool log "$ID" --key "$FAUSTIAN_NOTARY_KEY" --key-id "$FAUSTIAN_NOTARY_KEY_ID" --issuer "$FAUSTIAN_NOTARY_ISSUER" || true
  echo "Notarization failed: $STATUS" >&2
  exit 1
fi
xcrun stapler staple "$APP"
xcrun stapler validate "$APP"
spctl --assess --type execute --verbose "$APP"
rm -f "$OUT"
ditto -c -k --keepParent "$APP" "$OUT"
echo "Notarized and stapled: $OUT"
