#!/usr/bin/env bash
# The IME matrix on Linux (y78ybh; crates/faustian-app/tests/ime.rs): run inside
# `dbus-run-session -- xvfb-run`, so IBus, the GTK text view and the app share one session bus and
# one X server, and nothing of it outlives the run. Only on a CI runner (s1-ime.yml): it writes
# the runner's IBus and Mozc settings under its HOME. Usage: run-linux.sh OUT_DIR
set -euo pipefail
out=${1:?usage: run-linux.sh OUT_DIR}
mkdir -p "$out"
# Absolute: cargo runs the test in the crate's folder.
out=$(cd "$out" && pwd)
if [ "${CI:-}" != "true" ]; then
  echo "run-linux.sh: only on a CI runner (it changes the user's IBus and Mozc settings)" >&2
  exit 2
fi

# Mozc starts in its kana mode, as a Japanese user has it (it starts in direct input otherwise).
mkdir -p "$HOME/.config/mozc"
# Its engines are this file's too: without the block Mozc names no engine to IBus.
cat > "$HOME/.config/mozc/ibus_config.textproto" <<'CONF'
engines {
  name: "mozc-jp"
  longname: "Mozc"
  layout: "default"
  layout_variant: ""
  layout_option: ""
  rank: 80
}
active_on_launch: True
CONF

gsettings set org.freedesktop.ibus.general preload-engines \
  "['xkb:us::eng', 'xkb:tr::tur', 'xkb:tr:f:tur', 'mozc-jp', 'libpinyin', 'hangul']"
# The layout is the one setxkbmap sets (the test sets it after each engine).
gsettings set org.freedesktop.ibus.general use-system-keyboard-layout true
# Hangul starts in Hangul mode, not Latin (the key is newer than some ibus-hangul releases).
gsettings set org.freedesktop.ibus.engine.hangul initial-input-mode 'hangul' \
  || echo "ibus-hangul has no initial-input-mode: $(gsettings list-keys org.freedesktop.ibus.engine.hangul 2>&1 | tr '\n' ' ')"

ibus-daemon --daemonize --replace --xim
# IBus answers once it is up (a 30 s bound, the daemon's own start is a second or two).
timeout 30 bash -c 'until ibus address >/dev/null 2>&1 && ibus engine >/dev/null 2>&1; do sleep 0.2; done'
IBUS_ADDRESS=$(ibus address)
export IBUS_ADDRESS
ibus list-engine | tee "$out/engines.txt" | grep -E 'xkb:tr|mozc|libpinyin|hangul' || true
# Mozc's engines come from its component file, some releases by running the engine with --xml.
if ! grep -q 'mozc' "$out/engines.txt"; then
  echo "no Mozc engine; its component file and its --xml:"
  ls /usr/share/ibus/component/ | tr '\n' ' '; echo
  cat /usr/share/ibus/component/mozc.xml || true
  timeout 20 /usr/lib/ibus-mozc/ibus-engine-mozc --xml 2>&1 | head -40 || true
fi

# Every client of the session uses IBus, in key order (the Pause mark after the keys).
export GTK_IM_MODULE=ibus XMODIFIERS=@im=ibus QT_IM_MODULE=ibus IBUS_ENABLE_SYNC_MODE=1
export FAUSTIAN_TEST_MAY_ACTIVATE=1 FAUSTIAN_TEST_IME=1
export FAUSTIAN_IME_OUT="$out/matrix.json" FAUSTIAN_CLIP_OUT="$out/clip.json"
export FAUSTIAN_NESTED_OUT="$out/nested.json"
# GPUI's own text field alone in a window (the matrix's "gpui" place), built by s1-ime.yml.
export FAUSTIAN_IME_FIELD_BIN="${CARGO_TARGET_DIR:-$PWD/target}/debug/faustian-ime-field"
test -x "$FAUSTIAN_IME_FIELD_BIN" || { echo "no $FAUSTIAN_IME_FIELD_BIN"; exit 1; }
status=0
# One after the other: both drive the one X server's keyboard and clipboard.
cargo test --locked -p faustian-app --all-features --test ime -- --nocapture --exact --test-threads=1 \
  real_input_methods_type_into_both_islands_as_into_a_gtk_text_view \
  clip::the_clipboard_moves_text_in_and_out_of_both_islands_as_of_a_gtk_text_view \
  nested::the_composer_flat_and_nested_in_a_frame_as_v2_held_it \
  2>&1 | tee "$out/ime.txt" || status=$?
ibus exit || true
exit "$status"
