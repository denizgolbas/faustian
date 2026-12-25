"use strict";
// Probe page of the macOS host. It speaks bridge v0 through /bridge.js (s1-bridge), like the
// Windows and Linux probe pages: sys.hello → sys.init, then sys.ready; sys.ping is answered
// by bridge.js. What the page sees goes to the host as probe.* events.
(() => {
  const bridge = window.faustianBridge;
  const $ = (id) => document.getElementById(id);
  let started = false;

  let cspViolations = 0;
  document.addEventListener("securitypolicyviolation", () => { cspViolations += 1; });

  // kind: "resize" from the resize event, "raf" from the frame after it, "init" once.
  const size = (kind) => {
    const b = { w: innerWidth, h: innerHeight, dpr: devicePixelRatio, kind };
    $("size").textContent = `${b.w} × ${b.h} @${b.dpr}x`;
    if (started) bridge.send("probe.resize", b);
  };
  addEventListener("resize", () => {
    size("resize");
    requestAnimationFrame(() => size("raf"));
  });

  bridge.hello({ kind: "probe", page: "0.1.0", caps: [] }).then((init) => {
    started = true;
    $("state").textContent = `köprü hazır (${init.platform})`;
    bridge.ready();
    bridge.send("probe.state", {
      inlineRan: window.__inlineRan === true,
      cspViolations,
      visibility: document.visibilityState,
      origin: location.origin,
      href: location.href,
      top: window.top === window,
    });
    size("init");
  }, () => { $("state").textContent = "köprü reddetti"; });
})();
