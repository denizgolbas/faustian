#!/usr/bin/env bash
# Proves what SES-06 / item 2f13h8 asks: faustian-listen builds for both Mac architectures, and its
# code signing identifier stays dev.faustian.listen when it is signed again the way a release does
# (hardened runtime, no -i), even under another file name. macOS keeps the microphone permission
# for the identifier (with the designated requirement), so a changed identifier would ask the owner
# again after every update. Runs locally and in CI (.github/workflows/faustian-listen.yml).
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
ok() { echo "ok: $*"; }
die() { echo "FAIL: $*" >&2; exit 1; }
ident() { codesign -dv "$1" 2>&1 | sed -n 's/^Identifier=//p'; }

"$HERE/build.sh" arm64 "$WORK/arm64/faustian-listen"
"$HERE/build.sh" x64 "$WORK/x64/faustian-listen"
"$HERE/build.sh" universal "$WORK/universal/faustian-listen"

file "$WORK/arm64/faustian-listen" | grep -q 'arm64' || die "arm64 build is not arm64"
file "$WORK/x64/faustian-listen" | grep -q 'x86_64' || die "x64 build is not x86_64"
lipo -archs "$WORK/universal/faustian-listen" | grep -q 'x86_64 arm64' || die "universal build lacks an arch"
ok "builds: arm64, x86_64, universal"

for a in arm64 x64 universal; do
  b="$WORK/$a/faustian-listen"
  [ "$(ident "$b")" = dev.faustian.listen ] || die "$a: identifier after build is $(ident "$b")"
  otool -s __TEXT __info_plist "$b" >/dev/null || die "$a: no embedded Info.plist"
  # Signed again like the release: hardened runtime, no -i, under another name.
  cp "$b" "$WORK/$a/renamed-helper"
  codesign --force --sign - --options runtime "$WORK/$a/renamed-helper"
  [ "$(ident "$WORK/$a/renamed-helper")" = dev.faustian.listen ] || die "$a: identifier after re-sign is $(ident "$WORK/$a/renamed-helper")"
  codesign --verify --strict "$WORK/$a/renamed-helper" || die "$a: signature does not verify"
done
ok "identifier dev.faustian.listen survives re-signing (hardened runtime, renamed)"

# Runs on this machine's architecture and reads its own identity from the embedded plist.
native="$WORK/universal/faustian-listen"
"$native" --version | grep -q '"id":"dev.faustian.listen"' || die "--version does not report the identifier"
"$native" --mic-status | grep -q '"t":"mic"' || die "--mic-status failed"
ok "runs: $("$native" --version) $("$native" --mic-status)"
