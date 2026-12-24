#!/usr/bin/env bash
# cargo-deny for every Cargo workspace outside the root one (the root is checked by crates.yml).
#   - a stand-alone workspace under crates/ (its Cargo.toml has [workspace]) MUST have a deny.toml
#     next to it, and passes cargo-deny with it. A missing file fails: no product crate may sit
#     outside the licence check (plan/13, 24 Dec decision on fuzz workspaces).
#   - a spike workspace under spikes/ without its own deny.toml is checked against the root
#     deny.toml for information only; its findings are printed, not failed.
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
fail=0
summary=${GITHUB_STEP_SUMMARY:-/dev/null}
{ echo "### cargo-deny, stand-alone workspaces"; echo; echo "| workspace | result |"; echo "|---|---|"; } >>"$summary"

for manifest in crates/*/Cargo.toml; do
  grep -q '^\[workspace\]' "$manifest" || continue
  dir=$(dirname "$manifest")
  if [ ! -f "$dir/deny.toml" ]; then
    echo "::error file=$manifest::stand-alone workspace without deny.toml (copy deny.toml from the repo root)"
    echo "| $dir | **FAILED: no deny.toml** |" >>"$summary"
    fail=1
    continue
  fi
  echo "== $dir"
  if cargo deny --manifest-path "$manifest" --locked check licenses bans sources advisories; then
    echo "| $dir | ok |" >>"$summary"
  else
    echo "| $dir | **FAILED** |" >>"$summary"
    fail=1
  fi
done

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
