#!/usr/bin/env bash
# S1.1 smoke: launch the built hello binary, take a screenshot of its window, quit.
# usage: smoke.sh <binary> <out-dir>
# First choice is GPUI's offscreen render_to_image (macOS Metal, Windows D3D11).
# Linux (wgpu) has no render_to_image in gpui 0.3.0, so there we grab the Xvfb window with xwd.
set -euo pipefail
bin="$1"; out="$2"
mkdir -p "$out"
shot="$out/screenshot.png"
log="$out/run.jsonl"
rm -f "$shot" "$log"

case "$(uname -s)" in
  Linux)
    "$bin" --screenshot "$shot" --exit-after-ms 15000 >"$log" 2>"$out/stderr.txt" &
    pid=$!
    for _ in $(seq 1 100); do
      grep -q '"event":"screenshot"' "$log" 2>/dev/null && break
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.1
    done
    if [ ! -s "$shot" ] && kill -0 "$pid" 2>/dev/null; then
      sleep 1  # let the window's first frame reach the X server
      xwd -root -silent | convert xwd:- "$shot"
      echo '{"event":"screenshot","ok":true,"method":"xwd_root"}' >>"$log"
      kill "$pid" 2>/dev/null || true
    fi
    wait "$pid" || true
    # An empty X root is one colour; the hello window has text and three swatches.
    colors=$(identify -format '%k' "$shot")
    echo "unique colours: $colors"
    [ "$colors" -gt 8 ] || { echo "screenshot looks blank"; exit 1; }
    ;;
  *)
    "$bin" --screenshot "$shot" --exit-after-ms 30000 >"$log" 2>"$out/stderr.txt" || true
    ;;
esac

cat "$log"
grep -q '"first_frame"' "$log" || { echo "no first frame"; tail -50 "$out/stderr.txt"; exit 1; }
[ -s "$shot" ] || { echo "no screenshot"; tail -50 "$out/stderr.txt"; exit 1; }
echo "screenshot: $shot ($(wc -c <"$shot") bytes)"
