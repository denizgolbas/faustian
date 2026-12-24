#!/bin/sh
# Makes the hidden v2 copy bench.mjs drives: a clone of an installed Faustian v2 with LSUIElement set
# (no Dock icon, never activated) and its own bundle id, signed ad hoc. The installed app is only read.
#   bench/v2/prepare.sh [/Applications/Faustian.app] [/tmp/s12/v2]
set -eu
SRC=${1:-/Applications/Faustian.app}
DIR=${2:-/tmp/s12/v2}
APP="$DIR/Faustian.app"
BUNDLE=dev.faustian.s12bench
case "$DIR" in /Applications*|/System/*|"$HOME"/Applications*) echo "prepare.sh: refused: $DIR is not a scratch folder" >&2; exit 2;; esac
# What an earlier copy left under the real ~/Library for its bundle id (macOS writes these by bundle
# id, whatever HOME the app was given). Only these exact names are removed.
for p in "Preferences/$BUNDLE.plist" "Saved Application State/$BUNDLE.savedState" "Caches/$BUNDLE" \
  "HTTPStorages/$BUNDLE" "HTTPStorages/$BUNDLE.binarycookies" "WebKit/$BUNDLE"; do
  rm -rf "$HOME/Library/$p"
done
mkdir -p "$DIR/run"
rm -rf "$APP"
cp -c -R "$SRC" "$APP" 2>/dev/null || cp -R "$SRC" "$APP"
/usr/libexec/PlistBuddy -c "Add :LSUIElement bool true" "$APP/Contents/Info.plist" 2>/dev/null ||
  /usr/libexec/PlistBuddy -c "Set :LSUIElement true" "$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $BUNDLE" "$APP/Contents/Info.plist"
codesign --force --deep -s - "$APP" >/dev/null 2>&1
mkdir -p "$DIR/run/ws"
printf 'let x = 1;\n' > "$DIR/run/ws/type.ts"
# The 100k-line, ~10 MB TypeScript file of plan/09 §2.1.
node -e '
const fs=require("fs");const out=[];
for(let i=0;i<25000;i++){out.push(`export function fn${i}(a: number, b: number): number {`,`  const v${i} = a * ${i} + b; // a comment that makes the line about as long as real code ${"x".repeat(i%40)}`,`  return v${i} + ${i%13};`,"}");}
fs.writeFileSync(process.argv[1], out.join("\n")+"\n");' "$DIR/run/big100k.ts"
echo "ready: $APP ($(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist"))"
