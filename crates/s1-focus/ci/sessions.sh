#!/usr/bin/env bash
# UI-S1.7 on Linux: run the scripted focus test (`faustian-focus --focus-test`) in each
# headless session type. The app presses its own keys through the X server (XTEST, with
# xdotool) and moves the pointer the same way; this script only starts the session, waits,
# and turns the report into one line per check.
#
#   sessions.sh <binary> <out-dir> <key table> [session ...]
#
# <key table> is a built-in table's name (klavye, plan03) or, with a slash in it, the path of a
# key table file.
#
# FOCUS_ARGS, if set, is added to the app's command line (word-split), for example
# FOCUS_ARGS="--mutate no-leave" for ci/mutations.sh (a `test-hooks` build only).
#
# <out-dir> should be new or empty. Sessions (default: all five), the same five as
# crates/s1-island-linux/ci/matrix.sh, whose session start-up this follows:
#   x11-bare        Xvfb, no window manager
#   x11-mutter      Xvfb + mutter --x11            (GNOME's window manager on X11)
#   x11-kwin        Xvfb + kwin_x11                (KDE's window manager on X11)
#   wayland-mutter  mutter --wayland --headless    (GNOME's compositor, app through XWayland)
#   wayland-kwin    kwin_wayland --virtual         (KDE's compositor, app through XWayland)
#
# Everything is headless: no window is ever shown on a real screen.
# Needs: xvfb xwayland mutter kwin-x11 kwin-wayland xdotool x11-utils dbus.
set -uo pipefail

if [ "${1:-}" = "--inner" ]; then
  # ---- runs inside the session: DISPLAY (and on Wayland, WAYLAND_DISPLAY) are set ----
  session="$2"; bin="$3"; out="$4"; keys="$5"
  log="$out/run.jsonl"; res="$out/checks.txt"
  : >"$res"
  pass() { echo "PASS $1" | tee -a "$res"; }
  fail() { echo "FAIL $1" | tee -a "$res"; }
  check() { local name="$1"; shift; if "$@"; then pass "$name"; else fail "$name"; fi; }
  no_errors() { ! grep -Eiq 'BadWindow|BadDrawable|BadMatch|X Window System error|Gdk-ERROR|panicked' "$out/stderr.txt"; }
  {
    echo "session=$session keys=$keys DISPLAY=${DISPLAY:-} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-}"
    xdpyinfo 2>/dev/null | grep -E "vendor string|vendor release|dimensions" || echo "xdpyinfo failed"
  } >"$out/session.txt"

  case "$keys" in */*) keys_arg="--keys-file" ;; *) keys_arg="--keys" ;; esac
  # shellcheck disable=SC2086
  "$bin" "$keys_arg" "$keys" --focus-test --real-keys --exit-after-ms 120000 ${FOCUS_ARGS:-} >"$log" 2>"$out/stderr.txt" &
  pid=$!
  code=timeout
  for _ in $(seq 1 1300); do
    if ! kill -0 "$pid" 2>/dev/null; then wait "$pid"; code=$?; break; fi
    sleep 0.1
  done
  [ "$code" = timeout ] && kill -9 "$pid" 2>/dev/null
  echo "  exit code: $code" >>"$res"
  report=$(grep '"event":"focus_test"' "$log" | tail -1)
  printf '%s\n' "$report" >"$out/focus.json"
  grep '"event":"keyboard"' "$log" | tail -1 | sed 's/^/  /' >>"$res"
  check "focus test wrote its report" [ -n "$report" ]
  # One line per check of the report. A check serializes as {"name":"…","pass":true|false,…}
  # and no check name has a double quote in it.
  grep -o '"name":"[^"]*","pass":\(true\|false\)\(,"detail":"[^"]*"\)\?\(,"ms":[0-9.]*\)\?' <<<"$report" | while IFS= read -r c; do
    name=${c#\"name\":\"}; name=${name%%\",\"pass\"*}
    ms=""; case "$c" in *'"ms":'*) ms=" (${c##*\"ms\":} ms)" ;; esac
    case "$c" in *'"pass":true'*) echo "PASS focus: $name$ms" ;; *) echo "FAIL focus: $name" ;; esac
  done | tee -a "$res"
  check "focus test exited 0" [ "$code" = 0 ]
  check "no X or GTK error on stderr" no_errors
  grep -c '^FAIL' "$res" >"$out/done"
  exit 0
fi

# ---- outer: start each session, run the inner part in it, tear it down ----
bin=$(realpath "$1"); out="$2"; keys="$3"; shift 3
[ $# -gt 0 ] || set -- x11-bare x11-mutter x11-kwin wayland-mutter wayland-kwin
mkdir -p "$out"; out=$(realpath "$out")
self=$(realpath "$0")

if [ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]; then
  exec dbus-run-session -- "$self" "$bin" "$out" "$keys" "$@"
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
  for _ in $(seq 1 50); do
    if xdpyinfo >/dev/null 2>&1; then
      # Services the bus starts (kwin_x11 asks for kglobalaccel) need the display
      # (crates/s1-island-linux/ci/matrix.sh has the story).
      if ! dbus-update-activation-environment DISPLAY; then
        echo "could not pass DISPLAY to the session bus"; return 1
      fi
      return 0
    fi
    sleep 0.1
  done
  echo "Xvfb did not start"; return 1
}

# A window manager is up once it has set _NET_SUPPORTING_WM_CHECK on the root window.
wait_wm() {
  for _ in $(seq 1 300); do
    xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep -q 'window id' && return 0
    sleep 0.1
  done
  echo "window manager did not start"; return 1
}

failed_sessions=0
display=70
for session in "$@"; do
  dir="$out/$session"; mkdir -p "$dir"
  if [ -e "$dir/done" ]; then echo "$dir already has results; give a new out dir"; exit 2; fi
  pids=""
  inner=("$self" --inner "$session" "$bin" "$dir" "$keys")
  echo "== $session ($keys)"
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
      # The virtual backend has no DRM device, and Xwayland with glamor segfaults on that.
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
echo "| session ($keys) | passed | failed |"; echo "|---|---|---|"
for session in "$@"; do
  echo "| $session | $(grep -c '^PASS' "$out/$session/checks.txt" 2>/dev/null) | $(grep -c '^FAIL' "$out/$session/checks.txt" 2>/dev/null) |"
done
[ "$failed_sessions" -eq 0 ]
