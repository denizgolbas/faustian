#!/usr/bin/env bash
# REL-0.2: sign, notarize and staple S8Hello.app on Linux with rcodesign (apple-codesign).
#   rcodesign.sh <rcodesign binary> <dir holding darwin-*/S8Hello.app>
# With MAC_CERT_P12_BASE64 + MAC_CERT_PASSWORD it signs with the owner's Developer ID p12;
# without them it makes a self-signed throwaway certificate (Gatekeeper refuses that, by design).
# With APPLE_API_KEY_P8_BASE64 + APPLE_API_KEY_ID + APPLE_API_ISSUER it notarizes and staples.
set -euo pipefail
rc="$1"; root="$2"
here=$(cd "$(dirname "$0")" && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT

if [ -n "${MAC_CERT_P12_BASE64:-}" ]; then
  (umask 077; printf '%s' "$MAC_CERT_P12_BASE64" | base64 --decode >"$tmp/cert.p12"; printf '%s' "$MAC_CERT_PASSWORD" >"$tmp/pw")
  cert=(--p12-file "$tmp/cert.p12" --p12-password-file "$tmp/pw")
  echo "certificate: the owner's p12"
else
  "$rc" generate-self-signed-certificate --person-name "S8 Throwaway" --pem-filename "$tmp/throwaway" >/dev/null
  cert=(--pem-file "$tmp/throwaway.crt" --pem-file "$tmp/throwaway.key")
  echo "certificate: self-signed throwaway (made in this run, deleted with it)"
fi

for app in "$root"/darwin-*/S8Hello.app; do
  start=$(date +%s)
  # rcodesign walks the bundle itself (nested Mach-O first). Scoped settings give the main
  # executable its entitlements and every binary the hardened runtime.
  "$rc" sign "${cert[@]}" \
    --code-signature-flags runtime \
    --code-signature-flags Contents/MacOS/s8-rel:runtime \
    --entitlements-xml-file "$here/mac/entitlements.plist" \
    "$app"
  echo "rcodesign sign $(basename "$(dirname "$app")"): $(( $(date +%s) - start )) s"
  "$rc" verify "$app/Contents/MacOS/s8-hello" || true

  if [ -n "${APPLE_API_KEY_P8_BASE64:-}" ]; then
    (umask 077; printf '%s' "$APPLE_API_KEY_P8_BASE64" | base64 --decode >"$tmp/key.p8")
    "$rc" encode-app-store-connect-api-key -o "$tmp/key.json" "$APPLE_API_ISSUER" "$APPLE_API_KEY_ID" "$tmp/key.p8" >/dev/null
    start=$(date +%s)
    "$rc" notary-submit --api-key-file "$tmp/key.json" --staple "$app"
    echo "rcodesign notarize + staple: $(( $(date +%s) - start )) s"
  else
    echo "SKIP notarization: no App Store Connect API key in this run"
  fi
done
