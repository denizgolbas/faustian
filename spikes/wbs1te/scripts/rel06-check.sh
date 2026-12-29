#!/usr/bin/env bash
# REL-0.6 check: panic, segfault and hang are each captured, sent to a local fake Sentry endpoint,
# and what *arrived* there is scrubbed and symbolicates.
# Usage: rel06-check.sh <dir with crashy, wbs-fake-sentry and wbs-dumpcheck> <out dir>
# Runs on macOS, Linux and Windows (Git Bash). Nothing here opens a window, and nothing reads or
# writes the real home folder: every run gets a made-up one under <out dir>.
#
# Per kind:
#   green  crashy fails from inside the made-up home, with a made-up login name, token and
#          account on its stack and in its message. `crashy send` posts the report to
#          wbs-fake-sentry, and wbs-dumpcheck checks the envelope as received: right kind, none
#          of the four secrets (UTF-8 or UTF-16), and the marker function's name in the stack,
#          read from the *scrubbed* minidump through the module's debug id.
#   red    the same with scrubbing off (WBS_TEST_NO_SCRUB=1, a switch only crashy has). Each
#          secret must now be found in what arrived. A secret that never reaches an unscrubbed
#          report would make the green check prove nothing about it, so that is a failure too.
set -uo pipefail
BIN=$1; OUT=$2
EXE=; case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) EXE=.exe ;; esac
rm -rf "$OUT"; mkdir -p "$OUT"
# The made-up home folder, login name, token and account. None may reach the endpoint.
MARK=home-zz9test
USERV=zz9usr-test
TOKEN=ghp_abcdefghijklmnopqrstuvwxyz0123456789
ACCOUNT=zz9acct@example.invalid
SECRETS=("$MARK" "$USERV" "$TOKEN" "$ACCOUNT")
FAKE=$OUT/$MARK; mkdir -p "$FAKE/bin"
cp "$BIN/crashy$EXE" "$FAKE/bin/"
# Windows: a panic's backtrace is symbolicated in process, from the PDB. Without the PDB beside
# the copied exe its frames have no names (seen on windows-2025 and windows-11-arm). Minidumps
# do not need this: they are symbolicated by debug id from $BIN.
[ -f "$BIN/crashy.pdb" ] && cp "$BIN/crashy.pdb" "$FAKE/bin/"
FAKE_NATIVE=$FAKE; command -v cygpath >/dev/null && FAKE_NATIVE=$(cygpath -w "$FAKE")
CRASHY=$FAKE/bin/crashy$EXE
fail=0

wait_report() { for _ in $(seq 150); do ls "$1"/*/report.json >/dev/null 2>&1 && return 0; sleep 0.2; done; return 1; }

# crashy with the made-up home and login name. Extra VAR=value words go first.
crashy() { env HOME="$FAKE_NATIVE" USERPROFILE="$FAKE_NATIVE" USER="$USERV" USERNAME="$USERV" "$@"; }

# Capture one report into $1 (extra env in $3…), then send it; the envelope lands in $1-recv.
capture_and_send() {
  local dir=$1 mode=$2; shift 2
  crashy WBS_CRASH_DIR="$dir" "$@" "$CRASHY" "$mode" >"$dir.log" 2>&1
  echo "  $mode: exit code $?"
  wait_report "$dir" || { echo "  no report in $dir"; return 1; }
  "$BIN/wbs-fake-sentry$EXE" "$dir-recv" -- "$CRASHY" send "$dir" "{dsn}" >"$dir-send.log" 2>&1 \
    || { echo "  sending failed:"; cat "$dir-send.log"; return 1; }
  [ "$(cat "$dir-recv/received")" = 1 ] || { echo "  expected 1 envelope:"; cat "$dir-send.log"; return 1; }
}

# The checker's own output (summaries, failure messages, the start of a backtrace) is printed in
# the CI log, so it must not carry a secret either.
output_clean() {
  local f i ok=0
  for f in "$@"; do
    [ -f "$f" ] || continue
    for i in "${!SECRETS[@]}"; do
      grep -qF -- "${SECRETS[$i]}" "$f" && { echo "  FAIL output: $(basename "$f") holds secret #$((i + 1))"; ok=1; }
    done
  done
  return $ok
}

run() { # mode, expected kind, marker symbol
  local mode=$1 kind=$2 sym=$3 args=()
  for s in "${SECRETS[@]}"; do args+=(--forbid "$s"); done
  echo "$mode"
  # green: scrubbed, received, symbolicated by debug id.
  local dir=$OUT/$mode
  if capture_and_send "$dir" "$mode" \
    && "$BIN/wbs-dumpcheck$EXE" "$dir-recv/envelope-1.bin" --expect "$kind" "${args[@]}" \
         --symbol "$sym" --symbols-from "$BIN/crashy$EXE" >"$OUT/$mode.json" 2>"$OUT/$mode.err"; then
    echo "  PASS green $(cat "$OUT/$mode.json")"
  else echo "  FAIL green $(cat "$OUT/$mode.err" 2>/dev/null)"; fail=1; fi
  output_clean "$OUT/$mode.json" "$OUT/$mode.err" || fail=1
  # red: scrubbing off, so every secret must be seen.
  dir=$OUT/$mode-red
  if capture_and_send "$dir" "$mode" WBS_TEST_NO_SCRUB=1; then
    local i seen=0
    : >"$dir-check.log"
    for i in "${!SECRETS[@]}"; do
      if "$BIN/wbs-dumpcheck$EXE" "$dir-recv/envelope-1.bin" --forbid "${SECRETS[$i]}" >"$dir-check.one" 2>&1; then
        echo "  FAIL red: secret #$((i + 1)) never reached the unscrubbed $mode report"; fail=1
      elif grep -q "forbidden text" "$dir-check.one"; then seen=$((seen + 1))
      else echo "  FAIL red: the check broke: $(cat "$dir-check.one")"; fail=1; fi
      cat "$dir-check.one" >>"$dir-check.log"; rm -f "$dir-check.one"
    done
    output_clean "$dir-check.log" || fail=1
    echo "  red: unscrubbed, the check sees $seen/${#SECRETS[@]} secrets (1 home name, 2 login name, 3 token, 4 account)"
  else echo "  FAIL red: no unscrubbed report"; fail=1; fi
}

run panic panic panic_site
run segv native crash_site
run hang hang hang_site
# A clean run leaves no report, sends nothing, and the handler process does not outlive it.
WBS_CRASH_DIR=$OUT/ok "$BIN/crashy$EXE" ok; echo "ok run: exit code $? (no report expected: $(ls "$OUT/ok" 2>/dev/null | wc -l | tr -d ' ') found)"
[ "$(ls "$OUT/ok" 2>/dev/null | wc -l | tr -d ' ')" = 0 ] || fail=1
"$BIN/wbs-fake-sentry$EXE" "$OUT/ok-recv" -- "$BIN/crashy$EXE" send "$OUT/ok" "{dsn}" >"$OUT/ok-send.log" 2>&1 || fail=1
echo "ok run: $(tail -1 "$OUT/ok-send.log")"
[ "$(cat "$OUT/ok-recv/received" 2>/dev/null)" = 0 ] || fail=1
rm -rf "$FAKE"
[ $fail = 0 ] && echo "REL-0.6 check: all passed" || echo "REL-0.6 check: FAILED"
exit $fail
