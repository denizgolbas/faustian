#!/usr/bin/env bash
# Smoke test of an installed Faustian snap, for CI (.github/workflows/snap.yml). Install the snap
# first: sudo snap install --dangerous --classic ./faustian_*.snap
#
# Everything runs in a scratch folder: its own HOME (so ~/.faustian and ~/.config/Faustian are
# fresh), user data and extensions folders, and an Xvfb display. It checks the `faustian` CLI,
# that the workbench loads and the extension activates inside the snap (and knows it is a snap),
# that the hub starts with the user's environment rather than the snap's, `faustian status`, the
# MCP command's path, the cloudflared download, a quick tunnel (reported, not required: it
# depends on Cloudflare), and the CLI starting the editor itself. Then it closes everything.
#
# Usage: build/linux/snap-smoke.sh <scratch folder>
set -uo pipefail

S="${1:?scratch folder required}"
HERE="$(cd "$(dirname "$0")" && pwd)"
FAUSTIAN=/snap/bin/faustian
APP=/snap/faustian/current/usr/share/faustian
# Running processes show the revision's folder (/snap/faustian/x1/...), not the current link.
APP_RE='/snap/faustian/[^/]+/usr/share/faustian'
PORT=9223

rm -rf "$S"
mkdir -p "$S/home" "$S/ud/User" "$S/ext" "$S/shots"
export HOME="$S/home"
export NO_COLOR=1
echo '{"window.dialogStyle":"custom","security.workspace.trust.enabled":false,"workbench.startupEditor":"none","faustian.checkForUpdates":true}' > "$S/ud/User/settings.json"

failed=0
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; failed=1; }
warn() { echo "WARN $*"; }

started=()
# The processes this test started, and any Faustian process still running from the scratch HOME.
cleanup() {
  for pid in "${started[@]}"; do kill "$pid" 2>/dev/null; done
  sleep 2
  for pid in $(pgrep -f "$APP_RE/" || true); do
    if tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null | grep -qx "HOME=$S/home"; then kill "$pid" 2>/dev/null; fi
  done
}
trap cleanup EXIT

# The editor's main processes started from the scratch HOME (not its helpers, not the hub).
main_pids() {
  for pid in $(pgrep -f "$APP_RE/codium" || true); do
    tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null | grep -qx "HOME=$S/home" || continue
    tr '\0' ' ' < "/proc/$pid/cmdline" | grep -q -- '--type=\|hub.js\|faustian.js' && continue
    tr '\0' '\n' < "/proc/$pid/environ" | grep -qx 'ELECTRON_RUN_AS_NODE=1' && continue
    echo "$pid"
  done
}

window_gone() { [ -z "$(main_pids)" ]; }

wait_for() { # seconds, then a command; true once the command succeeds
  local until=$((SECONDS + $1)); shift
  while [ $SECONDS -lt $until ]; do "$@" && return 0; sleep 1; done
  return 1
}

echo "== snap"
snap info --verbose faustian 2>/dev/null | grep -E '^(name|version|confinement|installed):' || true
snap list faustian

echo "== the CLI with nothing running"
out="$("$FAUSTIAN" status 2>&1)"; code=$?
if [ "$code" = 3 ] && grep -q 'not running' <<<"$out"; then pass "faustian status without Faustian: exit 3 ($out)"; else fail "faustian status without Faustian: exit $code: $out"; fi
out="$("$FAUSTIAN" help 2>&1 | head -3)"
if [ -n "$out" ]; then pass "faustian help answers"; else fail "faustian help printed nothing"; fi

echo "== display"
Xvfb :99 -screen 0 1600x1000x24 > "$S/xvfb.log" 2>&1 &
started+=($!)
export DISPLAY=:99
sleep 2

echo "== the editor"
"$FAUSTIAN" --user-data-dir "$S/ud" --extensions-dir "$S/ext" --remote-debugging-port=$PORT --password-store=basic --disable-gpu > "$S/app.log" 2>&1 &
started+=($!)
if node "$HERE/snap-smoke-cdp.js" $PORT "$S/shots/workbench.png" 150; then pass "the workbench loaded with Faustian's status bar item"; else fail "the workbench did not load (see app.log)"; fi

LOG="$HOME/.faustian/faustian.log"
if wait_for 60 grep -q ' activated ' "$LOG"; then pass "the extension activated: $(grep ' activated ' "$LOG" | tail -1)"; else fail "the extension did not activate (no faustian.log line)"; fi
if wait_for 30 grep -q 'updates come from the Snap Store' "$LOG"; then pass "the extension knows it runs from the snap: the release notice is off"; else fail "the extension did not detect the snap"; fi

echo "== the hub"
if wait_for 60 test -S "$HOME/.faustian/remote/hub.sock"; then pass "the hub socket is up"; else fail "no hub socket"; fi
hub="$(pgrep -f 'extensions/faustian/remote/hub.js' | while read -r pid; do tr '\0' '\n' < "/proc/$pid/environ" 2>/dev/null | grep -qx "HOME=$S/home" && echo "$pid"; done | head -1)"
if [ -n "$hub" ]; then
  pass "the hub runs: pid $hub, $(readlink "/proc/$hub/exe")"
  env_hub="$(tr '\0' '\n' < "/proc/$hub/environ")"
  # Only the variables the snap could have changed are kept, for the artifacts.
  grep -E '^(SNAP[A-Z_]*|GTK_[A-Z_]+|GIO_MODULE_DIR|GSETTINGS_SCHEMA_DIR|GDK_[A-Z_]+|LOCPATH|LIBGL_DRIVERS_PATH|GBM_BACKENDS_PATH|LD_LIBRARY_PATH|XDG_[A-Z_]+|[A-Z_]+_VSCODE_SNAP_ORIG)=' <<<"$env_hub" > "$S/hub-env.log" || true
  leaked="$(grep -E '^(GTK_PATH|GTK_EXE_PREFIX|GTK_IM_MODULE_FILE|GIO_MODULE_DIR|GDK_PIXBUF_MODULE_FILE|GDK_PIXBUF_MODULEDIR|LOCPATH|LIBGL_DRIVERS_PATH|LD_LIBRARY_PATH)=.*/snap/' <<<"$env_hub" || true)"
  if [ -z "$leaked" ]; then pass "programs the extension starts get the user's environment, not the snap's"; else fail "the snap's environment reached the hub: $leaked"; fi
  if grep -q '_VSCODE_SNAP_ORIG=' <<<"$env_hub"; then warn "the hub still sees *_VSCODE_SNAP_ORIG variables"; fi
else
  fail "no hub process"
fi

echo "== faustian status"
out="$("$FAUSTIAN" status --json 2>&1)"; code=$?
echo "$out"
if [ "$code" = 0 ] && node -e 'const d=JSON.parse(process.argv[1]); process.exit(d.running && d.windows.length >= 1 ? 0 : 1)' "$out"; then pass "faustian status sees the window"; else fail "faustian status: exit $code"; fi
out="$("$FAUSTIAN" status 2>&1)"; echo "$out"
out="$("$FAUSTIAN" chats --json 2>&1)"; code=$?
if [ "$code" = 0 ]; then pass "faustian chats answers: $out"; else fail "faustian chats: exit $code: $out"; fi

echo "== the MCP command"
mcp="$HOME/.faustian/bin/faustian-mcp"
if wait_for 20 test -f "$mcp" && grep -q '/snap/faustian/current/' "$mcp"; then pass "faustian-mcp runs the snap through its current link"; else fail "faustian-mcp: $(cat "$mcp" 2>/dev/null | tail -1)"; fi

echo "== cloudflared (phone access through a tunnel)"
CF="$APP/resources/app/extensions/faustian/remote/methods/cloudflare.js"
bin="$(ELECTRON_RUN_AS_NODE=1 "$APP/codium" -e "require('$CF').install(() => {}).then((p) => console.log(p), (e) => { console.error(e.message); process.exit(1); })" 2>&1)"
if [ $? = 0 ] && [ -x "$bin" ]; then
  pass "cloudflared downloaded and checked: $bin ($("$bin" --version 2>&1 | head -1))"
  # A quick tunnel to a local page, as phone access starts one to the hub. Cloudflare decides
  # whether it comes up, so this is reported, not required.
  mkdir -p "$S/www" && echo faustian-smoke > "$S/www/index.html"
  (cd "$S/www" && python3 -m http.server 8765 --bind 127.0.0.1 > "$S/www.log" 2>&1) &
  started+=($!)
  # The tunnel keeps running while the page is fetched through it, then it is stopped.
  ELECTRON_RUN_AS_NODE=1 "$APP/codium" -e "
    require('$CF').tunnel('quick', { port: 8765, log: () => {}, update: (u) => { if (u.state === 'ready') { console.log(u.url); } } });
    setTimeout(() => process.exit(0), 240000);" > "$S/tunnel.log" 2>&1 &
  tunnel=$!
  started+=($tunnel)
  wait_for 120 grep -q 'trycloudflare.com' "$S/tunnel.log"
  url="$(grep -o 'https://[a-z0-9-]*\.trycloudflare\.com' "$S/tunnel.log" | head -1)"
  if [ -n "$url" ]; then
    body="$(curl -fsS --max-time 30 --retry 10 --retry-delay 5 --retry-all-errors "$url/" 2>&1 || true)"
    if [ "$body" = faustian-smoke ]; then pass "a quick tunnel reached the local page: $url"; else warn "a quick tunnel came up ($url) but the page did not answer through it: $body"; fi
  else
    warn "no quick tunnel: $(tail -3 "$S/tunnel.log")"
  fi
  kill "$tunnel" 2>/dev/null
  pkill -f "$S/home/.faustian/bin/cloudflared" 2>/dev/null
elif [ "$(curl -s https://api.github.com/rate_limit | node -e 'let s="";process.stdin.on("data",(d)=>s+=d).on("end",()=>{try{console.log(JSON.parse(s).rate.remaining)}catch{console.log("?")}})')" = 0 ]; then
  # cloudflared's release list comes from the API of the code host, which allows a shared runner
  # few requests an hour: an empty answer then is the runner's limit, not Faustian.
  warn "cloudflared not checked: the API rate limit for this runner is used up ($bin)"
else
  fail "cloudflared: $bin"
fi

echo "== closing the window"
for pid in $(main_pids); do kill "$pid"; done
if wait_for 30 window_gone; then pass "the window closed"; else fail "the window did not close"; fi
[ -n "$hub" ] && kill "$hub" 2>/dev/null
sleep 2

echo "== the CLI starting the editor"
out="$("$FAUSTIAN" chats --launch --json --launch-timeout 120 2>&1)"; code=$?
if [ "$code" = 0 ]; then pass "faustian chats --launch started Faustian and answered: $out"; else fail "faustian chats --launch: exit $code: $out"; fi
for pid in $(main_pids); do kill "$pid"; done
sleep 3

echo
if [ "$failed" = 0 ]; then echo "Snap smoke test passed"; else echo "Snap smoke test FAILED"; fi
exit "$failed"
