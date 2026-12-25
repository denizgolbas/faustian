#!/usr/bin/env bash
# UI-S1.9 freeze test in each Linux session type, all headless.
#
#   sessions.sh <binary> <out-dir> [session ...]
#
# FREEZE_ARGS, if set, is added to the test's command line (word-split), for example
# FREEZE_ARGS="--order plan" or FREEZE_ARGS="--fault late-hide" (a test-hooks build).
# FREEZE_GATE=0 records the result without failing (the plan-order comparison run).
#
# Sessions (default: all five), started the same way as s1-island-linux/ci/matrix.sh:
#   x11-bare        Xvfb, no window manager
#   x11-mutter      Xvfb + mutter --x11
#   x11-kwin        Xvfb + kwin_x11
#   wayland-mutter  mutter --wayland --headless   (app through XWayland)
#   wayland-kwin    kwin_wayland --virtual        (app through XWayland)
#
# The test drives itself (src/app.rs): it captures its own window with X GetImage and types
# with XTest. This script only starts sessions and turns the report into PASS/FAIL lines.
set -uo pipefail

if [ "${1:-}" = "--inner" ]; then
  session="$2"; bin="$3"; out="$4"
  log="$out/run.jsonl"; res="$out/checks.txt"
  : >"$res"
  {
    echo "session=$session DISPLAY=${DISPLAY:-} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-}"
    xdpyinfo 2>/dev/null | grep -E "vendor string|vendor release|dimensions" || echo "xdpyinfo failed"
  } >"$out/session.txt"
  # shellcheck disable=SC2086
  "$bin" --out "$out" --exit-after-ms 150000 ${FREEZE_ARGS:-} >"$log" 2>"$out/stderr.txt" &
  pid=$!
  code=timeout
  for _ in $(seq 1 1800); do
    if ! kill -0 "$pid" 2>/dev/null; then wait "$pid"; code=$?; break; fi
    sleep 0.1
  done
  [ "$code" = timeout ] && kill -9 "$pid" 2>/dev/null
  echo "  exit code: $code" >>"$res"
  report=$(grep '"event":"freeze_test"' "$log" | tail -1)
  if [ -n "$report" ]; then echo "PASS test wrote its report" >>"$res"; else echo "FAIL test wrote its report" >>"$res"; fi
  # One line per check (the test writes them itself; no JSON tools needed here).
  if [ -f "$out/report-checks.txt" ]; then cat "$out/report-checks.txt" >>"$res"; else echo "FAIL report-checks.txt written" >>"$res"; fi
  if grep -Eiq 'BadWindow|BadDrawable|X Window System error|Gdk-ERROR|panicked' "$out/stderr.txt"; then
    echo "FAIL no X, GTK or panic error on stderr" >>"$res"
  else
    echo "PASS no X, GTK or panic error on stderr" >>"$res"
  fi
  if [ "$code" = 0 ]; then echo "PASS test exited 0" >>"$res"; else echo "FAIL test exited 0" >>"$res"; fi
  cat "$res"
  grep -c '^FAIL' "$res" >"$out/done"
  exit 0
fi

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
[ -d /tmp/.X11-unix ] || { mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix; }
unset WAYLAND_DISPLAY DISPLAY

start_xvfb() {
  export DISPLAY=":$1"
  Xvfb "$DISPLAY" -screen 0 1280x800x24 >/dev/null 2>&1 &
  pids="$pids $!"
  for _ in $(seq 1 50); do
    if xdpyinfo >/dev/null 2>&1; then
      dbus-update-activation-environment DISPLAY || { echo "could not pass DISPLAY to the session bus"; return 1; }
      return 0
    fi
    sleep 0.1
  done
  echo "Xvfb did not start"; return 1
}

wait_wm() {
  for _ in $(seq 1 300); do
    xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep -q 'window id' && return 0
    sleep 0.1
  done
  echo "window manager did not start"; return 1
}

failed_sessions=0
display=110
for session in "$@"; do
  dir="$out/$session"; mkdir -p "$dir"
  if [ -e "$dir/done" ]; then echo "$dir already has results; give a new out dir"; exit 2; fi
  pids=""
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
      XWAYLAND_NO_GLAMOR=1 kwin_wayland --virtual --width 1280 --height 800 --xwayland --no-lockscreen --no-global-shortcuts \
        --socket "wl-$session" --exit-with-session "$(printf '%q ' "${inner[@]}")" >"$dir/wm.txt" 2>&1 &
      pids="$pids $!" ;;
    *) echo "unknown session: $session"; exit 2 ;;
  esac
  for _ in $(seq 1 2400); do [ -f "$dir/done" ] && break; sleep 0.1; done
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
[ "${FREEZE_GATE:-1}" = 0 ] || [ "$failed_sessions" -eq 0 ]
