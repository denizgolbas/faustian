#!/usr/bin/env python3
"""Drives headless mutter from outside, over the session D-Bus (python3-dbus, python3-gi).

  drive.py mutter <out-dir> <x> <y> <text>

One RemoteDesktop session with a ScreenCast of the monitor attached:
  1. <out-dir>/shot.png: one frame of the monitor, taken from mutter's PipeWire stream with
     gst-launch. This is what the compositor shows, so GPUI's drawing and not only WPE's frame.
  2. Pointer to (x, y) of the monitor, left click. The probe window is fullscreen, so that is
     (x, y) in the window too.
  3. A Shift press (types nothing; the first key from a new virtual keyboard was lost in local
     runs), then <text> as keysyms.
  4. <out-dir>/shot-after.png: another frame.
Prints what it did; exits non-zero when a step fails.
"""

import subprocess
import sys
import time

import dbus
import dbus.mainloop.glib
from gi.repository import GLib

RD = "org.gnome.Mutter.RemoteDesktop"
SC = "org.gnome.Mutter.ScreenCast"
BTN_LEFT = 0x110
SHIFT_L = 0xFFE1


def grab(node, path):
    # snapshot=true writes the first frame; a few buffers so the stream has settled.
    cmd = ["gst-launch-1.0", "-q", "pipewiresrc", f"path={node}", "num-buffers=3", "!",
           "videoconvert", "!", "pngenc", "snapshot=true", "!", "filesink", f"location={path}"]
    r = subprocess.run(cmd, timeout=30, capture_output=True, text=True)
    print(f"grab {path}: exit {r.returncode} {r.stderr.strip()[-300:]}")
    return r.returncode == 0


def mutter(out, x, y, text):
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    dc = dbus.Interface(bus.get_object("org.gnome.Mutter.DisplayConfig",
                                       "/org/gnome/Mutter/DisplayConfig"),
                        "org.gnome.Mutter.DisplayConfig")
    _serial, monitors, _logical, _props = dc.GetCurrentState()
    connector = str(monitors[0][0][0])
    rd = dbus.Interface(bus.get_object(RD, "/org/gnome/Mutter/RemoteDesktop"), RD)
    rd_obj = bus.get_object(RD, rd.CreateSession())
    rd_session = dbus.Interface(rd_obj, RD + ".Session")
    session_id = rd_obj.Get(RD + ".Session", "SessionId",
                            dbus_interface="org.freedesktop.DBus.Properties")
    sc = dbus.Interface(bus.get_object(SC, "/org/gnome/Mutter/ScreenCast"), SC)
    sc_session = dbus.Interface(
        bus.get_object(SC, sc.CreateSession({"remote-desktop-session-id": session_id})),
        SC + ".Session")
    stream = sc_session.RecordMonitor(connector, {})
    loop = GLib.MainLoop()
    node = {}

    def added(node_id):
        node["id"] = int(node_id)
        loop.quit()

    bus.add_signal_receiver(added, "PipeWireStreamAdded", SC + ".Stream", path=stream)
    rd_session.Start()
    GLib.timeout_add_seconds(15, loop.quit)
    loop.run()
    if "id" not in node:
        print("no PipeWire stream from mutter")
        return 1
    print(f"monitor {connector}, PipeWire node {node['id']}")
    ok = grab(node["id"], f"{out}/shot.png")

    # Relative motion: pushed far up-left the pointer sits at (0, 0), then (x, y) away. (Absolute
    # motion through the stream moved nothing in local runs.)
    rd_session.NotifyPointerMotionRelative(-10000.0, -10000.0)
    time.sleep(0.2)
    rd_session.NotifyPointerMotionRelative(float(x), float(y))
    time.sleep(0.3)
    rd_session.NotifyPointerButton(BTN_LEFT, True)
    time.sleep(0.05)
    rd_session.NotifyPointerButton(BTN_LEFT, False)
    time.sleep(0.5)
    rd_session.NotifyKeyboardKeysym(dbus.UInt32(SHIFT_L), True)
    rd_session.NotifyKeyboardKeysym(dbus.UInt32(SHIFT_L), False)
    time.sleep(0.3)
    for ch in text:
        sym = ord(ch) if ord(ch) < 0x100 else 0x01000000 | ord(ch)
        rd_session.NotifyKeyboardKeysym(dbus.UInt32(sym), True)
        rd_session.NotifyKeyboardKeysym(dbus.UInt32(sym), False)
        time.sleep(0.05)
    time.sleep(0.5)
    print(f"injected click at {x},{y} and {len(text)} keysyms")
    ok = grab(node["id"], f"{out}/shot-after.png") and ok
    rd_session.Stop()
    return 0 if ok else 1


def main():
    if len(sys.argv) == 6 and sys.argv[1] == "mutter":
        return mutter(sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5])
    print(__doc__)
    return 2


if __name__ == "__main__":
    sys.exit(main())
