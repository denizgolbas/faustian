#!/usr/bin/env bash
# Planted cases for deny-all.sh: each must be red, the clean tree must be green. No network.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
fail=0
expect() { # name, expected rc (0 or nonzero), then the command
  local name=$1 want=$2; shift 2; case "$want" in 1) want=1 ;; esac
  "$@" >/tmp/deny-guard.out 2>&1; local rc=$?
  if { [ "$want" = 0 ] && [ $rc = 0 ] && ! grep -q Traceback /tmp/deny-guard.out; } || { [ "$want" != 0 ] && [ $rc != 0 ] && grep -q '::error' /tmp/deny-guard.out && ! grep -q Traceback /tmp/deny-guard.out; }; then echo "ok   $name"; else echo "FAIL $name (rc $rc)"; cat /tmp/deny-guard.out; fail=1; fi
}
make_repo() { # fresh repo with the real script and root deny.toml
  d=$(mktemp -d); mkdir -p "$d/.github/scripts"
  cp "$here/deny-all.sh" "$here/deny_policy.py" "$d/.github/scripts/"; cp "$root/deny.toml" "$d/deny.toml"
  git -C "$d" init -q; git -C "$d" config user.email t@example.com; git -C "$d" config user.name t
}
plant() { # dir, with or without deny.toml
  mkdir -p "$d/$1/src"; printf '[package]\nname="x"\nversion="0.1.0"\nedition="2021"\n[workspace]\n' >"$d/$1/Cargo.toml"
  echo '' >"$d/$1/src/lib.rs"; [ "${2:-}" = deny ] && cp "$d/deny.toml" "$d/$1/deny.toml"; git -C "$d" add -A
}
run() { (cd "$d" && DENY_GUARDS_ONLY=1 .github/scripts/deny-all.sh); }

make_repo; plant crates/x/fuzz;                      expect "nested workspace without deny.toml is red" 1 run
make_repo; plant crates/x deny; plant crates/x/fuzz; expect "nested workspace next to a clean parent is red" 1 run
make_repo; plant crates/x deny; plant crates/x/fuzz deny; expect "nested workspace with deny.toml is green" 0 run
make_repo; plant crates/x deny; sed -i.bak 's/^allow = \[/allow = [\n    "GPL-3.0-only",/' "$d/crates/x/deny.toml"; git -C "$d" add -A
expect "local allow-list with a licence the root lacks is red" 1 run
make_repo; plant crates/x deny; printf '\n[[licenses.exceptions]]\ncrate = "evil"\nallow = ["GPL-3.0-only"]\n' >>"$d/crates/x/deny.toml"; git -C "$d" add -A
expect "undecided exception is red" 1 run
make_repo; plant crates/x deny; printf '\n[[licenses.exceptions]]\ncrate = "libfuzzer-sys"\nallow = ["NCSA"]\n' >>"$d/crates/x/deny.toml"; git -C "$d" add -A
expect "plan/13 exception is green" 0 run
exit "$fail"
