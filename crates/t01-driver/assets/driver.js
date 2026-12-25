"use strict";
// T-0.1 driver, island side. Only automation builds put this in a page: the host evaluates it
// once the page's sys.hello was answered with test: true. It adds handlers for the driver's
// `drv.*` bridge requests; every answer goes back over the bridge (window.ipc → host session).
//
// Input here is DOM-level: click() and InputEvents, not OS events (plan/10 §2.4, way A).
(() => {
  // A deliberate fault for the self-test, set by the host when it evaluates this script (only
  // a `test-hooks` build ever puts anything but "" here; a page cannot change a const).
  const FAULT = /*FAULT*/ "";
  const g = globalThis;
  const bridge = g.faustianBridge;
  if (!bridge || g.__faustianDriver) return;

  const one = (selector) => {
    const el = document.querySelector(selector);
    if (!el) throw new Error(`no element ${selector}`);
    return el;
  };
  const text = (el) => ("value" in el && el.tagName !== "BUTTON" ? el.value : el.textContent || "").trim();
  const describe = (el) => {
    const r = el.getBoundingClientRect();
    return {
      tag: el.tagName.toLowerCase(),
      id: el.id || "",
      text: (el.textContent || "").trim(),
      value: "value" in el ? String(el.value) : null,
      rect: [r.x, r.y, r.width, r.height],
      visible: r.width > 0 && r.height > 0,
    };
  };

  bridge.on("drv.query", (msg) => Array.from(document.querySelectorAll(msg.b.selector), describe));

  bridge.on("drv.click", (msg) => {
    one(msg.b.selector).click();
    return {};
  });

  bridge.on("drv.type", (msg) => {
    const el = one(msg.b.selector);
    el.focus();
    for (const ch of Array.from(msg.b.text)) {
      el.value += ch;
      if (FAULT !== "type-no-events") {
        el.dispatchEvent(new InputEvent("input", { data: ch, inputType: "insertText", bubbles: true }));
      }
    }
    if (FAULT !== "type-no-events") el.dispatchEvent(new Event("change", { bubbles: true }));
    return { value: el.value };
  });

  // Waits on DOM changes (MutationObserver) and input events; the only timer is the deadline.
  // `changes` counts those wake-ups, `evals` the condition checks: without polling,
  // evals == 1 + changes.
  bridge.on("drv.wait", (msg) => {
    const { selector, timeoutMs } = msg.b;
    const want = msg.b.text;
    const start = performance.now();
    let evals = 0;
    let changes = 0;
    const met = () => {
      evals += 1;
      const el = document.querySelector(selector);
      return el && (want === undefined || want === null || text(el) === want) ? el : null;
    };
    return new Promise((resolve, reject) => {
      let observer = null;
      let timer = null;
      let poller = null;
      const stop = () => {
        observer.disconnect();
        document.removeEventListener("input", onChange, true);
        clearTimeout(timer);
        if (poller !== null) clearInterval(poller);
      };
      const check = () => {
        const el = met();
        if (el) {
          stop();
          resolve({ text: text(el), evals, changes, waited_ms: performance.now() - start });
        }
      };
      const onChange = () => {
        changes += 1;
        check();
      };
      observer = new MutationObserver(onChange);
      const first = met();
      if (first) {
        resolve({ text: text(first), evals, changes, waited_ms: 0 });
        return;
      }
      observer.observe(document, { subtree: true, childList: true, characterData: true, attributes: true });
      document.addEventListener("input", onChange, true);
      if (FAULT === "island-poll") poller = setInterval(check, 40);
      if (FAULT === "island-poll-counted") poller = setInterval(onChange, 40);
      timer = setTimeout(() => {
        stop();
        reject(new Error(`${selector} not met in ${timeoutMs} ms (${evals} checks, ${changes} changes)`));
      }, timeoutMs);
    });
  });

  // Not writable, not configurable: a page cannot swap it after it is here.
  Object.defineProperty(g, "__faustianDriver", {
    writable: false,
    configurable: false,
    enumerable: false,
    value: Object.freeze({
      evalResult(id, ok, value, error) {
        let v = value === undefined ? null : value;
        try {
          JSON.stringify(v);
        } catch (e) {
          v = String(v);
        }
        bridge.send("drv.evalResult", ok ? { id, ok: true, value: v } : { id, ok: false, error: String(error) });
      },
    }),
  });
  bridge.send("drv.attached", { url: location.href, title: document.title });
})();
