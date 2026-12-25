"use strict";
// The origin experiment's page. It says where it is, then tries to reach its own host
// without going through the scheme handler: a WebSocket cannot be answered by the host, so
// the engine has to look the host name up. `probe.origin` carries what happened.
(() => {
  const B = window.faustianBridge;
  const csp = [];
  document.addEventListener("securitypolicyviolation", (e) => csp.push(`${e.effectiveDirective} ${e.blockedURI}`));
  const timed = (work, limitMs) => {
    const began = performance.now();
    const ms = () => Math.round(performance.now() - began);
    return Promise.race([
      work().then(
        (v) => ({ outcome: v, ms: ms() }),
        (e) => ({ outcome: `error: ${(e && e.message) || e}`, ms: ms() }),
      ),
      new Promise((r) => setTimeout(() => r({ outcome: "no answer", ms: limitMs }), limitMs)),
    ]);
  };
  const socket = (url) => () =>
    new Promise((resolve, reject) => {
      let ws;
      try {
        ws = new WebSocket(url);
      } catch (e) {
        reject(e);
        return;
      }
      ws.onopen = () => {
        resolve("open");
        ws.close();
      };
      ws.onerror = () => resolve("error event");
      ws.onclose = (e) => resolve(`closed ${e.code}`);
    });
  const get = (url) => () => fetch(url, { cache: "no-store" }).then((r) => `status ${r.status}`);
  async function run() {
    const web = location.protocol === "https:";
    const out = { href: location.href, origin: location.origin, host: location.host, secure: window.isSecureContext, mode: document.documentElement.dataset.mode };
    out.own_file = await timed(get("/s3/origin-probe.txt"), 4000);
    if (web) {
      out.own_socket = await timed(socket(`wss://${location.host}/s3-socket`), 6000);
      // A name nobody answers, to show that the DNS capture sees this engine's lookups.
      out.control = await timed(get(`https://${document.documentElement.dataset.control}/`), 6000);
    }
    out.csp = csp;
    B.send("probe.origin", out);
  }
  B.hello({ kind: document.documentElement.dataset.kind, page: "s3-origin-0.1.0", caps: [] }).then(run, () => {});
})();
