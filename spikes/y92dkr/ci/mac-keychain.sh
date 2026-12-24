#!/usr/bin/env bash
# Import the Developer ID certificate into a throwaway keychain on the runner.
# Reads MAC_CERT_P12_BASE64 and MAC_CERT_PASSWORD; prints nothing secret.
# Writes MAC_SIGN_IDENTITY to $GITHUB_ENV. Does nothing when the secrets are absent.
# NOT exercised by the spike (the owner's certificate was never used); see RAPOR.md §6.
set -euo pipefail
if [ -z "${MAC_CERT_P12_BASE64:-}" ]; then echo "no MAC_CERT_P12_BASE64: ad hoc signing"; exit 0; fi
kc="$RUNNER_TEMP/s8-signing.keychain-db"; pw=$(uuidgen)
p12="$RUNNER_TEMP/cert.p12"; (umask 077; printf '%s' "$MAC_CERT_P12_BASE64" | base64 --decode >"$p12")
security create-keychain -p "$pw" "$kc"
security set-keychain-settings -lut 21600 "$kc"
security unlock-keychain -p "$pw" "$kc"
security import "$p12" -k "$kc" -P "$MAC_CERT_PASSWORD" -T /usr/bin/codesign >/dev/null
rm -f "$p12"
security set-key-partition-list -S apple-tool:,apple: -s -k "$pw" "$kc" >/dev/null
security list-keychains -d user -s "$kc" $(security list-keychains -d user | tr -d '"')
identity=$(security find-identity -v -p codesigning "$kc" | awk -F'"' '/Developer ID Application/ {print $2; exit}')
[ -n "$identity" ] || { echo "the p12 holds no Developer ID Application identity" >&2; exit 1; }
echo "MAC_SIGN_IDENTITY=$identity" >>"$GITHUB_ENV"
echo "imported a Developer ID Application identity"
