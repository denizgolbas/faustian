"use strict";
// v2's shell page (media/shell/shell.js and its areas) was written for a VS Code web view: it
// calls acquireVsCodeApi() once, posts {type, …} and listens for window "message" events. This
// runs it on bridge v1 (/bridge.js, window.faustianBridge), kind "shell"
// (schema/island-bridge.json):
//
//   page → host                      bridge v1
//   {type:"ready"}                   nothing: the bridge's sys.ready says it
//   {type:"openChat", chat}          shell.openChat {chat}
//   {type:"newChat"}                 shell.newChat {}
//   anything else                    shell.pageMsg {page: "v2", msg: <the message as it is>}
//                                    (areaMsg, panelMsg, area, timing, …; the host reads type)
//
//   host → page
//   shell.state {page: "v2", data}   {type: "state", …data}
//   shell.pageMsg {page: "v2", msg}  msg as it is ({type: "areaMsg", area, msg}, …)
//   shell.pageMsg {page: <other>, msg}  a "faustian-page" event on window, detail {page, msg}:
//                                    for this app's own scripts on the page (focus-start.js
//                                    listens for page "focus")
//
// The agents area lays a chat over its middle column (`#root .ajan .slot`); here the chat is a
// native island, so its place is sent to the host whenever it may have moved:
// shell.pageMsg {page: "layout", msg: {slot: {x, y, w, h} | null, slots: [{x, y, w, h} | null,
// …] | null}} (CSS px of this page; `slot` null when no chat is shown there or the new agent
// dialog or a question (`.st-scrim`) covers it, with chats in panes the one at work's; `slots`, chats in panes
// (`areaData.panes`): each one's place in their order, null for one not shown, null otherwise).
//
// Messages posted before sys.init arrived wait and go out in order.
//
// Whatever the page's CSP stops (a style attribute, a script from elsewhere) is a fault of the
// page: each report goes to the host as a `sys.log` warning ("csp: <directive>", where it came
// from), which the window writes as `page_log`.
(() => {
  const B = window.faustianBridge;
  const path = (u) => String(u || "").replace(/^[a-z][a-z0-9+.-]*:\/\/[^/]*/i, "").slice(0, 300);
  document.addEventListener("securitypolicyviolation", (e) => {
    B.send("sys.log", {
      level: "warn",
      msg: `csp: ${e.effectiveDirective}`,
      data: { directive: e.effectiveDirective, source: path(e.sourceFile), line: e.lineNumber || 0,
        blocked: path(e.blockedURI), sample: String(e.sample || "").slice(0, 120) },
    });
  });
})();
(() => {
  const B = window.faustianBridge;
  let live = false;
  let state;
  let shown = null;
  const waiting = [];
  const deliver = (data) => window.dispatchEvent(new MessageEvent("message", { data, origin: location.origin }));
  const post = (m) => {
    if (!m || typeof m.type !== "string") return;
    if (m.type === "ready") return;
    if (m.type === "openChat") B.send("shell.openChat", { chat: String(m.chat || "") });
    else if (m.type === "newChat") B.send("shell.newChat", {});
    else B.send("shell.pageMsg", { page: "v2", msg: m });
  };
  const api = Object.freeze({
    postMessage(m) {
      if (live) post(m);
      else waiting.push(m);
    },
    getState: () => state,
    setState(s) {
      state = s;
      return s;
    },
  });
  // For the app's own page scripts (rowmenu.js, firstrun.js): post as v2 does without taking
  // the API, the id of the chat drawn under a name, the accounts drawn, and what this computer
  // still lacks to run an agent (the shell pane's `setup`, from `accounts.list`).
  Object.defineProperty(window, "faustianShell", {
    value: Object.freeze({
      post: (m) => api.postMessage(m),
      chatId(name) {
        const c = drawn && Array.isArray(drawn.chats) ? drawn.chats.find((x) => x.name === name) : null;
        return c ? c.id : null;
      },
      accounts: () => (drawn && Array.isArray(drawn.accounts) ? drawn.accounts : []),
      setup: () => (drawn && Array.isArray(drawn.setup) ? drawn.setup : []),
      // The projects agents made, told until opened or closed (the shell pane's `made`).
      made: () => (drawn && Array.isArray(drawn.made) ? drawn.made : []),
    }),
  });
  let taken = false;
  window.acquireVsCodeApi = () => {
    if (taken) throw new Error("acquireVsCodeApi may only be called once");
    taken = true;
    return api;
  };

  // Where the chat goes: the agents area's middle column, while a chat is shown in it.
  let drawn = null;
  const placeOf = (slot) => {
    if (!slot) return null;
    const r = slot.getBoundingClientRect();
    if (r.width < 1 || r.height < 1) return null;
    return { x: Math.round(r.left), y: Math.round(r.top), w: Math.round(r.width), h: Math.round(r.height) };
  };
  const slotNow = () => {
    if (!drawn || drawn.area !== "ajanlar" || !drawn.areaData || !drawn.areaData.chat) return null;
    if (document.body.classList.contains("na-open")) return null;
    // v2's question (`FaustianStates.confirm`, rowmenu's rename): the chat would lie over it.
    if (document.querySelector("body > .st-scrim")) return null;
    return placeOf(document.querySelector("#root .ajan.fa-panes .fa-focus > .slot") || document.querySelector("#root .ajan .slot"));
  };
  // Chats in panes: each one's place in their order (`data-pane`), null for one not shown; or none.
  const slotsNow = () => {
    const n = drawn && drawn.areaData && drawn.areaData.panes && Array.isArray(drawn.areaData.panes.chats) ? drawn.areaData.panes.chats.length : 0;
    if (n < 2 || !slotNow() || !document.querySelector("#root .ajan.fa-panes")) return null;
    const all = new Array(n).fill(null);
    for (const s of document.querySelectorAll("#root .ajan.fa-panes .fa-pn-grid .slot[data-pane]")) {
      const i = Number(s.dataset.pane);
      if (i >= 0 && i < n) all[i] = placeOf(s);
    }
    return all.some(Boolean) ? all : null;
  };
  // A place is read once the page is laid out for its viewport as it is now. macOS 15's WebKit
  // and Windows' WebView2 lay a resized page out with the old viewport height (vh) until their
  // next frame, and macOS 15 a page never shown until it is laid out again (the driver does so
  // for its hidden window): a place read then is where the chat was, not where it goes. `fresh`
  // says so by an element as high and wide as the viewport (100vh × 100vw) against innerHeight ×
  // innerWidth. Not yet: looked at again on the next frame (a hidden page has none: on a timer),
  // and at once when anything else comes to the page (`tell` again: a hidden page's timers may
  // wait until then); after half a second at that viewport size told as it is, said on the page's
  // console and counted in the element's `data-late`.
  const view = document.createElement("div");
  view.className = "fa-viewport";
  view.setAttribute("aria-hidden", "true");
  view.style.cssText =
    "position:fixed;left:0;top:0;width:100vw;height:100vh;visibility:hidden;pointer-events:none;z-index:-1";
  const fresh = () => {
    if (!view.isConnected) document.body.appendChild(view);
    const r = view.getBoundingClientRect();
    return Math.abs(r.height - innerHeight) <= 1 && Math.abs(r.width - innerWidth) <= 1;
  };
  const STALE_MS = 500;
  // `soon`: a look is set for the next task; `since`: when the place began to wait at the
  // viewport size `at` (0: it does not); `turn`: the look that counts (an older one, waiting for
  // a frame, ends there).
  let soon = false;
  let since = 0;
  let at = "";
  let turn = 0;
  let late = 0;
  const look = (t) => {
    if (t !== turn) return;
    if (!live) {
      since = 0;
      return;
    }
    if (!fresh()) {
      if (performance.now() - since < STALE_MS) {
        let again = false;
        const next = () => {
          if (again) return;
          again = true;
          look(t);
        };
        if (document.visibilityState === "visible") requestAnimationFrame(next);
        setTimeout(next, 50);
        return;
      }
      view.dataset.late = String(++late);
      console.warn(`layout: not laid out for the viewport (${document.visibilityState}); the place told as it is`);
    }
    since = 0;
    const slot = slotNow();
    const slots = slotsNow();
    const key = JSON.stringify([slot, slots]);
    if (key === shown) return;
    shown = key;
    B.send("shell.pageMsg", { page: "layout", msg: { slot, slots } });
  };
  const tell = () => {
    if (soon) return;
    soon = true;
    const size = `${innerWidth}x${innerHeight}`;
    if (!since || size !== at) {
      since = performance.now();
      at = size;
    }
    const t = ++turn;
    // After the page drew (v2 draws on the state, then lays out); timers run on a hidden page too.
    setTimeout(() => {
      soon = false;
      look(t);
    }, 0);
  };
  window.addEventListener("resize", tell);
  document.addEventListener("visibilitychange", tell);
  new MutationObserver(tell).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["class"] });

  // A changed file's row in the right panel shows the card of the file's last change in the chat
  // (fa-shell-pane, #435), not the file in an editor, and a subagent's row (`.fa-sub`, its
  // `openSub`) its box: their tips say so, in the page's language (v2 puts "Kodda aç" on a file's,
  // and draws the rows anew with each state).
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const fileTip = tr ? "Son düzenlemesine git" : "Go to its last change";
  const subTip = tr ? "Sohbetteki kutusuna git" : "Go to its box in the chat";
  new MutationObserver(() => {
    for (const f of document.querySelectorAll("#root .ctxp .file")) {
      const tip = f.classList.contains("fa-sub") ? subTip : fileTip;
      if (f.title !== tip) f.title = tip;
    }
  }).observe(document.body, { subtree: true, childList: true });

  B.on("shell.state", (env) => {
    if (!env.b || env.b.page !== "v2" || !env.b.data) return;
    drawn = env.b.data;
    // No chat shown: the right panel has nothing (app.css).
    document.documentElement.classList.toggle("fa-nochat", !(drawn.areaData && drawn.areaData.chat));
    // One signed-in account or none: no other account to hand a chat over to (app.css).
    const signed = (Array.isArray(drawn.accounts) ? drawn.accounts : []).filter((a) => a && a.signedIn !== false);
    document.documentElement.classList.toggle("fa-one-account", signed.length < 2);
    deliver({ ...env.b.data, type: "state" });
    tell();
    // For the app's own page scripts: v2 does not draw again what a state left unchanged.
    window.dispatchEvent(new CustomEvent("faustian-state"));
  });
  B.on("shell.pageMsg", (env) => {
    if (!env.b || typeof env.b.page !== "string") return;
    if (env.b.page === "v2") {
      if (env.b.msg) deliver(env.b.msg);
    } else if (env.b.page !== "layout") {
      window.dispatchEvent(new CustomEvent("faustian-page", { detail: { page: env.b.page, msg: env.b.msg } }));
    }
  });
  // Hello at once (the host takes nothing of the page before it: the focus script's first
  // report comes next), but its answer is taken only once every script of the page has run
  // (DOMContentLoaded): v2's scripts after this one (shell.js, clip.js, the agents area) and
  // the app's own listen for messages and events from their first run, and the page's scripts
  // are classic ones (index.html), run in order as the page is read, DOMContentLoaded after
  // the last. The host sends the page nothing else before its sys.ready, which comes after
  // the answer is taken. Taken at once, the answer and then the first state could come
  // between two of them (WebView2 runs the host's script while the page waits for its next
  // file) and go to no one, as on the chat page (fa-chat-pane's chat-compat.js).
  const loaded = new Promise((done) => {
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", () => done(), { once: true });
    else done();
  });
  Promise.all([B.hello({ kind: "shell", page: "faustian-app-shell-0.1.0", caps: [] }), loaded]).then(
    () => {
      live = true;
      for (const m of waiting.splice(0)) post(m);
      // After the first frame; a hidden page gets no frames, so it says ready on the next task.
      let said = false;
      const ready = () => {
        if (said) return;
        said = true;
        B.ready();
      };
      if (document.visibilityState === "hidden") setTimeout(ready, 0);
      else {
        document.addEventListener("visibilitychange", () => setTimeout(ready, 0), { once: true });
        requestAnimationFrame(ready);
      }
      tell();
    },
    (e) => console.error(`sys.hello failed: ${e && e.message}`),
  );
})();
