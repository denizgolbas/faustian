#!/usr/bin/env bash
# plan/13 (D-G, 25 Aralık 2026): "Tuş tablosu veri olarak tutulur, tek satırı değiştirmek kod
# değişikliği istemez." This shows it with the binary as built: a copy of keys/klavye.json in
# which one row is changed (Ctrl+J, `chat.new`, is no longer reserved) is given to the same
# binary with --keys-file, and the focus test must pass against it in the x11-bare session.
# The test computes what it expects from the table it was started with, so with this file
# "mod+J in the island" must stay in the page, where with klavye.json it runs chat.new.
#
#   row-change.sh <binary> <out-dir>
set -u
bin=$1; out=$2
here=$(dirname "$(realpath "$0")")
mkdir -p "$out"; out=$(realpath "$out")
table="$out/klavye-ctrl-j-free.json"

# The one row, and the table's name so the report says which table ran.
sed -e 's|"name": "klavye"|"name": "klavye-ctrl-j-free"|' \
    -e '/"action": "chat.new"/s|"island": true|"island": false|' \
    "$here/../keys/klavye.json" >"$table"
if cmp -s "$table" "$here/../keys/klavye.json" || [ "$(diff "$table" "$here/../keys/klavye.json" | grep -c '^<')" != 2 ]; then
  echo "FAIL the copy does not differ from klavye.json in exactly two lines"; exit 1
fi

"$here/sessions.sh" "$bin" "$out/run" "$table" x11-bare
code=$?
log="$out/run/x11-bare/run.jsonl"
fail=0
check() { if "$@"; then echo "PASS $name"; else echo "FAIL $name"; fail=1; fi; }
name="the focus test passes with the changed table";            check [ "$code" = 0 ]
name="the report names the changed table";                      check grep -q '"keys":"klavye-ctrl-j-free"' "$out/run/x11-bare/focus.json"
# The reserved list the page was told (the `keys` event) no longer has ctrl-j; ctrl-k is still there.
reserved=$(grep '"event":"keys"' "$log" | grep -o '"reserved":\[[^]]*\]')
name="ctrl-j is not in the reserved list the page was given";   check [ -n "$reserved" ] && ! grep -q '"ctrl-j"' <<<"$reserved"
name="ctrl-k still is";                                         check grep -q '"ctrl-k"' <<<"$reserved"
# Pressed in the island, Ctrl+J reached the page's own handler and ran nothing.
name="Ctrl+J pressed in the island stayed in the page";         check grep -q '"t":"probe.key","b":{"chord":"ctrl-j"' "$log"
name="no chat.new ran";                                         check sh -c "! grep -q '\"id\":\"chat.new\"' '$log'"
exit "$fail"
