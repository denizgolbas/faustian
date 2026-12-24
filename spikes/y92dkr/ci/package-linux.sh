#!/usr/bin/env bash
# Linux packages of the hello-world: tar.gz and deb.
#   package-linux.sh <x64|arm64> <version> <dir with the release binaries> <out dir>
set -euo pipefail
arch="$1"; version="$2"; bins="$3"; out="$4"
case "$arch" in x64) debarch=amd64 ;; arm64) debarch=arm64 ;; *) echo "bad arch $arch" >&2; exit 2 ;; esac
# Names never end the way v2's assets do (…-linux-x64.tar.gz): the version comes last.
name="s8test-linux-$arch-$version"
rm -rf "$out/stage"; mkdir -p "$out/stage/$name/bin" "$out/stage/$name/share/applications"
install -m 755 "$bins/s8-hello" "$bins/s8-rel" "$out/stage/$name/bin/"
cat >"$out/stage/$name/share/applications/s8-hello.desktop" <<D
[Desktop Entry]
Type=Application
Name=S8 Hello
Exec=s8-hello
Terminal=false
Categories=Development;
D
tar -C "$out/stage" -czf "$out/$name.tar.gz" "$name"

deb="$out/stage/deb"
mkdir -p "$deb/DEBIAN" "$deb/opt/s8-hello" "$deb/usr/bin" "$deb/usr/share/applications"
cp -R "$out/stage/$name/bin" "$deb/opt/s8-hello/"
cp "$out/stage/$name/share/applications/s8-hello.desktop" "$deb/usr/share/applications/"
ln -s /opt/s8-hello/bin/s8-hello "$deb/usr/bin/s8-hello"
ln -s /opt/s8-hello/bin/s8-rel "$deb/usr/bin/s8-rel"
# The runtime libraries GPUI 0.3.0 loads (fontconfig/freetype for text, xcb/xkbcommon/wayland
# for the window, Vulkan for wgpu). The clean-container smoke test proves the list is complete.
cat >"$deb/DEBIAN/control" <<D
Package: s8-hello
Version: $version
Architecture: $debarch
Maintainer: Faustian S8 spike <noreply@example.invalid>
Section: devel
Priority: optional
Depends: libc6 (>= 2.35), libfontconfig1, libfreetype6, libxkbcommon0, libxkbcommon-x11-0, libxcb1, libx11-xcb1, libwayland-client0, libvulkan1, fonts-dejavu-core
Description: S8 spike hello-world (throwaway test package)
 Built by the release-pipeline spike. Not a product.
D
dpkg-deb --root-owner-group --build "$deb" "$out/$name.deb" >/dev/null
rm -rf "$out/stage"
ls -l "$out"
