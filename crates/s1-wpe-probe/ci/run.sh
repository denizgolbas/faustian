#!/usr/bin/env bash
# UI-S1.5 check: run the WPE probe as a native Wayland client of a headless compositor and
# check that the page arrives as frames, is drawn by GPUI, and (mutter) receives click and text.
#
#   run.sh <binary> <out-dir> [session ...]
#
# Sessions (default: both):
#   wayland-mutter  mutter --wayland --headless --no-x11. Through mutter's RemoteDesktop and
#                   ScreenCast D-Bus APIs (PipeWire): a screenshot of what the compositor shows,
#                   checked pixel by pixel, then a click and typing (ci/drive.py).
#   wayland-kwin    kwin_wayland --virtual; frames and GPUI's drawing calls only. Neither input
#                   injection nor KWin's screenshot API is available here: ScreenShot2 needs
#                   OpenGL compositing, and without a DRM device kwin falls back to QPainter.
#   egl-kwin        kwin_wayland --virtual, the probe started with `--export egl`: the one attempt
#                   at WPEBackend-fdo's EGL export mode (dmabuf / EGLImage). Its checks only
#                   require that the attempt reports how it ended; egl.txt lists what came out.
# (Weston was tried for a second screenshot: its headless backend has no wl_seat, and GPUI 0.3.0
# refuses to start without one.)
#
# No X server anywhere: DISPLAY is unset and GPUI is allowed only its Wayland backend.
# Everything is headless: no window is ever shown on a real screen.
# Needs: ci/packages.txt (mutter kwin-wayland pipewire wireplumber gstreamer imagemagick ...).
set -uo pipefail
here=$(dirname "$(realpath "$0")")

if [ "${1:-}" = "--inner" ]; then
  # ---- runs inside the session: WAYLAND_DISPLAY is set ----
  session="$2"; bin="$3"; out="$4"
  log="$out/run.jsonl"; res="$out/checks.txt"
  : >"$res"
  fails=0
  pass() { echo "PASS $1" | tee -a "$res"; }
  fail() { echo "FAIL $1" | tee -a "$res"; fails=$((fails + 1)); }
  check() { local name="$1"; shift; if "$@"; then pass "$name"; else fail "$name"; fi; }
  # count <pattern> [<pattern> ...]: lines that match every pattern (JSON key order is not fixed)
  count() {
    local f="$log" n
    n=$(grep -- "$1" "$f" 2>/dev/null) || { echo 0; return; }
    shift
    for p in "$@"; do n=$(grep -- "$p" <<<"$n") || { echo 0; return; }; done
    grep -c . <<<"$n"
  }
  # wait_count <at-least> <seconds> <pattern> [<pattern> ...]
  wait_count() {
    local n="$1" secs="$2"; shift 2
    for _ in $(seq 1 $((secs * 10))); do
      [ "$(count "$@")" -ge "$n" ] && return 0
      sleep 0.1
    done
    return 1
  }
  near() { local d=$(($1 - $2)); [ "${d#-}" -le 2 ]; }
  # near2 <x> <y> <want-x> <want-y>
  near2() { near "$1" "$3" && near "$2" "$4"; }
  # field <event-line-pattern> <field>: the number in the last matching line
  field() { grep -- "$1" "$log" | tail -1 | grep -o "\"$2\":-\\?[0-9.]*" | head -1 | cut -d: -f2 | cut -d. -f1; }

  # px <png> <x> <y> <r> <g> <b>: the pixel is that colour, give or take 16 per channel
  px() {
    local got r g b
    got=$(convert "$1" -crop "1x1+$2+$3" -depth 8 \
      -format '%[fx:int(255*r+.5)] %[fx:int(255*g+.5)] %[fx:int(255*b+.5)]' info: 2>/dev/null) || return 1
    echo "  pixel ($2,$3) = $got, want $4 $5 $6" >>"$res"
    read -r r g b <<<"$got"
    [ -n "${b:-}" ] || return 1
    near16() { local d=$(($1 - $2)); [ "${d#-}" -le 16 ]; }
    near16 "$r" "$4" && near16 "$g" "$5" && near16 "$b" "$6"
  }

  echo "session=$session WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-} DISPLAY=${DISPLAY:-}" >"$out/session.txt"
  if [ "$session" = egl-kwin ]; then
    # WAYLAND_DEBUG=client in the app and its web process: the protocol lines about buffers
    # (linux-dmabuf, wl_shm, wpe_bridge) go to wayland-debug.txt, the rest of stderr as usual.
    debug_pat='linux_dmabuf|linux_buffer_params|wl_shm|wpe_bridge|dmabuf_pool'
    env -u DISPLAY WAYLAND_DEBUG=client "$bin" --exit-after-ms "${PROBE_EGL_RUN_MS:-10000}" --export egl \
      >"$log" 2> >(tee >(grep -E "$debug_pat" >"$out/wayland-debug.txt") \
                   | grep -v -E '^\[ *[0-9.]+\]' >"$out/stderr.txt") &
  else
    env -u DISPLAY "$bin" --exit-after-ms "${PROBE_RUN_MS:-30000}" --export shm \
      >"$log" 2>"$out/stderr.txt" &
  fi
  pid=$!
  # wait_exit: sets $code to the exit code, or "timeout" (then the app is killed)
  wait_exit() {
    code=timeout
    for _ in $(seq 1 600); do
      if ! kill -0 "$pid" 2>/dev/null; then wait "$pid"; code=$?; break; fi
      sleep 0.1
    done
    [ "$code" = timeout ] && kill -9 "$pid" 2>/dev/null
    echo "  exit code: $code" >>"$res"
  }

  if [ "$session" = egl-kwin ]; then
    # The dmabuf attempt. Not a pass/fail on dmabuf: the checks require only that the attempt
    # ran and reported how it ended. What happened is in egl.txt.
    check "started in EGL export mode"            wait_count 1 10 '"event":"export_mode"' '"mode":"egl"'
    check "EGL attempt reported its result"       wait_count 1 30 '"kind":"egl_init"'
    wait_exit
    check "clean quit (exit 0)" [ "$code" = 0 ]
    no_panic() { ! grep -q 'panicked' "$out/stderr.txt"; }
    check "no panic" no_panic
    {
      grep -E '"kind":"(egl|egl_init|export|error|web_process_terminated)"|"event":"(wpe_started|gpu)"' "$log"
      echo "frames: $(count '"event":"frame"') (via: $(grep '"event":"frame"' "$log" | grep -o '"via":"[^"]*"' | sort | uniq -c | tr -s ' ' | tr '\n' ';'))"
      echo "paints: $(count '"event":"paint"')"
      echo "page ready: $(count '"t":"ready"')"
      sleep 1  # the stderr filters finish after the app
      d="$out/wayland-debug.txt"
      echo "web process side, from WAYLAND_DEBUG (count of lines):"
      for p in '"zwp_linux_dmabuf_v1", ' 'zwp_linux_dmabuf_v1#[0-9]+\.modifier' \
               'zwp_linux_dmabuf_v1#[0-9]+\.create_params' 'zwp_linux_buffer_params' \
               'zwp_linux_dmabuf_v1#[0-9]+\.destroy' 'wl_shm#[0-9]+\.create_pool' \
               'wl_shm_pool#[0-9]+\.create_buffer'; do
        echo "  $p: $(grep -c -E -- "$p" "$d" 2>/dev/null)"
      done
    } >"$out/egl.txt"
    cat "$out/egl.txt" >>"$res"
    echo "$fails" >"$out/done"
    exit 0
  fi

  check "native Wayland client, no X display"   wait_count 1 10 '"event":"start"' '"display":""'
  check "GPUI window opened"                    wait_count 1 30 '"event":"window_open"'
  check "WPE view created"                      wait_count 1 30 '"event":"wpe_started"' '"ok":true'
  check "page reported ready"                   wait_count 1 60 '"t":"ready"'
  check "WPE exported a frame (shm)"            wait_count 1 30 '"event":"frame"' '"kind":"shm"' '"ok":true'
  check "GPUI drew 10 frames"                   wait_count 10 30 '"event":"paint"'
  # The page must be the size of the window, after the fullscreen resize has gone through.
  sleep 2
  fw=$(field '"event":"frame"' w); fh=$(field '"event":"frame"' h)
  rw=$(field '"event":"resize"' w); rh=$(field '"event":"resize"' h)
  echo "  last frame ${fw}x${fh}, window ${rw}x${rh}" >>"$res"
  same_size() { [ -n "$fw" ] && [ "$fw" = "$rw" ] && [ "$fh" = "$rh" ]; }
  check "frame size is the window size"         same_size

  case "$session" in
    wayland-mutter)
      # A screenshot, then a click in the page's input field and typing into it.
      python3 -I "$here/drive.py" mutter "$out" 640 500 merhaba >"$out/drive.txt" 2>&1
      drive_code=$?
      cat "$out/drive.txt" >>"$res"
      check "drive.py finished without error" [ "$drive_code" = 0 ]
      check "screenshot taken"              [ -f "$out/shot.png" ]
      check "shot: red band at the top"     px "$out/shot.png" 640 50 229 72 77
      check "shot: green page background"   px "$out/shot.png" 640 150 48 164 108
      check "shot: blue input field"        px "$out/shot.png" 640 500 62 99 221
      check "GPUI got the click"                wait_count 1 5 '"event":"mouse_down"'
      mx=$(field '"event":"mouse_down"' x); my=$(field '"event":"mouse_down"' y)
      check "GPUI click is at 640,500"          near2 "${mx:-0}" "${my:-0}" 640 500
      check "page got the click"                wait_count 1 5 '"t":"click"'
      px=$(field '"t":"click"' x); py=$(field '"t":"click"' y)
      echo "  GPUI click ($mx,$my), page click ($px,$py)" >>"$res"
      check "page click is where GPUI saw it"   near2 "${px:-0}" "${py:-0}" "${mx:-9999}" "${my:-9999}"
      check "click landed on the input field"   [ "$(count '"t":"click"' '"target":"field"')" -ge 1 ]
      check "input field took focus"            wait_count 1 5 '"t":"focus"'
      check "GPUI got 7 key presses"            wait_count 7 5 '"event":"key_down"'
      check "typing reached the page"           wait_count 1 5 '"value":"merhaba"'
      ;;
  esac

  # Let it run to its own exit: the frame rate needs a few seconds of numbers.
  wait_exit
  check "clean quit (exit 0)" [ "$code" = 0 ]
  no_web_crash() { ! grep -q '"web_process_terminated"' "$log"; }
  no_panic() { ! grep -q 'panicked' "$out/stderr.txt"; }
  check "no crash of the web process" no_web_crash
  check "no panic" no_panic

  # Numbers for the report: raw lists, summarised in RAPOR.md.
  vals() { grep "$1" "$log" | grep -o "\"$2\":[0-9]*" | cut -d: -f2 | tr '\n' ' '; }
  {
    echo "versions: $(grep '"event":"start"' "$log" | grep -o '"versions":"[^"]*"')"
    echo "frames_total: $(count '"event":"frame"')"
    echo "paints_total: $(count '"event":"paint"')"
    echo "exports_other: $(count '"kind":"export"')"
    echo "page_raf_per_s: $(vals '"t":"raf"' frames)"
    echo "copy_us: $(vals '"event":"frame"' copy_us)"
    echo "export_to_render_us: $(vals '"event":"paint"' export_to_render_us)"
    echo "wrap_us: $(vals '"event":"paint"' wrap_us)"
    echo "input_to_page_us: $(vals '"event":"page"' input_to_page_us)"
    echo "frame_size: ${fw}x${fh}"
  } >"$out/numbers.txt"
  echo "$fails" >"$out/done"
  exit 0
fi

# ---- outer: start each session, run the inner part in it, tear it down ----
bin=$(realpath "$1"); out="$2"; shift 2
[ $# -gt 0 ] || set -- wayland-mutter wayland-kwin egl-kwin
mkdir -p "$out"; out=$(realpath "$out")
self=$(realpath "$0")

if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
  exec dbus-run-session -- "$self" "$bin" "$out" "$@"
fi
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$(mktemp -d)}"
chmod 700 "$XDG_RUNTIME_DIR"
export NO_AT_BRIDGE=1
# The CI job runs as root in a container, where WebKit's bubblewrap sandbox cannot set up its
# namespaces. The probe loads only its own inline page. A shipped app keeps the sandbox on.
export WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
unset WAYLAND_DISPLAY DISPLAY

failed_sessions=0
for session in "$@"; do
  dir="$out/$session"; mkdir -p "$dir"
  if [ -e "$dir/done" ]; then echo "$dir already has results; give a new out dir"; exit 2; fi
  inner=("$self" --inner "$session" "$bin" "$dir")
  echo "== $session"
  case "$session" in
    wayland-mutter)
      # mutter's screen cast is a PipeWire stream; wireplumber links it to gst-launch.
      pipewire >"$dir/pipewire.txt" 2>&1 &
      ppids="$!"
      sleep 0.5
      wireplumber >"$dir/wireplumber.txt" 2>&1 &
      ppids="$ppids $!"
      mutter --wayland --headless --no-x11 --virtual-monitor 1280x800 --wayland-display "wl-$session" \
        -- "${inner[@]}" >"$dir/compositor.txt" 2>&1 &
      cpid=$! ;;
    wayland-kwin | egl-kwin)
      kwin_wayland --virtual --width 1280 --height 800 \
        --no-lockscreen --no-global-shortcuts --socket "wl-$session" \
        --exit-with-session "$(printf '%q ' "${inner[@]}")" >"$dir/compositor.txt" 2>&1 &
      cpid=$! ;;
    *) echo "unknown session: $session"; exit 2 ;;
  esac
  for _ in $(seq 1 1800); do [ -f "$dir/done" ] && break; sleep 0.1; done
  # shellcheck disable=SC2086
  kill $cpid ${ppids:-} 2>/dev/null; sleep 0.5; kill -9 $cpid ${ppids:-} 2>/dev/null; ppids=""
  if [ -f "$dir/done" ]; then
    f=$(cat "$dir/done")
  else
    f=1; echo "FAIL session never finished" | tee -a "$dir/checks.txt"
  fi
  echo "-- $session: $(grep -c '^PASS' "$dir/checks.txt") passed, $(grep -c '^FAIL' "$dir/checks.txt") failed"
  [ "$f" = 0 ] || failed_sessions=$((failed_sessions + 1))
done

echo
echo "| session | passed | failed |"; echo "|---|---|---|"
for session in "$@"; do
  echo "| $session | $(grep -c '^PASS' "$out/$session/checks.txt" 2>/dev/null) | $(grep -c '^FAIL' "$out/$session/checks.txt" 2>/dev/null) |"
done
[ "$failed_sessions" -eq 0 ]
