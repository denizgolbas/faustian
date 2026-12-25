"use strict";
// The origin scenario's page. It says where it is, reads the cookies it finds and sets its
// own (for its host, and for every parent domain of its host: `<kind>.localhost` and
// `localhost` on WebView2), then tries to reach its own host without going through the
// scheme handler: a WebSocket cannot be answered by the host, so the engine has to do
// something with the host name. `probe.origin` carries what happened.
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
  const cookies = () => {
    try {
      return document.cookie;
    } catch (e) {
      return `error: ${(e && e.message) || e}`;
    }
  };
  // Every cookie is named s3probe_… and has the page's kind as its value.
  function setCookies(kind) {
    const tried = [];
    const set = (name, attrs) => {
      tried.push(`${name}${attrs}`);
      try {
        document.cookie = `${name}=${kind}; Path=/${attrs}`;
      } catch (e) {
        tried.push(`error: ${(e && e.message) || e}`);
      }
    };
    set("s3probe_host", "");
    const labels = location.hostname.split(".");
    for (let i = 1; i < labels.length; i++) {
      const domain = labels.slice(i).join(".");
      set(`s3probe_dom_${domain.replace(/[^a-z0-9]/g, "_")}`, `; Domain=${domain}`);
    }
    return tried;
  }
  async function run() {
    const web = location.protocol === "https:";
    const root = document.documentElement.dataset;
    const out = { href: location.href, origin: location.origin, host: location.host, secure: window.isSecureContext, mode: root.mode };
    out.cookies_before = cookies();
    out.cookies_tried = setCookies(root.kind);
    out.cookies_after = cookies();
    out.own_file = await timed(get("/s3/origin-probe.txt"), 4000);
    if (web) {
      out.own_socket = await timed(socket(`wss://${location.host}/s3-socket`), 6000);
      // A name nobody answers, to show that the DNS capture sees this engine's lookups.
      out.control = await timed(get(`https://${root.control}/`), 6000);
      // The fault on purpose (planted mode only): a name that begins like an island's.
      if (root.planted) out.planted = await timed(get(`https://${root.planted}/`), 6000);
    }
    out.csp = csp;
    B.send("probe.origin", out);
  }
  B.hello({ kind: document.documentElement.dataset.kind, page: "s3-origin-0.1.0", caps: [] }).then(run, () => {});
})();
