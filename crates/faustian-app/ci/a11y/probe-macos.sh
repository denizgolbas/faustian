#!/usr/bin/env bash
# UI-1.28 (vzc23z), macOS: the app's GPUI skeleton (examples/skeleton_probe.rs) read back
# through NSAccessibility from inside its own process (`--self-probe`, a hidden window): the
# objects AccessKit's macOS adapter gives VoiceOver and every AX client, reached as an AX
# client's first request reaches them (which activates the tree). A read from another process
# (AXUIElement) needs the Accessibility permission, which CI runners do not have and which this
# script never asks for. macOS has no AX attribute for a live region, so how the lines are said
# as they change is not checked here (Linux and Windows check it; VoiceOver in the owner's
# session, spikes/vzc23z/SAHIP-OTURUMU.md).
# usage: probe-macos.sh <skeleton_probe binary> <out-dir> [--break live|band]
set -euo pipefail
bin="$1"; out="$2"; shift 2
mkdir -p "$out"
"$bin" --hidden --self-probe --exit-after-ms 30000 --dump-tree "$out/gpui-tree.json" "$@" \
  >"$out/app.jsonl" 2>"$out/app-stderr.txt" || true
python3 - "$out" <<'PY'
import json, os, sys
out = sys.argv[1]
lines = [json.loads(l) for l in open(os.path.join(out, "app.jsonl"), encoding="utf-8") if l.startswith("{")]
ax = [l for l in lines if l.get("event") == "ax"]
by_id = {n["id"]: n for n in ax if n.get("id")}
# AccessKit's macOS roles; a static text's words are its AXValue, the others' their AXTitle.
expected = [
    ("app.toolbar.top", "AXToolbar", "title", ["Üst çubuk"]),
    # AccessKit gives a heading the role "Heading", not AXHeading (S2 saw it too).
    ("app.label.title", "Heading", "title", ["Ödeme"]),
    ("app.label.status", "AXStaticText", "value", ["Bağlanıyor", "Bağlı değil"]),
    ("app.button.settings", "AXButton", "title", ["Ayarlar"]),
    ("app.label.hub-failure", "AXStaticText", "value", ["Hub'a ulaşılamadı.", "Hub'a yine ulaşılamadı."]),
]
failed = 0
log = open(os.path.join(out, "probe.jsonl"), "w", encoding="utf-8")
def check(name, ok, detail):
    global failed
    failed += 0 if ok else 1
    log.write(json.dumps({"event": "check", "os": "macos", "name": name, "ok": ok, "detail": detail}, ensure_ascii=False) + "\n")
    print(f"{name:<34} {'ok' if ok else 'FAIL'}  {detail}")
check("tree read in the process", any(l.get("event") == "self_probe_done" for l in lines), f"{len(ax)} nodes")
for ident, role, where, words in expected:
    n = by_id.get(ident)
    if n is None:
        check(f"node {ident}", False, "not in the tree")
        continue
    check(f"node {ident}", n["role"] == role and n.get(where) in words, f"{n} want {role}, {where} one of {words}")
sys.exit(1 if failed else 0)
PY
