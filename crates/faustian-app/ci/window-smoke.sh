#!/usr/bin/env bash
# The app's window on Linux and Windows, for real: a window with web islands, the hub the app
# starts itself, and faustiand's stand-in agent. For CI runners (on Linux under Xvfb): the
# window is a real one there, because a web view is a child window.
#
#   window-smoke.sh <target dir> <out dir>
#
# Needs these built: `cargo build -p faustian-app --features test-acp-stub` and
# `cargo build -p fa-island-host --features smoke`.
#
# Steps, each with its exit code and output under <out dir>:
#   host-swap   the island host alone: a page loads, says ready after its first frame, a second
#               island takes its place, the first comes back, gets a frame and is as wide as
#               before; the engine's picture of it is a PNG of the island's size
#   host-quit   the app quits with a live island: exit 0
#   host-close-early  the app quits while the island's web view is still being made: it
#               must end by itself (30 s), with 0
#   host-focus  Windows, where the web view's window belongs to another thread than the
#               GPUI window: the keyboard goes into the web view and comes back out
#   host-drop   a file dropped on an island that takes file drops (no mouse): on Linux the
#               host takes it and queues its path; on Windows nothing is taken
#   shell       faustian-app --smoke: window, shell island ready over the bridge, hub connected
#   not-ready   a fault on purpose: the same with a 1 ms exit timer must exit 1, or the step
#               above could not fail
#   chat        faustian-app --smoke-chat: a chat with the stand-in agent, its answer drawn on
#               the chat page
# Exit 1 if a step did not end as it must.
set -uo pipefail
# Both as full paths: each step runs from a work folder of its own.
target="$(cd "$1" && pwd)" || { echo "no target dir: $1"; exit 2; }
out="$2"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
exe=""; wrap=()
# A path as the app (a native program) reads it.
native() { printf '%s' "$1"; }
case "$(uname -s)" in
  Linux) wrap=(dbus-run-session -- xvfb-run -a -s "-screen 0 1280x800x24") ;;
  *)
    exe=".exe"
    native() { cygpath -w "$1"; }
    ;;
esac
host="$target/fa-island-host-smoke$exe"
app="$target/faustian-app$exe"
stub="$target/faustian-app-acp-stub$exe"
for bin in "$host" "$app" "$stub"; do
  [ -x "$bin" ] || { echo "missing: $bin"; exit 2; }
done

failed=0
rows=()
# step <name> <wanted exit> <seconds> <must contain, or ""> <command ...>
step() {
  local name="$1" want="$2" limit="$3" must="$4"; shift 4
  local dir="$out/$name"; mkdir -p "$dir"
  # Its own data root (short: a Unix socket path has a length limit) and work folder.
  local root; root="$(mktemp -d "${TMPDIR:-/tmp}/fappXXXXXX")"
  mkdir -p "$root/w"
  echo "== $name"
  mkdir -p "$root/h"
  ( cd "$root/w" && FAUSTIAN_HOME="$(native "$root/h")" FAUSTIAN_TEST_ACP="$(native "$stub")" \
      /usr/bin/timeout --signal=KILL "$limit" "${wrap[@]}" "$@" >"$dir/stdout.txt" 2>"$dir/stderr.txt" )
  local code=$?
  echo "$code" >"$dir/exit"
  cat "$dir/stdout.txt"
  local ok=yes
  [ "$code" = "$want" ] || ok=no
  if [ -n "$must" ] && ! grep -q -- "$must" "$dir/stdout.txt"; then ok=no; fi
  if [ "$ok" = no ]; then
    failed=$((failed + 1))
    echo "-- $name: FAILED (exit $code, wanted $want${must:+, and \"$must\" in the output})"
    tail -n 25 "$dir/stderr.txt"
  else
    echo "-- $name: ok (exit $code)"
  fi
  rows+=("| $name | $code | $want | $ok |")
}

step host-swap 0 120 "picture " "$host" --swap --picture
step host-quit 0 120 "done in" "$host" --quit
step host-close-early 0 30 "closing with an island still starting" "$host" --close-early
if [ -n "$exe" ]; then
  step host-focus 0 120 "focus out" "$host" --focus
fi
# Linux takes the drop; on Windows file drops are not bound, and the try says so.
case "$(uname -s)" in
  Linux) drop_says="dropped 1 file at 12,34" ;;
  *) drop_says="file drops are not bound on this system" ;;
esac
step host-drop 0 120 "$drop_says" "$host" --drop
step shell 0 150 '"event":"ready"' "$app" --smoke --exit-after-ms 90000
step not-ready 1 60 "" "$app" --smoke --exit-after-ms 1
step chat 0 180 '"event":"chat_drawn"' "$app" --smoke-chat merhaba --exit-after-ms 120000

echo
echo "| step | exit | wanted | ok |"
echo "|---|---|---|---|"
printf '%s\n' "${rows[@]}"
[ "$failed" -eq 0 ]
