#!/usr/bin/env python3
"""Linux: read the probe window's tree through AT-SPI (the API Orca uses), act on it the way a
screen reader does, and read the result back. Real key presses go through xdotool into the
Xvfb display (CI only; never on a desk machine).

usage: probe-linux.py <pid> <out-dir>   (run inside the session bus the app uses)
Writes <out-dir>/probe.jsonl; exit code 1 if any check fails.
"""
import json
import os
import subprocess
import sys
import time

import gi

gi.require_version("Atspi", "2.0")
from gi.repository import Atspi  # noqa: E402

pid = int(sys.argv[1])
out = sys.argv[2]
os.makedirs(out, exist_ok=True)
log = open(os.path.join(out, "probe.jsonl"), "w", encoding="utf-8")
failed = 0
checks_written = 0  # a run that writes fewer checks than CHECKS fails


def emit(**kw):
    global checks_written
    if kw.get("event") == "check":
        checks_written += 1
    log.write(json.dumps(kw, ensure_ascii=False) + "\n")
    log.flush()


def check(name, ok, detail):
    global failed
    if not ok:
        failed += 1
    emit(event="check", os="linux", name=name, ok=bool(ok), detail=str(detail))
    print(f"{name:<28} {'ok' if ok else 'FAIL'}  {detail}", flush=True)


EXPECTED = [
    ("heading", "heading", "Ekran okuyucu denemesi"),
    ("agent-list", "list", "Ajanlar"),
    ("agent-0", "list item", "Test onarımı"),
    ("agent-1", "list item", "Belge yazımı"),
    ("agent-2", "list item", "Kod incelemesi"),
    ("message", "entry", "Mesaj"),
    ("send", "push button", "Gönder"),
    ("status", "label", "Durum: hazır"),
    ("editor", "entry", "Editör: main.rs"),  # plus the multi-line state
    ("caret", "label", "Satır 1, sütun 1: fn main() {"),
]
CHECKS = len(EXPECTED) + 4  # + field echo, button press, two editor-line checks


def element_check(ident, ok, as_intended, detail):
    global failed
    if not ok:
        failed += 1
    emit(event="check", os="linux", name=f"element:{ident}", ok=bool(ok), element=True,
         as_intended=as_intended, detail=str(detail))
    print(f"{'element:' + ident:<28} {'ok' if ok else 'FAIL'}  {detail}", flush=True)


def find_app():
    desktop = Atspi.get_desktop(0)
    for i in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(i)
        if app is not None and app.get_process_id() == pid:
            return app
    return None


def walk(node, depth=0, out=None):
    out = [] if out is None else out
    for i in range(node.get_child_count()):
        c = node.get_child_at_index(i)
        if c is None:
            continue
        out.append((depth, c))
        if depth < 12:
            walk(c, depth + 1, out)
    return out


def acc_id(n):
    try:
        return n.get_accessible_id() or ""
    except Exception:  # older libatspi
        return ""


def by_id(app, ident):
    for _, n in walk(app):
        if acc_id(n) == ident:
            return n
    return None


# Interface methods are called through their interface class: on an Accessible, PyGObject
# resolves some names (get_text) to other interfaces' methods.
def text_of(n):
    if n is None or n.get_text_iface() is None:
        return None
    return Atspi.Text.get_text(n, 0, Atspi.Text.get_character_count(n))


def caret_line(n):
    off = Atspi.Text.get_caret_offset(n)
    r = Atspi.Text.get_string_at_offset(n, off, Atspi.TextGranularity.LINE)
    return off, r.content


def xdo(*args):
    return subprocess.run(["xdotool", *args], capture_output=True, text=True)


def wait_for(get, ok, seconds=5.0):
    """Read get() until ok(value) or the deadline, and return the last value read.

    A screen reader acts on what the app has answered, not after a fixed pause. Run 52364399714
    (ubuntu-24.04) typed "merhaba" 0.4 s after asking AT-SPI for the field's focus, and the field
    got only "a": GPUI had not handled the focus request yet, and the keys before it were lost.
    """
    deadline = time.time() + seconds
    value = get()
    while not ok(value) and time.time() < deadline:
        time.sleep(0.05)
        value = get()
    return value


def name_of(app, ident):
    n = by_id(app, ident)
    return n.get_name() if n is not None else ""


def has_focus(app, ident):
    n = by_id(app, ident)
    return n is not None and n.get_state_set().contains(Atspi.StateType.FOCUSED)


def focus(app, ident):
    """Give the window the X focus and the element AT-SPI's focus; True once it reports FOCUSED."""
    wins = xdo("search", "--pid", str(pid)).stdout.split()
    if wins:
        xdo("windowfocus", "--sync", wins[-1])
    n = by_id(app, ident)
    if n is not None:
        Atspi.Component.grab_focus(n)
    return wait_for(lambda: has_focus(app, ident), bool)


def guarded(name, f):
    """Run one interaction check; an exception inside it is that check failing, not a crash."""
    try:
        f()
    except Exception as e:  # report, don't hide
        check(name, False, f"error: {e!r}")


def main():
    global failed
    t0 = time.time()
    app = None
    while time.time() - t0 < 20 and app is None:
        app = find_app()
        if app is None:
            time.sleep(0.2)
    if app is None:
        check("app_on_bus", False, f"pid {pid} not on the AT-SPI bus")
        return
    emit(event="app", name=app.get_name(), toolkit=app.get_toolkit_name(), ms=int((time.time() - t0) * 1000))

    # The tree arrives on GPUI's next frame after the adapter activates.
    lst = None
    while time.time() - t0 < 25 and lst is None:
        lst = by_id(app, "agent-list")
        if lst is None:
            time.sleep(0.2)
    for depth, n in walk(app):
        t = None
        try:
            t = text_of(n)
        except Exception:
            pass
        emit(event="atspi_node", depth=depth, role=n.get_role_name(), name=n.get_name(),
             id=acc_id(n), text=t)

    # The ten elements under the window: exact AT-SPI role and exact name.
    for ident, role, name in EXPECTED:
        n = by_id(app, ident)
        got = (n.get_role_name(), n.get_name()) if n else None
        ok = got == (role, name)
        if ok and ident == "editor":
            ok = n.get_state_set().contains(Atspi.StateType.MULTI_LINE)
            got = (*got, "multi-line" if ok else "single-line")
        element_check(ident, ok, True, got)

    guarded("field_echo", lambda: field_echo(app))
    guarded("button_press", lambda: button_press(app))
    guarded("editor_line_keys", lambda: editor_line_keys(app))
    guarded("editor_line_set_caret", lambda: editor_line_set_caret(app))


def field_echo(app):
    # Text field: AT-SPI has no SetValue for text, and AccessKit exposes no EditableText, so a
    # reader types with real keys. Focus it through AT-SPI, wait until it is focused, then type
    # with xdotool and read until the text is there.
    if not focus(app, "message"):
        check("field_echo", False, "the field never reported FOCUSED after grab_focus")
        return
    xdo("type", "--delay", "40", "merhaba")
    v = wait_for(lambda: text_of(by_id(app, "message")), lambda v: v == "merhaba")
    check("field_echo", v == "merhaba", f"text={v!r}")


def button_press(app):
    # Button: AT-SPI Action interface (Orca's "activate").
    send = by_id(app, "send")
    has = send is not None and send.get_action_iface() is not None
    names = [Atspi.Action.get_action_name(send, i) for i in range(Atspi.Action.get_n_actions(send))] if has else []
    done = Atspi.Action.do_action(send, 0) if has else False
    status = wait_for(lambda: name_of(app, "status"), lambda v: v == "Gönderildi: merhaba")
    check("button_press", status == "Gönderildi: merhaba", f"actions={names} done={done} status={status!r}")


def editor_line_keys(app):
    # Editor: caret line through the Text interface, after real arrow keys and after a
    # set_caret_offset (what Orca does when it moves the caret itself).
    if not focus(app, "editor"):
        check("editor_line_keys", False, "the editor never reported FOCUSED after grab_focus")
        return
    ed = by_id(app, "editor")
    off, line = caret_line(ed)
    emit(event="caret_line_before", offset=off, line=line)
    xdo("key", "--delay", "60", "Down", "Down", "Right", "Right", "Right", "Right")
    caret = wait_for(lambda: name_of(app, "caret"), lambda v: v.startswith("Satır 3, sütun 5"))
    ed = by_id(app, "editor")
    off, line = caret_line(ed)
    check("editor_line_keys", "println!" in line and caret.startswith("Satır 3, sütun 5"),
          f"offset={off} line={line!r} caret_label={caret!r}")


def editor_line_set_caret(app):
    ed = by_id(app, "editor")
    Atspi.Text.set_caret_offset(ed, 14)  # line 2, column 3
    caret = wait_for(lambda: name_of(app, "caret"), lambda v: v.startswith("Satır 2, sütun 3"))
    ed = by_id(app, "editor")
    off, line = caret_line(ed)
    check("editor_line_set_caret", "let ad" in line and caret.startswith("Satır 2, sütun 3"),
          f"offset={off} line={line!r} caret_label={caret!r}")


try:
    main()
except Exception as e:  # report, don't hide
    failed += 1
    emit(event="error", msg=repr(e))
    print("error:", repr(e), flush=True)
if checks_written != CHECKS:
    failed += 1
    print(f"expected {CHECKS} checks, wrote {checks_written}", flush=True)
print("failed checks:", failed, flush=True)
sys.exit(1 if failed else 0)
