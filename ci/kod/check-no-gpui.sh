#!/usr/bin/env bash
# plan/04-editor-core-deep.md §1: no GPUI below kod_display.
# For every core crate (every crates/kod_* except kod_display and kod_editor), the dependency
# tree with all features, on every target, over normal, build and dev edges, must contain no
# package whose name starts with `gpui` (gpui, gpui_platform, gpui_macros, …). The only
# exception is the vendored, GPUI-free `gpui_sum_tree` (crates/kod_sum_tree/vendor).
set -euo pipefail
cd "$(dirname "$0")/../.."

ui_crates=" kod_display kod_editor "
allowed='^gpui_sum_tree$'
fail=0
checked=0
for manifest in crates/kod_*/Cargo.toml; do
  crate=$(basename "$(dirname "$manifest")")
  case "$ui_crates" in *" $crate "*) continue ;; esac
  checked=$((checked + 1))
  if ! tree=$(cargo tree --locked -q -p "$crate" --all-features --target all -e normal,build,dev \
    --prefix none --format '{p}' 2>&1); then
    echo "ERROR $crate: cargo tree failed:"
    sed 's/^/        /' <<<"$tree"
    fail=1
    continue
  fi
  found=$(awk '{print $1}' <<<"$tree" | grep -E '^gpui' | grep -Ev "$allowed" | sort -u || true)
  if [ -z "$found" ]; then
    echo "ok    $crate: no gpui* package in its tree"
  else
    echo "FAIL  $crate depends on: $(tr '\n' ' ' <<<"$found")"
    for pkg in $found; do
      cargo tree --locked -q -p "$crate" --all-features --target all -e normal,build,dev -i "$pkg" \
        | sed 's/^/        /'
    done
    fail=1
  fi
done

if [ $checked -eq 0 ]; then
  echo "ERROR no core crates found"; exit 1
fi
echo "checked $checked core crates"
exit $fail
