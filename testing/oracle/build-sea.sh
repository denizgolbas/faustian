#!/bin/bash
# Builds the Node SEA hub (faustiand) the oracle runs `--hub=node` against, from a v2 checkout.
#   testing/oracle/build-sea.sh <v2 repo> [out dir]      → prints the faustiand path
#
# Uses the S5 build (spikes/nbhdjh/sea: esbuild bundle of v2's hub + Link + jobs, SEA blob,
# postject), so the oracle measures the same SEA nbhdjh shipped. Two oracle-side steps:
#  - v2's package.json is copied next to the binary: appversion.js reads it from __dirname, which
#    in a SEA is the binary's folder. Without it the hub reports version "" / "0.0.0" to other
#    computers (machines-ui.test.js caught this; the nbhdjh build lacked it).
#  - Windows: the binary is named faustiand.exe (CreateProcess needs the extension).
#  - The binary's mtime is set to v2's remote/hub.js mtime. A hub reports `welcome.built` as the
#    mtime of its own code (v2: hub.js; a SEA: the binary), and "a newer build replaces an older
#    hub" compares those. Stamping the SEA with the mtime of the source it was built from keeps
#    that meaning, and is what devices-hub.test.js checks (nbhdjh RAPOR §5 item 2). The test is
#    not changed.
set -euo pipefail
[ -n "${ORACLE_TRACE:-}" ] && set -x
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
V2="$(cd "${1:?usage: build-sea.sh <v2 repo> [out]}" && pwd)/extension"
OUT="${2:-$REPO/target/oracle-sea}"
mkdir -p "$OUT"
case "$(uname -s)" in
  # Native tools (node, esbuild) and the JSON sea-config need C:/… paths, not /c/… or C:\…
  # NODE_BIN with its .exe: from `command -v node` (no .exe) MSYS cp would quietly name the copy
  # faustiand.exe and postject would not find faustiand.
  MINGW*|MSYS*|CYGWIN*) OUT="$(cygpath -m "$OUT")"; V2="$(cygpath -m "$V2")"
    NODE_BIN="${NODE_BIN:-$(cygpath -m "$(command -v node)")}"; case "$NODE_BIN" in *.exe) ;; *) NODE_BIN="$NODE_BIN.exe" ;; esac
    export NODE_BIN ;;
esac
BIN="$(V2="$V2" bash "$REPO/spikes/nbhdjh/sea/build.sh" "$OUT" | tail -1)"
cp "$V2/package.json" "$(dirname "$BIN")/"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) if [ -f "$BIN" ]; then mv -f "$BIN" "$BIN.exe"; fi; BIN="$BIN.exe" ;;
esac
touch -r "$V2/remote/hub.js" "$BIN"
[ -s "$BIN" ] || { echo "build-sea: no binary at $BIN" >&2; exit 1; }
echo "$BIN"
