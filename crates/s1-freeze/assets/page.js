"use strict";
// Freeze test page (UI-S1.9). Speaks bridge v0 through /bridge.js (s1-bridge).
// Page → host: freeze.focus {in, active, hasFocus}, freeze.key, freeze.input {value},
// freeze.painted (debounced 250 ms after something visible changed, the role sys.painted
// plays in plan/03 §4.4). Host → page: freeze.focusField, focus.enter {restore}.
(() => {
  const bridge = window.faustianBridge;
  const field = document.getElementById("field");
  let last = null;
  let paintTimer = 0;
  const painted = () => {
    clearTimeout(paintTimer);
    paintTimer = setTimeout(() => bridge.send("freeze.painted", {}), 250);
  };
  const focusState = (inside) => ({
    in: inside,
    active: document.activeElement ? document.activeElement.id || document.activeElement.tagName : null,
    hasFocus: document.hasFocus(),
  });
  field.addEventListener("focus", () => { last = field; bridge.send("freeze.focus", focusState(true)); });
  field.addEventListener("blur", () => bridge.send("freeze.focus", focusState(false)));
  // Window focus: the web view (or its window) gained or lost keyboard focus.
  window.addEventListener("focus", () => bridge.send("freeze.focus", focusState(document.activeElement === field)));
  window.addEventListener("blur", () => bridge.send("freeze.focus", focusState(false)));
  field.addEventListener("keydown", (e) => { if (!e.isComposing) bridge.send("freeze.key", { key: e.key }); });
  field.addEventListener("input", () => { bridge.send("freeze.input", { value: field.value }); painted(); });
  bridge.on("freeze.focusField", () => { field.focus(); return focusState(document.activeElement === field); });
  // plan/03 §7.3: after thaw the host posts focus.enter {restore}; the page puts focus back
  // where it was before the freeze.
  bridge.on("focus.enter", (msg) => {
    if (msg.b && msg.b.restore && last) last.focus();
    return focusState(document.activeElement === field);
  });
  bridge.hello({ kind: "freeze", page: "0.1.0", caps: [] }).then(() => {
    bridge.ready();
    bridge.send("freeze.state", {
      w: window.innerWidth, h: window.innerHeight, dpr: window.devicePixelRatio,
      origin: window.location.origin, top: window.top === window,
    });
    painted();
  });
})();
