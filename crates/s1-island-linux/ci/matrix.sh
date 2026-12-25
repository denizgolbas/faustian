#!/usr/bin/env bash
# S1.4 check: run the island spike in each session type and drive it from outside with X tools.
#
#   matrix.sh <binary> <out-dir> [session ...]
#
# ISLAND_ARGS, if set, is added to the app's command line (word-split), for example
# ISLAND_ARGS="--close-stall-ms 10" for the quit race check (a `test-hooks` build only).
# MATRIX_MODE=bridge runs the scripted bridge test (`--bridge-test`, s1-bridge) in each
# session instead of driving the probe page; each check of its report becomes a line.
#
# <out-dir> should be new or empty. Sessions (default: all five):
#   x11-bare        Xvfb, no window manager
#   x11-mutter      Xvfb + mutter --x11            (GNOME's window manager on X11)
#   x11-kwin        Xvfb + kwin_x11                (KDE's window manager on X11)
#   wayland-mutter  mutter --wayland --headless    (GNOME's compositor, app through XWayland)
#   wayland-kwin    kwin_wayland --virtual         (KDE's compositor, app through XWayland)
#
# Everything is headless: no window is ever shown on a real screen.
# Needs: xvfb xwayland mutter kwin-x11 kwin-wayland xdotool x11-utils x11-apps imagemagick dbus.
set -uo pipefail

if [ "${1:-}" = "--inner" ]; then
  # ---- runs inside the session: DISPLAY (and on Wayland, WAYLAND_DISPLAY) are set ----
  session="$2"; bin="$3"; out="$4"
  log="$out/run.jsonl"; res="$out/checks.txt"
  : >"$res"
  fails=0
  pass() { echo "PASS $1" | tee -a "$res"; }
  fail() { echo "FAIL $1" | tee -a "$res"; fails=$((fails + 1)); }
  check() { local name="$1"; shift; if "$@"; then pass "$name"; else fail "$name"; fi; }
  count() { grep -c -- "$1" "$log" 2>/dev/null || true; }
  # wait_count <pattern> <at-least> <seconds>
  wait_count() {
    for _ in $(seq 1 $(($3 * 10))); do
      [ "$(count "$1")" -ge "$2" ] && return 0
      sleep 0.1
    done
    return 1
  }
  # px <png> <x> <y> <r> <g> <b>: the pixel is that colour, give or take 16 per channel
  px() {
    local got r g b
    got=$(convert "$1" -crop "1x1+$2+$3" -depth 8 \
      -format '%[fx:int(255*r+.5)] %[fx:int(255*g+.5)] %[fx:int(255*b+.5)]' info: 2>/dev/null) || return 1
    echo "  pixel $(basename "$1") ($2,$3) = $got, want $4 $5 $6" >>"$res"
    read -r r g b <<<"$got"
    [ -n "${b:-}" ] || return 1
    near() { local d=$(($1 - $2)); [ "${d#-}" -le 16 ]; }
    near "$r" "$4" && near "$g" "$5" && near "$b" "$6"
  }
  shot() { xwd -silent -id "$wid" 2>/dev/null | convert xwd:- "$1" 2>/dev/null; }
  no_errors() { ! grep -Eiq 'BadWindow|BadDrawable|X Window System error|Gdk-ERROR|panicked' "$out/stderr.txt"; }
  last_resize_is() {
    local last; last=$(grep '"t":"probe.resize"' "$log" | tail -1)
    grep -q "\"w\":$1[,}]" <<<"$last" && grep -q "\"h\":$2[,}]" <<<"$last"
  }
  viewable() { xwininfo -id "$wid" 2>/dev/null | grep -q 'Map State: IsViewable'; }
  # Under a window manager the app window gets a frame as parent; wait for that before input.
  managed() { [ "$session" = x11-bare ] || ! xwininfo -tree -id "$wid" 2>/dev/null | grep -q 'Parent window id: .*(the root window)'; }
  wait_for() { local n="$1"; shift; for _ in $(seq 1 $((n * 10))); do "$@" && return 0; sleep 0.1; done; return 1; }
  diag() {
    {
      echo "--- $1"
      xdotool getmouselocation 2>&1
      xprop -root _NET_ACTIVE_WINDOW _NET_CLIENT_LIST 2>&1
      xwininfo -id "$wid" 2>&1 | grep -E 'Absolute|Width|Height|Map State'
    } >>"$out/diag.txt"
  }

  {
    echo "session=$session DISPLAY=${DISPLAY:-} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-}"
    xdpyinfo 2>/dev/null | grep -E "vendor string|vendor release|dimensions" || echo "xdpyinfo failed"
  } >"$out/session.txt"

  if [ "${MATRIX_MODE:-}" = bridge ]; then
    # shellcheck disable=SC2086
    "$bin" --bridge-test --exit-after-ms 60000 ${ISLAND_ARGS:-} >"$log" 2>"$out/stderr.txt" &
    pid=$!
    code=timeout
    for _ in $(seq 1 700); do
      if ! kill -0 "$pid" 2>/dev/null; then wait "$pid"; code=$?; break; fi
      sleep 0.1
    done
    [ "$code" = timeout ] && kill -9 "$pid" 2>/dev/null
    echo "  exit code: $code" >>"$res"
    report=$(grep '"event":"bridge_test"' "$log" | tail -1)
    printf '%s\n' "$report" >"$out/bridge.json"
    check "bridge test wrote its report" [ -n "$report" ]
    # One line per check of the report: {"detail":…,"name":"…","pass":true|false}
    grep -o '"name":"[^"]*","pass":\(true\|false\)' <<<"$report" | while IFS= read -r c; do
      name=${c#\"name\":\"}; name=${name%%\",\"pass\"*}
      case "$c" in *'"pass":true') echo "PASS bridge: $name" ;; *) echo "FAIL bridge: $name" ;; esac
    done | tee -a "$res"
    check "bridge test exited 0" [ "$code" = 0 ]
    check "no X or GTK error on stderr" no_errors
    grep -c '^FAIL' "$res" >"$out/done"
    exit 0
  fi

  # shellcheck disable=SC2086
  "$bin" --exit-after-ms 90000 ${ISLAND_ARGS:-} >"$log" 2>"$out/stderr.txt" &
  pid=$!

  check "page reported ready" wait_count '"t":"sys.ready"' 1 40
  case "$session" in
    wayland-*) check "backend: x11 through XWayland" grep -q '"backend":"x11".*"via_xwayland":true' "$log" ;;
    *)         check "backend: x11, no Wayland"      grep -q '"backend":"x11".*"via_xwayland":false' "$log" ;;
  esac
  check "page is the top document on its own origin" grep -q '"origin":"faustian-island://probe".*"top":true' "$log"
  check "CSP header blocked the inline script"       grep -q '"inlineRan":false' "$log"
  check "host → page → host ping"                    wait_count '"event":"ping_rtt"' 1 10

  # The app logs its own X window id. Searching by title is wrong under mutter: its frame
  # window carries the same title.
  wid=$(grep '"event":"island_create"' "$log" | grep -o '"xid":[0-9]*' | cut -d: -f2)
  check "app logged its X window id" [ -n "$wid" ]
  check "window is viewable"                wait_for 10 viewable
  check "window manager manages the window" wait_for 10 managed
  [ "$session" = x11-bare ] || xdotool windowactivate "$wid" 2>>"$out/diag.txt"
  xwininfo -tree -id "$wid" >"$out/xtree.txt" 2>&1
  xwininfo -root -tree >"$out/xtree-root.txt" 2>&1
  diag "before input"
  check "island is a 900x560 child at +0+40" grep -Eq '900x560\+0\+40' "$out/xtree.txt"

  # The first paint of the island can come after "ready"; retry for up to 8 s and record how
  # long it took. No input and no resize happens before this, so a black island here is real.
  painted=never
  for i in $(seq 1 16); do
    sleep 0.5
    shot "$out/shot-1.png"
    if px "$out/shot-1.png" 600 400 48 164 108; then painted="$((i * 500)) ms"; break; fi
  done
  echo "  island painted after: $painted" >>"$res"
  check "shot 1: native top bar is blue" px "$out/shot-1.png" 600 20 62 99 221
  check "shot 1: island is green"        px "$out/shot-1.png" 600 400 48 164 108
  check "shot 1: island corner is red"   px "$out/shot-1.png" 890 590 229 72 77

  # Input: a native button, a button in the island, then typing into the island's field.
  xdotool mousemove --window "$wid" 68 20 click 1
  check "click reaches the native button" wait_count '"event":"native_click"' 1 5
  xdotool mousemove --window "$wid" 100 205 click 1
  check "click reaches the island button" wait_count '"t":"probe.click"' 1 5
  xdotool mousemove --window "$wid" 120 155 click 1
  check "island field takes focus"        wait_count '"t":"probe.focus"' 1 5
  xdotool type --delay 40 "merhaba"
  check "typing reaches the island field" wait_count '"value":"merhaba"' 1 5
  xdotool mousemove --window "$wid" 68 20 click 1
  check "native button still works after island focus" wait_count '"event":"native_click"' 2 5
  diag "after input"
  shot "$out/shot-input.png"

  # Resize: the island must follow the window. Each step waits for the page to report the new size.
  n=$(count '"event":"resize_lag"')
  steps=0; followed=0
  for wh in "700 500" "1000 700" "820 640" "1100 720" "640 480" "960 600" "760 560" "1040 680" "880 520" "1000 640"; do
    # shellcheck disable=SC2086
    xdotool windowsize "$wid" $wh
    steps=$((steps + 1)); n=$((n + 1))
    if wait_count '"event":"resize_lag"' "$n" 5; then
      followed=$((followed + 1))
    else
      n=$(count '"event":"resize_lag"')
    fi
  done
  echo "  resize steps followed: $followed/$steps" >>"$res"
  check "island followed every resize step" [ "$followed" -eq "$steps" ]
  check "final island size is 1000x600"     last_resize_is 1000 600
  sleep 1
  shot "$out/shot-2.png"
  check "shot 2: native top bar is blue" px "$out/shot-2.png" 600 20 62 99 221
  check "shot 2: island is green"        px "$out/shot-2.png" 600 400 48 164 108
  check "shot 2: island corner is red"   px "$out/shot-2.png" 990 630 229 72 77
  check "page animation frames are running" grep -Eq '"frames":[1-9]' "$log"

  # Quit through the native button: the island must go first, with no X error.
  xdotool mousemove --window "$wid" 196 20 click 1
  code=timeout
  for _ in $(seq 1 100); do
    if ! kill -0 "$pid" 2>/dev/null; then wait "$pid"; code=$?; break; fi
    sleep 0.1
  done
  if [ "$code" = timeout ]; then
    # Where is it stuck? Only when gdb happens to be installed.
    command -v gdb >/dev/null && gdb -p "$pid" -batch -ex "thread apply all bt 25" >"$out/hang-bt.txt" 2>&1
    kill -9 "$pid" 2>/dev/null
  fi
  echo "  exit code: $code" >>"$res"
  check "clean quit (exit 0)"         [ "$code" = 0 ]
  check "quit event logged"           grep -q '"event":"quit"' "$log"
  check "island thread closed in time" grep -q '"island_closed":true' "$log"
  check "no X or GTK error on stderr" no_errors

  # Numbers for the report.
  us() { grep "\"event\":\"$1\"" "$log" | grep -o '"us":[0-9]*' | cut -d: -f2 | tr '\n' ' '; }
  {
    echo "resize_lag_us: $(us resize_lag)"
    echo "ping_rtt_us: $(us ping_rtt)"
    echo "island_create_ms: $(grep '"event":"island_create"' "$log" | grep -o '"ms":[0-9]*' | cut -d: -f2)"
    echo "ready_t_us: $(grep '"t":"sys.ready"' "$log" | grep -o '"t_us":[0-9]*' | cut -d: -f2)"
    echo "raf_frames_per_s: $(grep '"t":"probe.raf"' "$log" | grep -o '"frames":[0-9]*' | cut -d: -f2 | tr '\n' ' ')"
    echo "first_paint: $painted"
    echo "dpr: $(grep '"t":"probe.state"' "$log" | grep -o '"dpr":[0-9.]*' | cut -d: -f2)"
  } >"$out/numbers.txt"
  echo "$fails" >"$out/done"
  exit 0
fi

# ---- outer: start each session, run the inner part in it, tear it down ----
bin=$(realpath "$1"); out="$2"; shift 2
[ $# -gt 0 ] || set -- x11-bare x11-mutter x11-kwin wayland-mutter wayland-kwin
mkdir -p "$out"; out=$(realpath "$out")
self=$(realpath "$0")

if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
  exec dbus-run-session -- "$self" "$bin" "$out" "$@"
fi
export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-$(mktemp -d)}"
chmod 700 "$XDG_RUNTIME_DIR"
export NO_AT_BRIDGE=1
# kwin_wayland refuses to start Xwayland without the socket directory.
[ -d /tmp/.X11-unix ] || { mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix; }
unset WAYLAND_DISPLAY DISPLAY

start_xvfb() {
  export DISPLAY=":$1"
  Xvfb "$DISPLAY" -screen 0 1280x800x24 >/dev/null 2>&1 &
  pids="$pids $!"
  for _ in $(seq 1 50); do xdpyinfo >/dev/null 2>&1 && return 0; sleep 0.1; done
  echo "Xvfb did not start"; return 1
}

# A window manager is up once it has set _NET_SUPPORTING_WM_CHECK on the root window. On a slow
# runner kwin_x11 needs well over 3 s; an app started before that is adopted half-way through.
wait_wm() {
  for _ in $(seq 1 300); do
    xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep -q 'window id' && return 0
    sleep 0.1
  done
  echo "window manager did not start"; return 1
}

failed_sessions=0
display=90
for session in "$@"; do
  dir="$out/$session"; mkdir -p "$dir"
  if [ -e "$dir/done" ]; then echo "$dir already has results; give a new out dir"; exit 2; fi
  pids=""
  # Each session starts with empty config, cache and data directories. kwin writes kwinrc on its
  # first run; in CI a second kwin_x11 on the same runner (the bridge step after the probe step)
  # never set _NET_SUPPORTING_WM_CHECK, on both runners. Not seen in a local container, so the
  # cause is not proven; a fresh state removes the one thing the two starts did not share.
  home=$(mktemp -d "$XDG_RUNTIME_DIR/home-$session.XXXXXX")
  export XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" XDG_DATA_HOME="$home/data"
  mkdir -p "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_DATA_HOME"
  inner=("$self" --inner "$session" "$bin" "$dir")
  echo "== $session"
  case "$session" in
    x11-bare)
      start_xvfb $display && "${inner[@]}" ;;
    x11-mutter)
      start_xvfb $display && { mutter --x11 >"$dir/wm.txt" 2>&1 & pids="$pids $!"; wait_wm && "${inner[@]}"; } ;;
    x11-kwin)
      start_xvfb $display && { kwin_x11 >"$dir/wm.txt" 2>&1 & pids="$pids $!"; wait_wm && "${inner[@]}"; } ;;
    wayland-mutter)
      mutter --wayland --headless --virtual-monitor 1280x800 --wayland-display "wl-$session" \
        -- "${inner[@]}" >"$dir/wm.txt" 2>&1 &
      pids="$pids $!" ;;
    wayland-kwin)
      # The virtual backend has no DRM device, and Xwayland 23.2.6 with glamor segfaults on
      # that. A real KDE session has a DRM device; this only applies to the headless run.
      XWAYLAND_NO_GLAMOR=1 kwin_wayland --virtual --width 1280 --height 800 --xwayland --no-lockscreen --no-global-shortcuts \
        --socket "wl-$session" --exit-with-session "$(printf '%q ' "${inner[@]}")" >"$dir/wm.txt" 2>&1 &
      pids="$pids $!" ;;
    *) echo "unknown session: $session"; exit 2 ;;
  esac
  for _ in $(seq 1 1500); do [ -f "$dir/done" ] && break; sleep 0.1; done
  # shellcheck disable=SC2086
  kill $pids 2>/dev/null; sleep 0.5; kill -9 $pids 2>/dev/null
  unset DISPLAY; display=$((display + 1))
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
