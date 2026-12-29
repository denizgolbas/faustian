#!/usr/bin/env python3
"""The IME matrix's reference client (y78ybh, UI-S1.8): a GTK 3 text view, the input method's
own kind of client and many lines like the islands' boxes (Return there is a new line), in a
window of its own on the test's X server.

It prints {"xid": N} (its window) once shown. Then each Pause key it gets prints
{"text": "..."}, what the view holds after every key before it, and empties it: no input
method takes Pause, so with IBUS_ENABLE_SYNC_MODE=1 it comes after those keys. It ends when its
standard input closes. Standard library and PyGObject only.
"""

import json
import sys

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
from gi.repository import Gdk, GdkX11, GLib, Gtk  # noqa: E402,F401


def main():
    window = Gtk.Window(title="ime-reference")
    window.set_default_size(640, 80)
    view = Gtk.TextView()
    text = view.get_buffer()
    window.add(view)

    def key(_widget, event):
        if event.keyval != Gdk.KEY_Pause:
            return False
        held = text.get_text(text.get_start_iter(), text.get_end_iter(), True)
        print(json.dumps({"text": held}, ensure_ascii=False), flush=True)
        text.set_text("")
        return True

    # After the window's own handler, which gives the key to the view (and its input method)
    # first: only a key neither took reaches this one.
    window.connect_after("key-press-event", key)
    window.connect("destroy", Gtk.main_quit)
    window.show_all()
    view.grab_focus()
    print(json.dumps({"xid": window.get_window().get_xid()}), flush=True)
    GLib.io_add_watch(sys.stdin, GLib.IO_HUP | GLib.IO_IN, lambda *_: Gtk.main_quit())
    Gtk.main()


if __name__ == "__main__":
    main()
