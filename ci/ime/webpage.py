#!/usr/bin/env python3
"""v2's chat page in WebKitGTK, flat or nested in a frame (y78ybh, UI-S1.8; plan/03 §4.6): the
measure of what nesting does to the IME and clipboard cells, in the app's engine on Linux.

    webpage.py flat|nested V2_DIR

V2_DIR is v2's files as the app has them (crates/faustian-app/assets/v2): the chat's markup,
its strings, styles and scripts and v2's shim, as v2's shell put them in a chat's frame
(shell/areas/ajanlar.js, openFrame). "flat": that document is the window's own (an origin of
its own, https://flat.test). "nested": the window's document holds it in a frame with
sandbox="allow-scripts" and srcdoc, as v2 did: an opaque origin, below another document. No
host answers the chat's messages. A test page only: the app never loads it.

It prints {"xid": N} (its window) once on the screen, and {"structure": {...}} once the chat's
document runs: whether it is below another (window.top !== window) and its origin. Each key the
window gets goes to standard error. It ends when its standard input closes. Each line on its
standard input is an order, each answered by one line, in the chat's document (the frame's when
nested):
  {"eval": "js"}             the body of a function, run      -> {"value": v} or {"error": ".."}
  {"wait": "js", "ms": N}    run until its value is truthy    -> {"value": v} or {"timeout": true}
  {"focus": true}            the chat's box given the focus   -> {"focus": true|false}
"""

import json
import os
import sys
import time

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("GdkX11", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gdk, GdkX11, GLib, Gtk, WebKit2  # noqa: E402,F401

# As the app's chat island has them (crates/faustian-app/src/chat.rs, V2), in v2's order.
CSS = ["shared/tokens.css", "steps.css", "chat.css", "shell/chat-skin.css"]
JS = ["md.js", "steps.js", "chat.js", "shell/chat-skin.js", "shell/chat-clip.js"]
# The app's own script for its pages on Linux (src/focus.rs): Ctrl+Z and Ctrl+Y, which WebKitGTK
# binds to nothing (v00xf5). The page stands for the app's composer, not v2's.
EDIT_KEYS = "../edit-keys.js"

# v2's shim for a chat's frame (ajanlar.js, openFrame): its strings, its agent, and the host's
# API as messages to the page above.
SHIM = """window.STR = %s;
window.AGENT = {};
window.acquireVsCodeApi = () => ({ postMessage: (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*'), getState: () => null, setState: () => {} });"""

# The test's side in the chat's document: the orders run here, their answers and the document's
# structure go up to the window's own document.
GLUE = """(function () {
  const out = (m) => window.parent.postMessage({ __imeOut: m }, '*');
  const box = document.getElementById('input');
  window.addEventListener('message', (e) => {
    const d = e.data;
    if (!d || typeof d !== 'object') return;
    if (d.__rpc) {
      let r;
      try { const v = Function(d.__rpc.js)(); r = { id: d.__rpc.id, ok: JSON.stringify(v === undefined ? null : v) }; }
      catch (err) { r = { id: d.__rpc.id, err: String(err) }; }
      out(r);
    } else if (d.__focus) {
      box.focus();
      out({ id: d.__focus, ok: JSON.stringify(document.activeElement === box) });
    }
  });
  box.focus();
  out({ structure: { below_another: window.top !== window, origin: String(self.origin), box: !!box } });
})();"""

# The window's own document: the answers passed on to this program.
TOP = """window.addEventListener('message', (e) => {
  const d = e.data;
  if (d && typeof d === 'object' && d.__imeOut) window.webkit.messageHandlers.out.postMessage(JSON.stringify(d.__imeOut));
});
const chat = () => { const f = document.getElementById('chat'); return f ? f.contentWindow : window; };
window.__rpc = (id, js) => chat().postMessage({ __rpc: { id, js } }, '*');
window.__focusBox = (id) => { const f = document.getElementById('chat'); if (f) f.focus(); chat().postMessage({ __focus: id }, '*'); };"""


def say(value):
    print(json.dumps(value, ensure_ascii=False), flush=True)


def script(text):
    # A script's text in a document: no "</script" ends it early.
    return "<script>" + text.replace("</script", "<\\/script") + "</script>"


def chat_doc(v2, top):
    def read(name):
        with open(os.path.join(v2, name), encoding="utf-8") as f:
            return f.read()

    strings = json.loads(read("strings.json"))
    strings = strings.get("tr", strings)
    css = "\n".join(read(c) for c in CSS).replace("</style", "<\\/style")
    shim = SHIM % json.dumps(strings, ensure_ascii=False).replace("<", "\\u003c")
    return (
        '<!DOCTYPE html><html lang="tr"><head><meta charset="utf-8">'
        + (script(top) if top else "")
        + "<style>" + css + "</style></head><body>"
        + '<div id="log"></div><div id="dock"><div id="queue"></div><div id="composer">'
        + '<textarea id="input" rows="1"></textarea><div id="bar"></div></div></div>'
        + '<div id="menu" hidden></div>'
        + script(shim)
        + "".join(script(read(j)) for j in JS)
        + script(read(EDIT_KEYS))
        + script(GLUE)
        + "</body></html>"
    )


def page(mode, v2):
    if mode == "flat":
        return chat_doc(v2, TOP)
    doc = json.dumps(chat_doc(v2, None)).replace("</", "<\\/")
    make = (
        "const f = document.createElement('iframe'); f.id = 'chat';"
        " f.setAttribute('sandbox', 'allow-scripts'); f.title = 'Sohbet';"
        " f.style.cssText = 'border:0;width:100%;height:100%;display:block';"
        " f.srcdoc = " + doc + "; document.body.append(f);"
    )
    return (
        '<!DOCTYPE html><html><head><meta charset="utf-8">' + script(TOP)
        + "<style>html,body{margin:0;height:100%}</style></head><body>"
        + script(make) + "</body></html>"
    )


def main():
    mode, v2 = sys.argv[1], sys.argv[2]
    if mode not in ("flat", "nested"):
        sys.exit("webpage.py flat|nested V2_DIR")
    window = Gtk.Window(title=f"ime-webpage-{mode}")
    window.set_default_size(640, 240)
    content = WebKit2.UserContentManager()
    content.register_script_message_handler("out")
    view = WebKit2.WebView.new_with_user_content_manager(content)
    window.add(view)
    state = {"next": 0, "asked": None}

    def run_top(js):
        if hasattr(view, "evaluate_javascript"):
            view.evaluate_javascript(js, -1, None, None, None, None, None)
        else:
            view.run_javascript(js, None, None, None)

    def ask(kind, js=None, deadline=None):
        state["next"] += 1
        state["asked"] = {"id": state["next"], "kind": kind, "js": js, "deadline": deadline}
        if kind == "focus":
            run_top(f"window.__focusBox({state['next']})")
        else:
            run_top(f"window.__rpc({state['next']}, {json.dumps(js)})")

    def again():
        a = state["asked"]
        if a is not None:
            ask("wait", a["js"], a["deadline"])
        return False

    def answered(_content, result):
        m = json.loads(result.get_js_value().to_string())
        if "structure" in m:
            say(m)
            return
        a = state["asked"]
        if a is None or m.get("id") != a["id"]:
            return
        if "err" in m:
            state["asked"] = None
            say({"error": m["err"]})
            return
        value = json.loads(m["ok"])
        if a["kind"] == "focus":
            state["asked"] = None
            say({"focus": value})
        elif a["kind"] == "eval" or value:
            state["asked"] = None
            say({"value": value})
        elif time.monotonic() > a["deadline"]:
            state["asked"] = None
            say({"timeout": True})
        else:
            # Looked at again shortly: the page's state, not a fixed wait for it.
            GLib.timeout_add(20, again)

    content.connect("script-message-received::out", answered)

    def order(line):
        o = json.loads(line)
        if "eval" in o:
            ask("eval", o["eval"])
        elif "wait" in o:
            ask("wait", o["wait"], time.monotonic() + o.get("ms", 30000) / 1000)
        elif "focus" in o:
            ask("focus")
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

    def trace(_widget, event):
        name = Gdk.keyval_name(event.keyval)
        print(f"web page {mode}: key {name}, state {int(event.state)}", file=sys.stderr, flush=True)
        return False

    window.connect("key-press-event", trace)

    def mapped(_widget, _event):
        if not state.get("shown"):
            state["shown"] = True
            say({"xid": window.get_window().get_xid()})
        return False

    window.connect("map-event", mapped)
    window.connect("destroy", Gtk.main_quit)
    view.load_html(page(mode, v2), "https://flat.test/")
    window.show_all()
    view.grab_focus()
    GLib.io_add_watch(sys.stdin, GLib.IO_HUP | GLib.IO_IN, stdin)
    Gtk.main()


if __name__ == "__main__":
    main()
