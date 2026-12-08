#!/usr/bin/env sh
# Installs Faustian for the current user: files under ~/.local/share/faustian, a launcher in
# ~/.local/bin and a desktop entry. Run it from the extracted folder: ./install.sh
set -eu
SRC="$(cd "$(dirname "$0")" && pwd)"
DEST="$HOME/.local/share/faustian"
rm -rf "$DEST"
mkdir -p "$DEST" "$HOME/.local/bin" "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps"
cp -R "$SRC/." "$DEST/"
ln -sf "$DEST/faustian" "$HOME/.local/bin/faustian"
cp "$DEST/faustian.png" "$HOME/.local/share/icons/hicolor/512x512/apps/faustian.png"
cat > "$HOME/.local/share/applications/faustian.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Faustian
Comment=Agent code editor
Exec=$DEST/faustian %F
Icon=faustian
Categories=Development;IDE;
StartupWMClass=Faustian
DESKTOP
echo "Installed. Start it from the application menu or run: faustian"
