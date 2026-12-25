#!/usr/bin/env bash
# Planted cases for deny-all.sh / deny_policy.py: each must be red (an ::error line, no Python
# traceback), the clean ones green. Needs Python 3.11+ (tomllib); no network, no cargo-deny.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
fail=0
expect() { # name, 0 (green) or 1 (red), then the command
  local name=$1 want=$2; shift 2
  "$@" >/tmp/deny-guard.out 2>&1; local rc=$?
  local trace=0; grep -q Traceback /tmp/deny-guard.out && trace=1
  if { [ "$want" = 0 ] && [ $rc = 0 ] && [ $trace = 0 ]; } || { [ "$want" = 1 ] && [ $rc != 0 ] && [ $trace = 0 ] && grep -q '::error' /tmp/deny-guard.out; }; then
    echo "ok   $name"
  else
    echo "FAIL $name (rc $rc)"; cat /tmp/deny-guard.out; fail=1
  fi
}
make_repo() { # fresh repo with the real scripts and root deny.toml
  d=$(mktemp -d); mkdir -p "$d/.github/scripts"
  cp "$here/deny-all.sh" "$here/deny_policy.py" "$d/.github/scripts/"; cp "$root/deny.toml" "$d/deny.toml"
  git -C "$d" init -q; git -C "$d" config user.email t@example.com; git -C "$d" config user.name t
}
plant() { # dir, then "deny" (copy of the root file) or a file to use as deny.toml, or nothing
  mkdir -p "$d/$1/src"
  printf '%s\n[package]\nname="x"\nversion="0.1.0"\nedition="2021"\n%s\n' "${WS_TOP:-}" "${WS_TABLE-[workspace]}" >"$d/$1/Cargo.toml"
  echo '' >"$d/$1/src/lib.rs"
  case "${2:-}" in deny) cp "$d/deny.toml" "$d/$1/deny.toml" ;; "") ;; *) cp "$2" "$d/$1/deny.toml" ;; esac
  git -C "$d" add -A
}
run() { (cd "$d" && DENY_GUARDS_ONLY=1 .github/scripts/deny-all.sh); }

# A small local policy as a base; each case below is this text with one change.
base() { # extra lines for [licenses], [graph], and the licence list
  cat <<TOML
[graph]
all-features = true
${GRAPH_EXTRA:-}
[licenses]
version = 2
confidence-threshold = ${CONF:-0.93}
${LIC_EXTRA:-}
allow = [ "MIT", ${ALLOW_EXTRA:-} "Apache-2.0" ]
[licenses.private]
ignore = false
${TAIL:-}
[bans]
multiple-versions = "allow"
wildcards = "deny"
allow-wildcard-paths = true
${BANS_EXTRA:-}
[sources]
unknown-registry = "deny"
unknown-git = "deny"
allow-registry = ["https://github.com/rust-lang/crates.io-index"]
[advisories]
version = 2
yanked = "${YANKED:-deny}"
TOML
}
case_file() { f=$(mktemp); base >"$f"; echo "$f"; }

make_repo; plant crates/x/fuzz;                              expect "nested workspace without deny.toml is red" 1 run
make_repo; plant crates/x deny; plant crates/x/fuzz;         expect "nested workspace next to a clean parent is red" 1 run
make_repo; plant crates/x deny; plant crates/x/fuzz deny;    expect "nested workspace with deny.toml is green" 0 run
make_repo; plant crates/x "$(case_file)";                    expect "a plain local policy is green" 0 run
make_repo; plant crates/x "$(TAIL='[[licenses.exceptions]]
crate = "webpki-roots"
allow = ["CDLA-Permissive-2.0"]' case_file)"; expect "plan/13 exception as a table is green" 0 run
make_repo; plant crates/x/fuzz "$(LIC_EXTRA='exceptions = [ { allow = ["NCSA"], crate = "libfuzzer-sys" } ]' case_file)"
expect "NCSA for libfuzzer-sys in a fuzz workspace is green" 0 run
make_repo; plant crates/x "$(LIC_EXTRA='exceptions = [ { allow = ["NCSA"], crate = "libfuzzer-sys" } ]' case_file)"
expect "NCSA for libfuzzer-sys outside a fuzz workspace is red" 1 run

# How a workspace is spelled must not hide it from the guard.
make_repo; WS_TABLE='[ workspace ]' plant crates/x/fuzz;     expect "'[ workspace ]' without deny.toml is red" 1 run
make_repo; WS_TABLE='' WS_TOP='workspace = {}' plant crates/x/fuzz; expect "'workspace = {}' without deny.toml is red" 1 run
make_repo; WS_TABLE='[workspace.package]' plant crates/x/fuzz; expect "'[workspace.package]' without deny.toml is red" 1 run
make_repo; WS_TABLE='[ workspace ]' plant crates/x/fuzz "$(case_file)"; expect "'[ workspace ]' with a clean deny.toml is green" 0 run
make_repo; WS_TABLE='[workspace' plant crates/x/fuzz;        expect "a Cargo.toml that does not parse is red" 1 run
make_repo; WS_TABLE='' plant crates/x;                       expect "a plain package (no workspace key) needs no deny.toml" 0 run

# The five bypasses of a hand-written parser, and more.
make_repo; plant crates/x "$(ALLOW_EXTRA="'GPL-3.0-only'," case_file)";  expect "single-quoted GPL in allow is red" 1 run
make_repo; plant crates/x "$(TAIL='[[licenses.clarify]]
crate = "dep-gpl"
expression = "MIT"
license-files = []' case_file)";                                          expect "licenses.clarify is red" 1 run
make_repo; plant crates/x "$(GRAPH_EXTRA='exclude = ["dep-gpl"]' case_file)"; expect "graph.exclude is red" 1 run
make_repo; plant crates/x "$(LIC_EXTRA='exceptions = [ { allow = ["GPL-3.0-only"], crate = "dep-gpl" } ]' case_file)"
expect "inline exception for a GPL crate is red" 1 run
make_repo; f=$(mktemp); sed -e 's/^\[licenses\]$/[ licenses ]/' -e 's/^allow = /"allow" = /' -e 's/"Apache-2.0" \]/"Apache-2.0", "GPL-3.0-only" ]/' "$(case_file)" >"$f"; plant crates/x "$f"
expect "[ licenses ] with a quoted allow key and GPL is red" 1 run
make_repo; plant crates/x "$(ALLOW_EXTRA='"GPL-3.0-only",' case_file)";  expect "GPL in allow is red" 1 run
make_repo; plant crates/x "$(LIC_EXTRA='exceptions = [ { allow = ["GPL-3.0-only"], crate = "evil" } ]' case_file)"
expect "an undecided exception is red" 1 run
make_repo; plant crates/x "$(BANS_EXTRA='skip = ["dep-gpl"]' case_file)"; expect "bans.skip is red" 1 run
make_repo; plant crates/x "$(BANS_EXTRA='foo = 1' case_file)";            expect "an unknown key is red" 1 run
make_repo; plant crates/x "$(TAIL='[output]
feature-depth = 1' case_file)";                                           expect "an unknown section is red" 1 run
make_repo; plant crates/x "$(CONF=0.5 case_file)";                        expect "a lower confidence threshold is red" 1 run
make_repo; plant crates/x "$(YANKED=warn case_file)";                     expect "yanked = warn is red" 1 run
exit "$fail"
