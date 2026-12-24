#!/usr/bin/env bash
# Notarize and staple with Apple's notarytool (08-deep §3.5).
#   notarize-mac.sh <S8Hello.app | file.dmg>
# Needs APPLE_API_KEY_P8_BASE64, APPLE_API_KEY_ID and APPLE_API_ISSUER (an App Store Connect API
# key). Without them it prints SKIP and exits 0: the spike never had the owner's key.
# Notary outages: 3 tries, waiting 5, 15 and 30 minutes between them (S8_NOTARY_BACKOFF overrides).
set -euo pipefail
target="$1"
if [ -z "${APPLE_API_KEY_P8_BASE64:-}" ] || [ -z "${APPLE_API_KEY_ID:-}" ] || [ -z "${APPLE_API_ISSUER:-}" ]; then
  echo "SKIP notarization: no App Store Connect API key in this run"; exit 0
fi
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
(umask 077; printf '%s' "$APPLE_API_KEY_P8_BASE64" | base64 --decode >"$tmp/key.p8")
submit="$target"
if [ -d "$target" ]; then submit="$tmp/app.zip"; ditto -c -k --keepParent "$target" "$submit"; fi
read -r -a backoff <<<"${S8_NOTARY_BACKOFF:-300 900 1800}"
for try in 0 1 2 3; do
  start=$(date +%s)
  if xcrun notarytool submit "$submit" --key "$tmp/key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER" \
      --wait --timeout 60m --output-format json >"$tmp/result.json"; then
    status=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1])).get("status",""))' "$tmp/result.json")
    echo "notarytool: $status in $(( $(date +%s) - start )) s"
    if [ "$status" = "Accepted" ]; then
      xcrun stapler staple "$target"
      exit 0
    fi
    # Invalid is Apple's verdict on the upload, not an outage: do not retry.
    if [ "$status" = "Invalid" ]; then cat "$tmp/result.json"; exit 1; fi
  fi
  [ "$try" -lt 3 ] || break
  echo "notarization try $(( try + 1 )) failed; waiting ${backoff[$try]} s"
  sleep "${backoff[$try]}"
done
exit 1
