#!/usr/bin/env python3
"""The IME matrix's reference client (y78ybh, UI-S1.8): a GTK 3 text view, the input method's
own kind of client and many lines like the islands' boxes (Return there is a new line), in a
window of its own on the test's X server; and the clipboard's other end for the pasting cells.

It prints {"xid": N} (its window) once on the screen; each key it gets goes to standard error.
Then each Pause key it gets prints {"text": "...", "ibus": bool}, what the view holds after every
key before it and whether IBus had the Pause, and empties it: no input method takes Pause, so
with IBUS_ENABLE_SYNC_MODE=1 it comes after those keys. It ends when its standard input closes. Standard library and PyGObject only.

Each line on its standard input is an order, each answered by one line:
  {"keep": true}             a Pause no longer empties the view            -> {"keep": true}
  {"clear": true}            the view emptied                               -> {"clear": true}
  {"own": {...}}             the CLIPBOARD selection is this program's, with
                             "text", or "html" and "text", or "uris", or "image": true
                                                                            -> {"owned": [targets]}
  {"primary": "..."}         the PRIMARY selection holds this text          -> {"primary": true}
  {"await_owner": true}      answers at once, then once more when another program takes the
                             CLIPBOARD: {"owner_changed": true}, or false after 30 s
                                                                            -> {"waiting": true}
  {"read": true}             the CLIPBOARD's text and its targets           -> {"text": .., "targets": [..]}
"""

import json
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
gi.require_version("GdkPixbuf", "2.0")
from gi.repository import Gdk, GdkPixbuf, GdkX11, GLib, Gtk  # noqa: E402,F401

TEXT_TARGETS = ["UTF8_STRING", "text/plain;charset=utf-8", "text/plain", "STRING", "TEXT"]


def say(value):
    print(json.dumps(value, ensure_ascii=False), flush=True)


def main():
    window = Gtk.Window(title="ime-reference")
    window.set_default_size(640, 80)
    view = Gtk.TextView()
    text = view.get_buffer()
    window.add(view)
    state = {"keep": False, "own": {}, "waiting": None}
    clip = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    # The selection's owner: an invisible widget of its own, so the view's copy and paste are
    # the view's.
    owner = Gtk.Invisible()
    owner.realize()

    def key(_widget, event):
        if event.keyval != Gdk.KEY_Pause:
            return False
        held = text.get_text(text.get_start_iter(), text.get_end_iter(), True)
        # Whether IBus had the key (it hands its keys back marked IBUS_FORWARD_MASK): before it
        # has the window, a key comes without it, and a paste raced the Pause after it.
        say({"text": held, "ibus": bool(event.state & (1 << 25))})
        if not state["keep"]:
            text.set_text("")
        return True

    def give(_widget, data, _info, _time):
        target = data.get_target().name()
        own = state["own"]
        if target == "text/html" and "html" in own:
            data.set(data.get_target(), 8, own["html"].encode("utf-8"))
        elif target == "text/uri-list" and "uris" in own:
            data.set_uris(own["uris"])
        elif "text" in own:
            data.set_text(own["text"], -1)

    owner.connect("selection-get", give)

    def take(own):
        state["own"] = own
        if own.get("image"):
            # A picture made here, in memory: no file anywhere.
            picture = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, False, 8, 16, 16)
            picture.fill(0x3366CCFF)
            clip.set_image(picture)
            return ["image/png"]
        targets = ["text/html"] if "html" in own else []
        targets += ["text/uri-list"] if "uris" in own else []
        targets += TEXT_TARGETS if "text" in own else []
        Gtk.selection_clear_targets(owner, Gdk.SELECTION_CLIPBOARD)
        for t in targets:
            Gtk.selection_add_target(owner, Gdk.SELECTION_CLIPBOARD, Gdk.Atom.intern(t, False), 0)
        if not Gtk.selection_owner_set(owner, Gdk.SELECTION_CLIPBOARD, Gdk.CURRENT_TIME):
            return None
        return targets

    def changed(_clip, _event):
        source = state["waiting"]
        if source is None:
            return
        # This program taking it is no change of owner.
        if Gdk.selection_owner_get(Gdk.SELECTION_CLIPBOARD) == owner.get_window():
            return
        GLib.source_remove(source)
        state["waiting"] = None
        say({"owner_changed": True})

    clip.connect("owner-change", changed)

    def timed_out():
        state["waiting"] = None
        say({"owner_changed": False})
        return False

    def order(line):
        o = json.loads(line)
        if "keep" in o:
            state["keep"] = bool(o["keep"])
            say({"keep": state["keep"]})
        elif "clear" in o:
            text.set_text("")
            say({"clear": True})
        elif "own" in o:
            say({"owned": take(o["own"])})
        elif "primary" in o:
            Gtk.Clipboard.get(Gdk.SELECTION_PRIMARY).set_text(o["primary"], -1)
            say({"primary": True})
        elif "await_owner" in o:
            state["waiting"] = GLib.timeout_add_seconds(30, timed_out)
            say({"waiting": True})
        elif "read" in o:
            ok, atoms = clip.wait_for_targets()
            names = [a.name() for a in atoms] if ok and atoms else []
            say({"text": clip.wait_for_text(), "targets": names})
        else:
            say({"error": "unknown order"})

    def stdin(_source, condition):
        line = sys.stdin.readline() if condition & GLib.IO_IN else ""
        if not line:
            Gtk.main_quit()
            return False
        try:
            order(line)
        except Exception as e:  # noqa: BLE001 - any failure is the order's answer, not a hang
            say({"error": f"{type(e).__name__}: {e}"})
        return True

    # After the window's own handler, which gives the key to the view (and its input method)
    # first: only a key neither took reaches this one.
    window.connect_after("key-press-event", key)

    # Every key the window gets, before anyone takes it, on standard error: a cell whose answer
    # never comes shows there whether its keys came.
    def trace(_widget, event):
        name = Gdk.keyval_name(event.keyval)
        print(f"reference view: key {name}, state {int(event.state)}", file=sys.stderr, flush=True)
        return False

    window.connect("key-press-event", trace)

    # The window told once it is on the screen, so the focus given to it holds.
    def mapped(_widget, _event):
        if not state.get("shown"):
            state["shown"] = True
            say({"xid": window.get_window().get_xid()})
        return False

    window.connect("map-event", mapped)
    window.connect("destroy", Gtk.main_quit)
    window.show_all()
    view.grab_focus()
    GLib.io_add_watch(sys.stdin, GLib.IO_HUP | GLib.IO_IN, stdin)
    Gtk.main()


if __name__ == "__main__":
    main()
