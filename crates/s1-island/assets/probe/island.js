"use strict";
// Bridge v0 page side: envelope {v, t, id?, re?, ok?, err?, b?} over wry's window.ipc.
(() => {
  const V = 1;
  let nextId = 1;
  const pending = new Map();
  const post = (msg) => window.ipc.postMessage(JSON.stringify(msg));
  const send = (t, b) => post(b === undefined ? { v: V, t } : { v: V, t, b });
  const request = (t, b) => new Promise((resolve) => {
    const id = nextId++;
    pending.set(id, resolve);
    post(b === undefined ? { v: V, t, id } : { v: V, t, id, b });
  });
  const $ = (id) => document.getElementById(id);

  let cspViolations = 0;
  document.addEventListener("securitypolicyviolation", () => { cspViolations += 1; });

  const size = (kind) => {
    const b = { w: innerWidth, h: innerHeight, dpr: devicePixelRatio, kind };
    $("size").textContent = `${b.w} × ${b.h} @${b.dpr}x`;
    send("probe.size", b);
  };
  addEventListener("resize", () => {
    size("resize");
    requestAnimationFrame(() => size("raf"));
  });

  // Host -> page entry point. The host calls this with one parsed envelope.
  Object.defineProperty(window, "__faustian", {
    value: Object.freeze({
      receive(msg) {
        if (!msg || msg.v !== V) return;
        if (msg.re !== undefined) {
          const done = pending.get(msg.re);
          pending.delete(msg.re);
          if (done) done(msg);
          return;
        }
        switch (msg.t) {
          case "sys.ping":
            if (msg.id !== undefined) post({ v: V, t: "sys.ping", re: msg.id, ok: true });
            break;
          case "sys.init":
            $("state").textContent = `köprü hazır (${msg.b && msg.b.kind})`;
            send("sys.ready", {
              inlineScriptRan: window.__inlineRan === true,
              cspViolations,
              visibility: document.visibilityState,
            });
            size("init");
            break;
          default:
            if (msg.id !== undefined) {
              post({ v: V, t: msg.t, re: msg.id, ok: false, err: { code: "unknown_type" } });
            }
        }
      },
    }),
  });

  request("sys.hello", { page: "probe", origin: location.origin }).then((reply) => {
    if (!reply.ok) $("state").textContent = "köprü reddetti";
  });
})();
