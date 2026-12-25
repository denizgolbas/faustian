"use strict";
// v2's chat page (media/chat.js) was written for a VS Code web view: it calls acquireVsCodeApi()
// once, posts {type, …} and listens for window "message" events. This shim runs it on bridge v1
// (/bridge.js, window.faustianBridge) and turns each message into its schema row
// (schema/island-bridge.json):
//
//   page → host                      bridge v1
//   {type:"send", text}              chat.send {text, attachments: [], mode: "queue"}
//   {type:"cancel"}                  chat.cancel {}
//   {type:"earlier", before, n}      chat.fetchEarlier request {before, count}; the reply comes
//                                    back to the page as {type:"earlier", ok, items}
//   {type:"rendered" | "view" | "decide" | "unqueue" | "steerQueued" | "showSubagent"
//         | "handover" | "restart" | "mcpRefresh"}  the row of the same name
//   {type:"option", id, value}       chat.option {key: id, value}
//   {type:"autoApprove"}             chat.autoApprove {on}, the opposite of what the page shows
//   {type:"ready"}                   nothing: the bridge's sys.ready says it
//   anything else                    dropped (logged once per type)
//
//   host → page: chat.update, chat.insert, chat.draft arrive as {type: "update" | "insert" |
//   "draft", …body}.
//
// Freezing: on sys.visibility {freezing} the half-typed message goes out as sys.stateSave
// {data: {draft}} (the island manager destroys the web view once it came, fa-islands
// IslandManager::saved). The next page's sys.init.state brings it back as {type: "draft"}.
//
// Messages posted before sys.init arrived wait and go out in order.
//
// Style attributes: the island CSP has no 'unsafe-inline', so the `style="…"` v2's markup
// strings carry (the account dot's colour, a menu mark's) would not apply. Each one is set
// again through the CSSOM (`el.style.cssText`), which the CSP does not govern; the page's
// stylesheets and scripts stay 'self' only.
(() => {
  const restyled = new WeakMap();
  const restyle = (el) => {
    const text = el.getAttribute("style");
    if (text === null || restyled.get(el) === text) return;
    el.style.cssText = text;
    // Setting cssText rewrites the attribute; that change is ours, not a new style.
    restyled.set(el, el.getAttribute("style"));
  };
  const walk = (node) => {
    if (node.nodeType !== 1) return;
    if (node.hasAttribute("style")) restyle(node);
    for (const el of node.querySelectorAll("[style]")) restyle(el);
  };
  new MutationObserver((records) => {
    for (const r of records) {
      if (r.type === "attributes") restyle(r.target);
      else for (const n of r.addedNodes) walk(n);
    }
  }).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ["style"] });
  walk(document.documentElement);
})();
(() => {
  const B = window.faustianBridge;
  let state;
  let live = false;
  let autoApprove = false;
  const waiting = [];
  const dropped = new Set();
  const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, Number.isInteger(n) ? n : hi));
  const deliver = (data) => window.dispatchEvent(new MessageEvent("message", { data, origin: location.origin }));
  const same = {
    rendered: (m) => ({ items: m.items, drawn: m.drawn, ms: m.ms }),
    view: (m) => ({ anchor: String(m.anchor || ""), offset: Number(m.offset) || 0 }),
    decide: (m) => ({ item: String(m.item), option: String(m.option) }),
    unqueue: (m) => ({ index: m.index }),
    steerQueued: (m) => ({ index: m.index }),
    showSubagent: (m) => ({ item: String(m.item) }),
    handover: (m) => (m.account ? { account: String(m.account) } : {}),
    restart: () => ({}),
    mcpRefresh: () => ({}),
  };
  const post = (m) => {
    if (!m || typeof m.type !== "string") return;
    switch (m.type) {
      case "ready":
        return;
      case "send":
        B.send("chat.send", { text: String(m.text || ""), attachments: [], mode: "queue" });
        return;
      case "cancel":
        B.send("chat.cancel", {});
        return;
      case "option":
        B.send("chat.option", { key: String(m.id), value: m.value });
        return;
      case "autoApprove":
        B.send("chat.autoApprove", { on: !autoApprove });
        return;
      case "earlier":
        B.request("chat.fetchEarlier", { before: String(m.before), count: clamp(m.n, 1, 200) }, 30000).then(
          (r) => deliver({ type: "earlier", ok: r.ok === true, items: (r.ok && r.b && r.b.items) || [] }),
          () => deliver({ type: "earlier", ok: false, items: [] }),
        );
        return;
      default:
        if (same[m.type]) {
          B.send(`chat.${m.type}`, same[m.type](m));
        } else if (!dropped.has(m.type)) {
          dropped.add(m.type);
          B.send("sys.log", { level: "info", msg: `chat-compat: ${m.type} is not carried yet` });
        }
    }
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
  let taken = false;
  window.acquireVsCodeApi = () => {
    if (taken) throw new Error("acquireVsCodeApi may only be called once");
    taken = true;
    return api;
  };
  // v2's chat-skin.js and chat-clip.js post { faustianChat: true, msg } to window.parent, which
  // is this window in an island.
  window.addEventListener("message", (e) => {
    if (e.source === window && e.data && e.data.faustianChat === true && e.data.msg) api.postMessage(e.data.msg);
  });
  B.on("chat.update", (env) => {
    if (env.b && env.b.meta) autoApprove = !!env.b.meta.autoApprove;
    deliver({ type: "update", ...env.b });
  });
  B.on("chat.insert", (env) => deliver({ type: "insert", ...env.b }));
  B.on("chat.draft", (env) => deliver({ type: "draft", ...env.b }));
  // At most 64 KB as JSON: 15 000 characters stay under it whatever they are.
  const DRAFT_MAX = 15000;
  const box = () => document.getElementById("input");
  B.on("sys.visibility", (env) => {
    if (!env.b || env.b.state !== "freezing") return;
    const input = box();
    B.send("sys.stateSave", { data: { draft: input ? String(input.value).slice(0, DRAFT_MAX) : "" } });
  });
  B.hello({ kind: "chat", page: "fa-chat-pane-0.1.0", caps: [] }).then(
    (init) => {
      live = true;
      const kept = init && init.state && init.state.draft;
      if (typeof kept === "string" && kept) deliver({ type: "draft", text: kept });
      for (const m of waiting.splice(0)) post(m);
      // After the first frame. A hidden page (a warm island, a window not shown) gets no
      // frames, so it says ready on the next task instead of never; so does a page hidden
      // after the frame was asked for and before it came. Ready is said once.
      let said = false;
      const ready = () => {
        if (said) return;
        said = true;
        document.removeEventListener("visibilitychange", onHide);
        B.ready();
      };
      const onHide = () => {
        if (document.visibilityState === "hidden") setTimeout(ready, 0);
      };
      if (document.visibilityState === "hidden") setTimeout(ready, 0);
      else {
        document.addEventListener("visibilitychange", onHide);
        requestAnimationFrame(ready);
      }
    },
    (e) => console.error(`sys.hello failed: ${e && e.message}`),
  );
})();
