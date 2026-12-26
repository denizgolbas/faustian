#!/usr/bin/env bash
# Builds "Faustian Preview.app", an unsigned app to try Faustian by double-clicking it
# (plan/13, "Yerel deneme paketi"). It is not a release: no signing, no notarization, no
# installing; it is written under target/ only.
#
#   ci/mac_preview_app.sh                    a release build, then <target>/preview/Faustian Preview.app
#   ci/mac_preview_app.sh --exe BIN --out DIR
#                                            the app around a binary already built, in DIR (tests)
#
# The app is one binary, named as the app ("Faustian Preview", so the window's and the hub's
# processes are that in Activity Monitor and `ps`, not `faustian-app`, nor the installed
# Faustian's "Faustian"): the hub runs from it with `--hubd`, and the pages are inside it. Its
# name and icon come from Info.plist (`src/mac/identity.rs` leaves a bundle's alone); its data
# root stays ~/.faustian-preview. node, Claude Code's adapter and `claude` are the user's.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
crate="$root/crates/faustian-app"
exe=""
out=""
while [ $# -gt 0 ]; do
    case "$1" in
        --exe) exe="$2"; shift 2 ;;
        --out) out="$2"; shift 2 ;;
        *) echo "usage: $0 [--exe BIN --out DIR]" >&2; exit 2 ;;
    esac
done

if [ -z "$exe" ]; then
    target="${CARGO_TARGET_DIR:-$root/target}"
    (cd "$root" && cargo build --release -p faustian-app)
    exe="$target/release/faustian-app"
    out="${out:-$target/preview}"
fi
[ -n "$out" ] || { echo "--exe needs --out" >&2; exit 2; }
[ -x "$exe" ] || { echo "no binary at $exe" >&2; exit 1; }

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$crate/Cargo.toml" | head -n 1)"
[ -n "$version" ] || { echo "no version in $crate/Cargo.toml" >&2; exit 1; }

name="Faustian Preview"
app="$out/$name.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# A hard link when it can be (the same volume), else a copy.
ln -f "$exe" "$app/Contents/MacOS/$name" 2>/dev/null \
    || cp "$exe" "$app/Contents/MacOS/$name"
cp "$crate/assets/v2/icon.icns" "$app/Contents/Resources/icon.icns"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>$name</string>
    <key>CFBundleDisplayName</key>
    <string>$name</string>
    <key>CFBundleIdentifier</key>
    <string>dev.faustian.preview</string>
    <key>CFBundleExecutable</key>
    <string>$name</string>
    <key>CFBundleIconFile</key>
    <string>icon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF
plutil -lint -s "$app/Contents/Info.plist"
echo "$app"
