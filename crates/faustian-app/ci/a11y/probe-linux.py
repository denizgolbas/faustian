#!/usr/bin/env python3
"""UI-1.28 (vzc23z), Linux: the skeleton window's tree read through AT-SPI (what Orca reads):
the top bar's toolbar, the gear's button, the status line and the hub failure band, each by
its AccessKit id with its AT-SPI role and name; then how their lines are said as they change
(the adapter's `object:announcement` event: assertive for the band, polite for the status).

usage: probe-linux.py <pid> <out-dir>   (inside the session bus the window uses)
Writes <out-dir>/probe.jsonl; exits 1 when a check fails.
"""
import json
import os
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, GLib  # noqa: E402

pid = int(sys.argv[1])
out = sys.argv[2]
os.makedirs(out, exist_ok=True)
log = open(os.path.join(out, "probe.jsonl"), "w", encoding="utf-8")
failed = 0

# examples/skeleton_probe.rs: LINE and STATUS, before and after each change.
LINE = ["Hub'a ulaşılamadı.", "Hub'a yine ulaşılamadı."]
STATUS = ["Bağlanıyor", "Bağlı değil"]
EXPECTED = [
    ("app.toolbar.top", "tool bar", ["Üst çubuk"]),
    ("app.label.title", "heading", ["Ödeme"]),
    ("app.label.status", "label", STATUS),
    ("app.button.settings", "push button", ["Ayarlar"]),
    ("app.label.hub-failure", "label", LINE),
]
# AT-SPI's politeness (atspi-constants.h AtspiLive): 1 polite, 2 assertive.
POLITE, ASSERTIVE = 1, 2


def emit(**kw):
    log.write(json.dumps(kw, ensure_ascii=False) + "\n")
    log.flush()


def check(name, ok, detail):
    global failed
    if not ok:
        failed += 1
    emit(event="check", os="linux", name=name, ok=bool(ok), detail=str(detail))
    print(f"{name:<34} {'ok' if ok else 'FAIL'}  {detail}", flush=True)


def find_app():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app is not None and app.get_process_id() == pid:
            return app
    return None


def walk(node, depth=0, acc=None):
    acc = [] if acc is None else acc
    for i in range(node.get_child_count()):
        c = node.get_child_at_index(i)
        if c is None:
            continue
        acc.append(c)
        if depth < 12:
            walk(c, depth + 1, acc)
    return acc


def acc_id(n):
    try:
        return n.get_accessible_id()
    except Exception:  # noqa: BLE001
        return None


app = None
deadline = time.time() + 30
while time.time() < deadline:
    app = find_app()
    if app is not None and any(acc_id(n) == "app.toolbar.top" for n in walk(app)):
        break
    time.sleep(0.3)
check("app on the AT-SPI bus", app is not None, f"pid {pid}")
if app is None:
    sys.exit(1)

nodes = walk(app)
for n in nodes:
    emit(event="node", id=acc_id(n), role=n.get_role_name(), name=n.get_name())
by_id = {acc_id(n): n for n in nodes if acc_id(n)}
for ident, role, names in EXPECTED:
    n = by_id.get(ident)
    if n is None:
        check(f"node {ident}", False, "not in the tree")
        continue
    got = (n.get_role_name(), n.get_name())
    check(f"node {ident}", got[0] == role and got[1] in names, f"{got} want ({role!r}, one of {names})")

# How the lines are said as they change: the window changes them every few seconds.
heard = []


def on_event(event):
    try:
        text = event.any_data if isinstance(event.any_data, str) else str(event.any_data)
    except Exception:  # noqa: BLE001
        text = None
    rec = {"type": event.type, "id": acc_id(event.source), "text": text, "detail1": event.detail1}
    heard.append(rec)
    emit(event="heard", **rec)


listener = Atspi.EventListener.new(on_event)
listener.register("object:announcement")
loop = GLib.MainLoop()


def done():
    want = {"app.label.hub-failure": ASSERTIVE, "app.label.status": POLITE}
    if all(any(h["id"] == i and h["detail1"] == p for h in heard) for i, p in want.items()):
        loop.quit()
        return False
    return True


GLib.timeout_add(200, done)
GLib.timeout_add_seconds(20, loop.quit)
loop.run()
listener.deregister("object:announcement")

for ident, politeness, texts in [
    ("app.label.hub-failure", ASSERTIVE, LINE),
    ("app.label.status", POLITE, STATUS),
]:
    said = [h for h in heard if h["id"] == ident]
    ok = any(h["detail1"] == politeness and h["text"] in texts for h in said)
    check(f"said {ident}", ok, f"want politeness {politeness}, heard {said}")

emit(event="summary", failed=failed)
sys.exit(1 if failed else 0)
