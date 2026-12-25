#!/usr/bin/env bash
# A check that cannot fail proves nothing: plant one fault at a time in the source and require
# the matching check to go red. First the clean tree must be green, so a red is the fault's.
# Each mutation is a perl one-liner on one file; the file is restored from a copy afterwards.
set -uo pipefail
cd "$(dirname "$0")/../../.."
ROOT=$(pwd)
bad=0

cleanup() { [ -n "${ORIG:-}" ] && [ -f "$ORIG" ] && mv -f "$ORIG" "$TARGET"; }
trap cleanup EXIT

# mutate <name> <file> <perl -pe expression> <command that must then fail...>
mutate() {
  local name=$1; TARGET=$ROOT/$2; local expr=$3; shift 3
  ORIG=$TARGET.mutation-orig
  cp "$TARGET" "$ORIG"
  perl -i -pe "$expr" "$TARGET"
  if cmp -s "$TARGET" "$ORIG"; then
    echo "NOT APPLIED  $name (the mutation matched nothing; fix this script)"; bad=$((bad + 1)); cleanup; return
  fi
  if "$@" >/tmp/fa-ui-mutation.log 2>&1; then
    echo "STAYED GREEN $name"; bad=$((bad + 1)); tail -5 /tmp/fa-ui-mutation.log
  else
    echo "red ok       $name"
  fi
  cleanup
}

echo "== clean tree first"
cargo test --locked -p fa-ui -p faustian-tokens -p xtask >/tmp/fa-ui-clean.log 2>&1 || { echo "the clean tree is red; mutation results would mean nothing"; tail -30 /tmp/fa-ui-clean.log; exit 1; }
node design/tools/tokens.mjs --check >/dev/null || { echo "generated files are stale"; exit 1; }
echo "clean: green"

T="cargo test --locked -p fa-ui"
mutate "component loses its accessible name (tree lint)" crates/fa-ui/src/gpui_ui/components.rs \
  's/^\s*\.aria_label\(name\.as_str\(\)\.to_string\(\)\)$//' $T --test a11y_lint
mutate "a blank name is accepted" crates/fa-ui/src/a11y.rs \
  's/if name\.trim\(\)\.is_empty\(\)/if false/' $T --lib
mutate "lint stops asking for names" crates/fa-ui/src/a11y.rs \
  's/if c\.name != "none" &&/if false \&\& c.name != "none" \&\&/' $T --lib
mutate "lint stops asking for test_ids" crates/fa-ui/src/a11y.rs \
  's/let tid = match &s\.test_id \{/let tid = match \&Some("a.b.c".to_string()) {/' $T --lib
mutate "theme change forgets to redraw" crates/fa-ui/src/gpui_ui/theme.rs \
  's/^\s*cx\.refresh_windows\(\);$//' $T --test theme_switch
mutate "theme state always reports a change" crates/fa-ui/src/theme.rs \
  's/\(next != std::mem::replace\(&mut self\.current, next\)\)\.then_some\(next\)/Some(next)/' $T --lib
mutate "a text table loses a placeholder" crates/fa-ui/src/i18n.rs \
  's/en: "\{count\} items selected"/en: "items selected"/' $T --lib
mutate "pseudo-language stops expanding" crates/fa-ui/src/i18n.rs \
  's/\(letters \* 2\)\.div_ceil\(5\)/0/' $T --lib

# token pipeline: a contrast pair under its minimum, with the generated files regenerated so that
# only the contrast check can be what goes red
mutate "a token color loses its contrast" design/tokens/tokens.json \
  's/"tx-1": "#ededf1"/"tx-1": "#1a1a1e"/' bash -c 'node design/tools/tokens.mjs >/dev/null && cargo run --locked -q -p xtask -- tokens --check'
node design/tools/tokens.mjs >/dev/null  # the restored source and its generated files agree again
mutate "a generated token file is edited by hand" crates/faustian-tokens/src/generated.rs \
  's/0x1d, 0x0b, 0x04/0x1d, 0x0b, 0x05/' cargo run --locked -q -p xtask -- tokens --check

if [ "$bad" -ne 0 ]; then echo "$bad mutation(s) did not turn a check red"; exit 1; fi
echo "all mutations turned a check red"
