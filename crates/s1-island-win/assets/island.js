"use strict";
// Probe page of the Windows host. It speaks bridge v0 through /bridge.js (s1-bridge), like the
// macOS and Linux probe pages: sys.hello → sys.init, then sys.ready; sys.ping is answered by
// bridge.js. What the page sees goes to the host as probe.* events.
(() => {
  const bridge = window.faustianBridge;
  const fill = document.getElementById("fill");
  let exact = false;
  let last = null;
  let started = false;

  // Device-pixel size of the viewport. `devicePixelContentBoxSize` is exact; the fallback
  // (CSS px × devicePixelRatio) can be off by a pixel at fractional scales.
  function report(w, h) {
    const dpr = window.devicePixelRatio;
    document.documentElement.style.setProperty("--dpr", dpr);
    document.getElementById("size").textContent = `${w} × ${h} px`;
    document.getElementById("meta").textContent =
      `dpr ${dpr} · css ${window.innerWidth} × ${window.innerHeight}`;
    last = { w, h, dpr, cssW: window.innerWidth, cssH: window.innerHeight, exact };
    // The page sends nothing before the handshake; the size it has then goes right after it.
    if (started) bridge.send("probe.resize", last);
  }

  // ResizeObserver callbacks run inside the frame that lays out the new size, so this
  // message leaves in the first frame that can draw it.
  function observe(box) {
    new ResizeObserver((entries) => {
      const e = entries[entries.length - 1];
      const dp = e.devicePixelContentBoxSize && e.devicePixelContentBoxSize[0];
      if (dp) {
        exact = true;
        report(dp.inlineSize, dp.blockSize);
      } else {
        const dpr = window.devicePixelRatio;
        report(Math.round(window.innerWidth * dpr), Math.round(window.innerHeight * dpr));
      }
    }).observe(fill, { box });
  }
  try { observe("device-pixel-content-box"); } catch (_) { observe("content-box"); }

  bridge.hello({ kind: "probe", page: "0.1.0", caps: [] }).then(() => {
    started = true;
    bridge.ready();
    bridge.send("probe.state", {
      ua: navigator.userAgent,
      origin: window.location.origin,
      href: window.location.href,
      top: window.top === window,
      secure: window.isSecureContext,
    });
    if (last) bridge.send("probe.resize", last);
  });
})();
