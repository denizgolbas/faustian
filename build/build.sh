#!/usr/bin/env bash
# Builds Faustian for one target by rebranding a prebuilt VSCodium release and bundling the
# Faustian extension as a built-in extension.
#
# Usage: build/build.sh <darwin-arm64|darwin-x64|linux-x64|linux-arm64|win32-x64|win32-arm64> [version]
# Output: dist/Faustian-<version>-<target>.zip (macOS, Windows) or .tar.gz (Linux), and on Windows
# also dist/Faustian-<version>-<target>-setup.exe (see build/windows/).
set -euo pipefail

TARGET="${1:?target required: darwin-arm64, darwin-x64, linux-x64, linux-arm64, win32-x64 or win32-arm64}"
ROOT="$(cd "$(dirname "$0")/.." && (pwd -W 2>/dev/null || pwd))" # pwd -W: C:/… in Git Bash, which Node and PowerShell read
VSCODIUM="$(cat "$ROOT/build/VSCODIUM_VERSION")"
VERSION="${2:-$(node -p "require('$ROOT/extension/package.json').version")}"
VERSION="${VERSION#v}"
CACHE="${FAUSTIAN_CACHE:-$ROOT/.cache}"
WORK="$ROOT/.work/$TARGET"
DIST="$ROOT/dist"

case "$TARGET" in
  darwin-*) ASSET="VSCodium-$TARGET-$VSCODIUM.zip" ;;
  linux-*) ASSET="VSCodium-$TARGET-$VSCODIUM.tar.gz" ;;
  win32-*) ASSET="VSCodium-$TARGET-$VSCODIUM.zip" ;;
  *) echo "unknown target: $TARGET" >&2; exit 1 ;;
esac

mkdir -p "$CACHE" "$DIST"
rm -rf "$WORK"
mkdir -p "$WORK"

if [ ! -f "$CACHE/$ASSET" ]; then
  echo "Downloading $ASSET"
  curl -fL --retry 3 -o "$CACHE/$ASSET.part" "https://github.com/VSCodium/vscodium/releases/download/$VSCODIUM/$ASSET"
  mv "$CACHE/$ASSET.part" "$CACHE/$ASSET"
fi

# Copies the extension into the editor's built-in extensions directory.
bundle_extension() {
  local app="$1"
  rm -rf "$app/extensions/faustian"
  mkdir -p "$app/extensions/faustian"
  cp -R "$ROOT/extension/." "$app/extensions/faustian/"
  node "$ROOT/build/patch-product.js" "$app/product.json" "$VERSION"
  # Faustian's own stylesheet goes over the editor's; the editor's checksum of that file is updated with it.
  node "$ROOT/build/patch-workbench.js" "$app"
  # Faustian's top bar goes into the workbench page (docs/plans/redesign/shell-architecture.md).
  node "$ROOT/build/patch-frame.js" "$app"
  # The preview's browser cards: the editor's integrated browser, laid over the card (build/frame/faustian-browser.js).
  node "$ROOT/build/patch-browser.js" "$app"
  # The base editor's name in its interface strings becomes Faustian's.
  node "$ROOT/build/patch-strings.js" "$app"
  # The watermark of an empty editor is the base editor's logo: ours goes in its place, wherever it is kept.
  find "$app/out" -name 'letterpress-*.svg' | while read -r file; do
    if [ -f "$ROOT/assets/letterpress/$(basename "$file")" ]; then cp "$ROOT/assets/letterpress/$(basename "$file")" "$file"; fi
  done
  # The base editor's logo is also the welcome tab's icon, the title bar's and the update notice's.
  for name in code-icon.svg vscode-icon.svg; do
    if [ -f "$app/out/media/$name" ]; then cp "$ROOT/assets/icon.svg" "$app/out/media/$name"; fi
  done
}

case "$TARGET" in
  darwin-*)
    if command -v ditto >/dev/null; then ditto -x -k "$CACHE/$ASSET" "$WORK"; else unzip -q "$CACHE/$ASSET" -d "$WORK"; fi
    mv "$WORK/VSCodium.app" "$WORK/Faustian.app"
    APP="$WORK/Faustian.app"
    bundle_extension "$APP/Contents/Resources/app"
    # Voice mode's speech helper, built for this target's architecture (build/macos/voice-helper.sh).
    "$ROOT/build/macos/voice-helper.sh" "${TARGET#darwin-}" "$APP/Contents/Resources/app/extensions/faustian/voice/bin/faustian-listen"
    PLIST="$APP/Contents/Info.plist"
    ICON="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIconFile' "$PLIST")"
    cp "$ROOT/assets/icon.icns" "$APP/Contents/Resources/$ICON"
    # Electron looks for its helper apps by the application name, so they are renamed with it.
    for suffix in "" " (GPU)" " (Renderer)" " (Plugin)"; do
      HELPER="$APP/Contents/Frameworks/VSCodium Helper$suffix.app"
      [ -d "$HELPER" ] || continue
      mv "$HELPER/Contents/MacOS/VSCodium Helper$suffix" "$HELPER/Contents/MacOS/Faustian Helper$suffix"
      /usr/libexec/PlistBuddy -c "Set :CFBundleName Faustian Helper$suffix" "$HELPER/Contents/Info.plist"
      mv "$HELPER" "$APP/Contents/Frameworks/Faustian Helper$suffix.app"
    done
    mv "$APP/Contents/MacOS/VSCodium" "$APP/Contents/MacOS/Faustian"
    /usr/libexec/PlistBuddy -c 'Set :CFBundleExecutable Faustian' "$PLIST"
    # The command-line launcher points at the main executable by name.
    sed -i.bak 's#/MacOS/VSCodium#/MacOS/Faustian#g' "$APP/Contents/Resources/app/bin/codium" && rm -f "$APP/Contents/Resources/app/bin/codium.bak"
    # The `faustian` command: the CLI for its commands, the editor (through codium) for anything else.
    # VSCodium's "Install 'faustian' command in PATH" links bin/<applicationName>, so it finds this too.
    cp "$ROOT/extension/cli/faustian" "$APP/Contents/Resources/app/bin/faustian"
    chmod +x "$APP/Contents/Resources/app/bin/faustian"
    /usr/libexec/PlistBuddy -c 'Set :CFBundleName Faustian' "$PLIST"
    /usr/libexec/PlistBuddy -c 'Set :CFBundleDisplayName Faustian' "$PLIST"
    /usr/libexec/PlistBuddy -c 'Set :CFBundleIdentifier dev.faustian.editor' "$PLIST"
    /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $VERSION" "$PLIST"
    # An asset-catalog icon would win over the .icns file; drop it so our icon shows.
    /usr/libexec/PlistBuddy -c 'Delete :CFBundleIconName' "$PLIST" 2>/dev/null || true
    # The bundle changed, so the original signature is invalid. Signed with a Developer ID when one
    # is given (FAUSTIAN_SIGN_IDENTITY), ad hoc otherwise; then notarized when an App Store Connect
    # key is given (see build/macos/).
    "$ROOT/build/macos/sign.sh" "$APP"
    OUT="$DIST/Faustian-$VERSION-$TARGET.zip"
    rm -f "$OUT"
    ditto -c -k --keepParent "$APP" "$OUT"
    "$ROOT/build/macos/notarize.sh" "$APP" "$OUT"
    ;;
  linux-*)
    DIR="$WORK/Faustian-$TARGET"
    mkdir -p "$DIR"
    tar -xzf "$CACHE/$ASSET" -C "$DIR"
    bundle_extension "$DIR/resources/app"
    cp "$ROOT/assets/icon-512.png" "$DIR/resources/app/resources/linux/code.png"
    cp "$ROOT/assets/icon-512.png" "$DIR/faustian.png"
    # The launcher is the `faustian` command itself: the CLI for its commands, the editor otherwise.
    cp "$ROOT/extension/cli/faustian" "$ROOT/build/linux/install.sh" "$DIR/"
    chmod +x "$DIR/faustian" "$DIR/install.sh"
    OUT="$DIST/Faustian-$VERSION-$TARGET.tar.gz"
    rm -f "$OUT"
    tar -czf "$OUT" -C "$WORK" "Faustian-$TARGET"
    ;;
  win32-*)
    DIR="$WORK/Faustian-$TARGET"
    mkdir -p "$DIR"
    # Git Bash on Windows has unzip or 7-Zip; macOS and Linux have unzip.
    if command -v unzip >/dev/null; then unzip -q "$CACHE/$ASSET" -d "$DIR"; else 7z x -y -bd -o"$DIR" "$CACHE/$ASSET" >/dev/null; fi
    bundle_extension "$DIR/resources/app"
    node "$ROOT/build/windows/rebrand.js" "$DIR"
    # The icon and name inside the .exe, and signing, need Windows tools (rcedit, signtool).
    if command -v powershell.exe >/dev/null; then
      powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$ROOT/build/windows/brand-exe.ps1" "$DIR" "$VERSION" "$CACHE"
    else
      echo "warning: not on Windows: Faustian.exe keeps VSCodium's icon and is not signed" >&2
    fi
    OUT="$DIST/Faustian-$VERSION-$TARGET.zip"
    rm -f "$OUT"
    # One folder in the zip: unzip it anywhere and run Faustian.exe in it.
    if command -v 7z >/dev/null; then (cd "$WORK" && 7z a -tzip -mx=7 -bd "$OUT" "Faustian-$TARGET" >/dev/null); else (cd "$WORK" && zip -qry "$OUT" "Faustian-$TARGET"); fi
    if command -v powershell.exe >/dev/null; then
      powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$ROOT/build/windows/installer.ps1" "$DIR" "$VERSION" "${TARGET#win32-}" "$DIST" "Faustian-$VERSION-$TARGET-setup"
    fi
    ;;
esac

echo "Built $OUT"
