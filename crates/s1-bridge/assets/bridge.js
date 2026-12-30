"use strict";
// Bridge v0, page side (plan/03-ui-stack-deep.md §4.3–4.4). Served by every island host at
// /bridge.js on the island's own origin; one file for all three engines.
//
// Envelope: {v, t, id?, re?, ok?, err?, b?}. Page → host goes through wry's window.ipc on
// every engine; host → page arrives as window.__faustian.receive(<envelope>), and on WebView2
// also as a web message (chrome.webview's "message" event, the envelope as its data), which
// this file listens for from its start. window.__faustian.got() is how many such messages came
// in this document: the host asks it to keep its scripts in order with the messages.
//
// Page code uses window.faustianBridge:
//   hello({kind, page, caps})      → Promise<init body>; rejects if the host refuses
//   ready()                        → sends sys.ready {paintedMs}
//   send(t, b?)                    → fire and forget
//   request(t, b?, timeoutMs?)     → Promise<reply envelope> (ok true or false); rejects on timeout
//   on(t, fn)                      → handle a host message; for a request, fn's return value
//                                    (or Promise) is the ok reply's body, a throw is `failed`
// sys.ping is answered with sys.pong here; a host request nobody handles gets unknown_type.
// Only when sys.init says test: true (automation builds), window.__faustianTest appears with
// postRaw(text), which posts text as is (the bridge test's malformed messages).
(() => {
  const V = 1;
  const g = globalThis;
  let nextId = 0;
  const pending = new Map();
  const handlers = new Map();

  const postRaw = (text) => g.ipc.postMessage(text);
  const post = (msg) => postRaw(JSON.stringify(msg));
  const env = (t, b, extra) => Object.assign({ v: V, t }, extra, b === undefined ? {} : { b });

  function send(t, b) {
    post(env(t, b));
  }

  function request(t, b, timeoutMs = 5000) {
    nextId += 1;
    const id = nextId;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`no reply to ${t} in ${timeoutMs} ms`));
      }, timeoutMs);
      pending.set(id, (reply) => {
        clearTimeout(timer);
        resolve(reply);
      });
      post(env(t, b, { id }));
    });
  }

  function replyOk(to, b) {
    post(env(to.t, b, { re: to.id, ok: true }));
  }

  function replyErr(to, code, msg) {
    post(env(to.t, undefined, { re: to.id, ok: false, err: msg ? { code, msg: String(msg).slice(0, 500) } : { code } }));
  }

  function on(t, fn) {
    handlers.set(t, fn);
  }

  async function hello(body) {
    const reply = await request("sys.hello", { proto: 1, kind: body.kind, page: body.page, caps: body.caps || [] });
    if (reply.ok !== true || reply.t !== "sys.init") {
      throw new Error(`hello refused: ${reply.err ? reply.err.code : reply.t}`);
    }
    if (reply.b && reply.b.test === true && !("__faustianTest" in g)) {
      Object.defineProperty(g, "__faustianTest", { value: Object.freeze({ postRaw }) });
    }
    return reply.b;
  }

  function paintedMs() {
    const paints = g.performance && g.performance.getEntriesByType ? g.performance.getEntriesByType("paint") : [];
    const first = paints.find((p) => p.name === "first-contentful-paint") || paints[0];
    return first ? first.startTime : g.performance ? g.performance.now() : 0;
  }

  function ready() {
    send("sys.ready", { paintedMs: paintedMs() });
  }

  function receive(msg) {
    if (!msg || typeof msg !== "object" || msg.v !== V || typeof msg.t !== "string") return;
    if (msg.re !== undefined) {
      const done = pending.get(msg.re);
      pending.delete(msg.re);
      if (done) done(msg);
      return;
    }
    if (msg.t === "sys.ping") {
      if (msg.b && Number.isInteger(msg.b.n)) send("sys.pong", { n: msg.b.n });
      return;
    }
    const fn = handlers.get(msg.t);
    if (!fn) {
      if (msg.id !== undefined) replyErr(msg, "unknown_type");
      return;
    }
    // A throw and a returned value take the same path, so replies keep the requests' order.
    let out;
    try {
      out = fn(msg);
    } catch (e) {
      out = Promise.reject(e);
    }
    if (msg.id === undefined) {
      Promise.resolve(out).catch(() => {});
      return;
    }
    Promise.resolve(out).then(
      (b) => replyOk(msg, b),
      (e) => replyErr(msg, "failed", e && e.message),
    );
  }

  // WebView2: an envelope as a web message (no script per envelope, which WebView2 would keep).
  // Only the host posts to chrome.webview.
  let got = 0;
  const webview = g.chrome && g.chrome.webview;
  if (webview && typeof webview.addEventListener === "function") {
    webview.addEventListener("message", (e) => {
      try {
        receive(e.data);
      } finally {
        got += 1;
      }
    });
  }

  Object.defineProperty(g, "__faustian", { value: Object.freeze({ receive, got: () => got }) });
  Object.defineProperty(g, "faustianBridge", {
    value: Object.freeze({ hello, ready, send, request, on }),
  });
})();
