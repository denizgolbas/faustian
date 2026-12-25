#!/usr/bin/env bash
# Licence guards for every stand-alone Cargo workspace under crates/, and cargo-deny for the nested
# ones. The root workspace and crates/<name> are run by cargo-deny in ci-pr-fast.
#   - a stand-alone workspace under crates/ at any depth (its Cargo.toml has [workspace], e.g.
#     crates/x and crates/x/fuzz) MUST have a deny.toml next to it that is not looser than the root
#     one (deny_policy.py), and passes cargo-deny with it. A missing file fails: no product crate may sit
#     outside the licence check (plan/13, 24 Dec decision on fuzz workspaces).
#   - a spike workspace under spikes/ without its own deny.toml is checked against the root
#     deny.toml for information only; its findings are printed, not failed.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
# DENY_GUARDS_ONLY=1: run the file and allow-list guards only (no cargo-deny, no network).
fail=0
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
{ echo "### cargo-deny, stand-alone workspaces"; echo; echo "| workspace | result |"; echo "|---|---|"; } >>"$summary"

# Every Cargo.toml under crates/, at any depth, that starts a workspace (crates/x, crates/x/fuzz, ...).
# Decided by parsing the TOML (deny_policy.py), not by grepping a header: `[ workspace ]` and
# `workspace = {}` count too, and a Cargo.toml that does not parse is an error. Works in bash 3.2.
standalone=""
manifests=$(git ls-files 'crates/**/Cargo.toml' 'crates/*/Cargo.toml' | sort -u)
if [ -n "$manifests" ]; then
  # shellcheck disable=SC2086
  standalone=$(python3 "$(dirname "$0")/deny_policy.py" workspaces $manifests) || fail=1
fi

# Guards first (no network): a deny.toml must exist and must not be looser than the root one.
while IFS= read -r manifest; do [ -n "$manifest" ] || continue
  dir=$(dirname "$manifest")
  if [ ! -f "$dir/deny.toml" ]; then
    echo "::error file=$manifest::stand-alone workspace without deny.toml (copy deny.toml from the repo root)"
    echo "| $dir | **FAILED: no deny.toml** |" >>"$summary"
    fail=1
  elif ! python3 "$(dirname "$0")/deny_policy.py" deny.toml "$dir/deny.toml"; then
    echo "::error file=$dir/deny.toml::allows a licence the root deny.toml does not (see plan/13)"
    echo "| $dir | **FAILED: looser than the root deny.toml** |" >>"$summary"
    fail=1
  fi
done <<< "$standalone"
[ -z "${DENY_GUARDS_ONLY:-}" ] || exit "$fail"

while IFS= read -r manifest; do [ -n "$manifest" ] || continue
  dir=$(dirname "$manifest")
  [ -f "$dir/deny.toml" ] || continue
  # crates/<name> is run by ci-pr-fast (root workspace and every crates/*/deny.toml); only the
  # deeper ones, such as crates/<name>/fuzz, are run here. The guards above cover all depths.
  if [[ "$dir" =~ ^crates/[^/]+$ ]]; then
    echo "| $dir | guards ok; cargo-deny runs in ci-pr-fast |" >>"$summary"
    continue
  fi
  echo "== $dir"
  if cargo deny --manifest-path "$manifest" --locked check licenses bans sources advisories; then
    echo "| $dir | ok |" >>"$summary"
  else
    echo "| $dir | **FAILED** |" >>"$summary"
    fail=1
  fi
done <<< "$standalone"

while IFS= read -r lock; do
  dir=$(dirname "$lock")
  case "$dir" in */vendor/*|*/target/*) continue ;; esac
  [ -f "$dir/deny.toml" ] && continue
  [ -f "$dir/Cargo.toml" ] || continue
  echo "== $dir (spike, root deny.toml, information only)"
  if cargo deny --manifest-path "$dir/Cargo.toml" --config deny.toml --locked check licenses bans sources; then
    echo "| $dir (spike, root policy) | ok |" >>"$summary"
  else
    echo "::warning file=$dir/Cargo.toml::spike workspace fails the root licence policy (information only)"
    echo "| $dir (spike, root policy) | not ok, information only |" >>"$summary"
  fi
done < <(git ls-files 'spikes/**/Cargo.lock')

exit "$fail"
