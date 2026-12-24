#!/usr/bin/env bash
# REL-0.6 check: panic, segfault and hang are each captured, scrubbed and symbolicated.
# Usage: rel06-check.sh <dir with crashy and wbs-dumpcheck> <out dir>
# Runs on macOS, Linux and Windows (Git Bash). Nothing here opens a window.
set -uo pipefail
BIN=$1; OUT=$2
EXE=; case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) EXE=.exe ;; esac
rm -rf "$OUT"; mkdir -p "$OUT"
# A made-up home folder. Its name must never show up in a report or a minidump.
MARK=home-zz9test
FAKE=$OUT/$MARK; mkdir -p "$FAKE/bin"
cp "$BIN/crashy$EXE" "$FAKE/bin/"
FAKE_NATIVE=$FAKE; command -v cygpath >/dev/null && FAKE_NATIVE=$(cygpath -w "$FAKE")
TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789
fail=0

wait_report() { for _ in $(seq 150); do ls "$1"/*/report.json >/dev/null 2>&1 && return 0; sleep 0.2; done; return 1; }

run() { # mode, expected kind, marker symbol
  local mode=$1 kind=$2 sym=$3
  # 1) Scrub run: the binary lives inside the made-up home, so its path is in the module list.
  local dir=$OUT/$mode-scrub
  HOME=$FAKE_NATIVE USERPROFILE=$FAKE_NATIVE WBS_CRASH_DIR=$dir "$FAKE/bin/crashy$EXE" "$mode" >"$OUT/$mode-scrub.log" 2>&1
  echo "$mode (scrub run): exit code $?"
  if wait_report "$dir" && "$BIN/wbs-dumpcheck$EXE" "$dir" --expect "$kind" --forbid "$MARK" --forbid "$TOKEN" > "$OUT/$mode-scrub.json"; then
    echo "  PASS scrub  $(cat "$OUT/$mode-scrub.json")"
  else echo "  FAIL scrub"; fail=1; fi
  # 2) Symbol run: the binary stays where it was built, so the debug info is found by path.
  dir=$OUT/$mode-sym
  HOME=$FAKE_NATIVE USERPROFILE=$FAKE_NATIVE WBS_CRASH_DIR=$dir "$BIN/crashy$EXE" "$mode" >"$OUT/$mode-sym.log" 2>&1
  if [ "$kind" = panic ]; then
    if wait_report "$dir" && grep -q "$sym" "$dir"/*/report.json; then echo "  PASS symbols: $sym is in the backtrace"
    else echo "  FAIL symbols"; fail=1; fi
  elif wait_report "$dir" && "$BIN/wbs-dumpcheck$EXE" "$dir" --expect "$kind" --symbol "$sym" > "$OUT/$mode-sym.json"; then
    echo "  PASS symbols $(cat "$OUT/$mode-sym.json")"
  else echo "  FAIL symbols"; fail=1; fi
}

run panic panic panic_site
run segv native crash_site
run hang hang hang_site
# The handler process must not outlive a clean run.
WBS_CRASH_DIR=$OUT/ok "$BIN/crashy$EXE" ok; echo "ok run: exit code $? (no report expected: $(ls "$OUT/ok" 2>/dev/null | wc -l | tr -d ' ') found)"
[ "$(ls "$OUT/ok" 2>/dev/null | wc -l | tr -d ' ')" = 0 ] || fail=1
rm -rf "$FAKE"
exit $fail
