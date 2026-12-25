"use strict";
// The v2 pages (media/chat.js, media/shell/shell.js) were written for a VS Code web view:
// they call acquireVsCodeApi() once and listen for window "message" events. This shim gives
// them both over bridge v0 (/bridge.js), so the v2 files run unchanged as an island.
//
//   page → host: vscode.postMessage({type: "ready", …})  becomes  {t: "<kind>.ready", b: {type: "ready", …}}
//   host → page: {t: "<kind>.update", b: {type: "update", …}}  becomes  a "message" event with data b
//
// <html data-kind> is the island kind; <html data-inbound> lists the host → page types.
// Messages the page posts before sys.init arrived wait and go out in order.
(() => {
  const B = window.faustianBridge;
  const root = document.documentElement;
  const kind = root.dataset.kind;
  const probe = window.__s3probe;
  let state;
  let live = false;
  const waiting = [];
  const post = (m) => {
    if (m && typeof m.type === "string") B.send(`${kind}.${m.type}`, m);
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
  const deliver = (env) => {
    const before = performance.now();
    // v2's shell page takes the extension's messages only from its own origin.
    window.dispatchEvent(new MessageEvent("message", { data: env.b, origin: location.origin }));
    // The host numbers the updates it wants timed; the answer says how long the page's own
    // handlers ran.
    if (env.b && Number.isInteger(env.b.seq)) B.send("probe.applied", { seq: env.b.seq, ms: performance.now() - before });
  };
  // v2's chat-skin.js and chat-clip.js were written for a frame inside the shell page: they
  // post { faustianChat: true, msg } to window.parent, which is this window in an island.
  window.addEventListener("message", (e) => {
    if (e.source === window && e.data && e.data.faustianChat === true && e.data.msg) api.postMessage(e.data.msg);
  });
  for (const t of (root.dataset.inbound || "").split(" ")) {
    if (t) B.on(`${kind}.${t}`, deliver);
  }
  B.hello({ kind, page: "s3-0.1.0", caps: [] }).then(
    (init) => {
      live = true;
      for (const m of waiting.splice(0)) post(m);
      requestAnimationFrame(() => B.ready());
      if (probe) probe.attach(B, init);
    },
    (e) => {
      if (probe) probe.note("error", `sys.hello failed: ${e && e.message}`);
    },
  );
})();
