#!/usr/bin/env bash
# Install smoke test for a Linux package: install, --version, open the window, uninstall.
#   linux.sh <tar|deb|snap> <file> <version>
# Runs as root in a clean container (no sudo there) or as the runner's user (with sudo).
set -euo pipefail
kind="$1"; file="$2"; version="$3"
sudo=""; [ "$(id -u)" -ne 0 ] && sudo="sudo"
export DEBIAN_FRONTEND=noninteractive
log=$(mktemp)

# A display and a software Vulkan driver: test equipment, not part of the package.
$sudo apt-get update -qq >/dev/null
$sudo apt-get install -yqq --no-install-recommends xvfb xauth mesa-vulkan-drivers >/dev/null

window() {  # <command...>: the window must report its first frame
  xvfb-run -a -s "-screen 0 1280x800x24" timeout 90 "$@" --smoke >"$log" 2>"$log.err" || true
  cat "$log"
  grep -q '"event":"first_frame"' "$log" || { echo "FAIL no first frame"; tail -30 "$log.err"; exit 1; }
}
version_is() {  # <command>
  got=$("$1" --version)
  [ "$got" = "s8-hello $version" ] || { echo "FAIL --version says '$got', want 's8-hello $version'"; exit 1; }
}

case "$kind" in
  tar)
    # The tarball brings no dependencies: the same list as the deb's Depends.
    $sudo apt-get install -yqq --no-install-recommends libfontconfig1 libfreetype6 libxkbcommon0 libxkbcommon-x11-0 \
      libxcb1 libx11-xcb1 libwayland-client0 libvulkan1 fonts-dejavu-core >/dev/null
    dir=$(mktemp -d); tar -C "$dir" -xzf "$file"
    bin=$(echo "$dir"/*/bin/s8-hello)
    version_is "$bin"; window "$bin"
    rm -rf "$dir" ;;
  deb)
    $sudo apt-get install -yqq --no-install-recommends "$(realpath "$file")" >/dev/null
    command -v s8-hello >/dev/null || { echo "FAIL s8-hello is not on PATH"; exit 1; }
    version_is s8-hello; window s8-hello
    $sudo apt-get remove -yqq s8-hello >/dev/null
    if command -v s8-hello >/dev/null || [ -e /opt/s8-hello/bin/s8-hello ]; then echo "FAIL the package left files"; exit 1; fi ;;
  snap)
    $sudo snap install --dangerous --classic "$file"
    version_is /snap/bin/s8-hello; window /snap/bin/s8-hello
    $sudo snap remove s8-hello
    [ ! -e /snap/bin/s8-hello ] || { echo "FAIL the snap left its command"; exit 1; } ;;
  *) echo "unknown kind $kind" >&2; exit 2 ;;
esac
echo "PASS $kind $(basename "$file")"
