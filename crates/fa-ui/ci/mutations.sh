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
  's/^\s*"label" => d\.aria_label\(text\.to_string\(\)\),$//' $T --test a11y_lint
mutate "a toggle is drawn as a button" crates/fa-ui/src/gpui_ui/components.rs \
  's/"Switch" => R::Switch,/"Switch" => R::Button,/' $T --test a11y_lint
mutate "a tab is drawn as a group" crates/fa-ui/src/gpui_ui/components.rs \
  's/"Tab" => R::Tab,/"Tab" => R::Group,/' $T --test a11y_lint
mutate "an icon button announces its glyph, not its name" crates/fa-ui/src/gpui_ui/components.rs \
  's/let mut d = base\(component, id, name\.as_str\(\)\);/let mut d = base(component, id, "x");/' $T --test a11y_lint
mutate "the tree lint stops comparing roles" crates/fa-ui/src/gpui_ui/tree_lint.rs \
  's/if role != c\.gpui_role \{/if false \&\& role != c.gpui_role {/' $T --test a11y_lint
mutate "the tree lint stops checking static text delivery" crates/fa-ui/src/gpui_ui/tree_lint.rs \
  's/if non_empty\("label"\) \{/if false {/' $T --test a11y_lint
mutate "a component reports another role to the spec lint" crates/fa-ui/src/gpui_ui/components.rs \
  's/role: c\.role,/role: "link",/' $T --test a11y_lint
mutate "the GPUI theme init is pinned to warm dark" crates/fa-ui/src/gpui_ui/theme.rs \
  's/ThemeState::new\(ThemeChoice::System, sys\)/ThemeState::new(ThemeChoice::Fixed(faustian_tokens::ThemeId::DarkWarm), sys)/' $T --test a11y_lint
mutate "the test_id parser takes two parts" crates/fa-ui/src/a11y.rs \
  's/parts\.len\(\) < 3/parts.len() < 2/' $T --lib
mutate "a structural role with a test_id hides from the tree lint" crates/fa-ui/src/gpui_ui/tree_lint.rs \
  's/if STRUCTURAL\.contains\(&role\) && id\.is_none\(\) \{/if STRUCTURAL.contains(\&role) {/' $T --lib
mutate "a meter loses its numeric value" crates/fa-ui/src/gpui_ui/components.rs \
  's/^\s*\.aria_numeric_value\(self\.value\)$//' $T --test a11y_lint
mutate "scan_dir never reports a hit" crates/fa-ui/src/a11y.rs \
  's/if !hits\.is_empty\(\) \{/if false {/' $T --lib
mutate "the source scan stops seeing clicks" crates/fa-ui/src/a11y.rs \
  's/^    "\.on_click\(",$//' $T --lib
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
