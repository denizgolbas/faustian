"use strict";
// Probe page for the S1.4 spike. It speaks bridge v0 through /bridge.js (s1-bridge), like the
// macOS and Windows probe pages: sys.hello → sys.init, then sys.ready; sys.ping is answered
// by bridge.js. What the page sees goes to the host as probe.* events.
(() => {
  const bridge = window.faustianBridge;
  const size = () => ({ w: window.innerWidth, h: window.innerHeight, dpr: window.devicePixelRatio });
  const show = () => {
    const s = size();
    document.getElementById("size").textContent = `${s.w} × ${s.h} @${s.dpr}`;
  };
  let frames = 0;
  const tick = () => { frames += 1; window.requestAnimationFrame(tick); };
  window.requestAnimationFrame(tick);
  window.setInterval(() => { bridge.send("probe.raf", { frames }); frames = 0; }, 1000);

  window.addEventListener("resize", () => {
    show();
    bridge.send("probe.resize", size());
  });
  let clicks = 0;
  document.getElementById("btn").addEventListener("click", (e) => {
    clicks += 1;
    e.target.textContent = `Ada tık: ${clicks}`;
    bridge.send("probe.click", { n: clicks });
  });
  const field = document.getElementById("field");
  field.addEventListener("input", () => bridge.send("probe.input", { value: field.value }));
  field.addEventListener("focus", () => bridge.send("probe.focus", {}));
  field.addEventListener("blur", () => bridge.send("probe.blur", {}));

  show();
  bridge.hello({ kind: "probe", page: "0.1.0", caps: [] }).then(() => {
    bridge.ready();
    bridge.send("probe.state", Object.assign(size(), {
      origin: window.location.origin,
      href: window.location.href,
      top: window.top === window,
      inlineRan: window.__inlineRan === true,
      visibility: document.visibilityState,
    }));
  });
})();
