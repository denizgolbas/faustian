#!/usr/bin/env bash
# Install smoke test for a macOS artifact: unpack as a user would, check the signature, ask
# Gatekeeper, run it.
#   mac.sh <file.zip | file.dmg> <version>
# S8_EXPECT_GATEKEEPER=1 makes a Gatekeeper refusal fail the test (set when the run has a real
# Developer ID certificate and notarization). Without it the verdict is only recorded.
set -euo pipefail
file="$1"; version="$2"
w=$(mktemp -d); trap 'hdiutil detach "$w/mnt" -quiet 2>/dev/null || true; rm -rf "$w"' EXIT
case "$file" in
  *.zip) ditto -x -k "$file" "$w/app" ;;
  *.dmg)
    mkdir "$w/mnt" "$w/app"
    hdiutil attach "$file" -nobrowse -readonly -noautoopen -mountpoint "$w/mnt" -quiet
    cp -R "$w/mnt/S8Hello.app" "$w/app/"
    hdiutil detach "$w/mnt" -quiet ;;
  *) echo "unknown artifact $file" >&2; exit 2 ;;
esac
app="$w/app/S8Hello.app"; bin="$app/Contents/MacOS/s8-hello"
[ -x "$bin" ] || { echo "FAIL no executable in the bundle"; exit 1; }

codesign --verify --deep --strict "$app" || { echo "FAIL codesign --verify"; exit 1; }
codesign -dvv "$app" 2>&1 | grep -E "^(Identifier|Authority|TeamIdentifier|Signature|flags|CodeDirectory|Timestamp)" || true
gate=refused; spctl --assess --type execute -vv "$app" >"$w/spctl" 2>&1 && gate=accepted
staple=no; xcrun stapler validate "$app" >/dev/null 2>&1 && staple=yes
echo "gatekeeper: $gate ($(tr '\n' ' ' <"$w/spctl")), stapled ticket: $staple"
if [ "${S8_EXPECT_GATEKEEPER:-0}" = 1 ] && { [ "$gate" != accepted ] || [ "$staple" != yes ]; }; then
  echo "FAIL Gatekeeper must accept a notarized, stapled app"; exit 1
fi

archs=$(lipo -archs "$bin"); host=$(uname -m)
run=("$bin")
if [ "$archs" = x86_64 ] && [ "$host" = arm64 ]; then
  if arch -x86_64 /usr/bin/true 2>/dev/null; then run=(arch -x86_64 "$bin"); else echo "SKIP run: no Rosetta on this Mac"; run=(); fi
elif [ "$archs" = arm64 ] && [ "$host" = x86_64 ]; then
  echo "SKIP run: an Intel Mac cannot run arm64"; run=()
fi
if [ "${#run[@]}" -gt 0 ]; then
  got=$("${run[@]}" --version)
  [ "$got" = "s8-hello $version" ] || { echo "FAIL --version says '$got'"; exit 1; }
  # --hidden: no Dock icon, never shown or focused; the frame is still rendered.
  "${run[@]}" --smoke --hidden >"$w/log" 2>"$w/err" || true
  cat "$w/log"
  grep -q '"event":"first_frame"' "$w/log" || { echo "FAIL no first frame"; tail -20 "$w/err"; exit 1; }
fi
echo "PASS $(basename "$file") ($archs on $host, gatekeeper $gate)"
