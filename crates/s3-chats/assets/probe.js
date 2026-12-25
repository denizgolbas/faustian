"use strict";
// The test probe of this spike (plan/03 §4.1: injected only in automation builds). Loaded
// before the page's own scripts so that it sees their errors. It records what a browser
// console would show as an error, and answers the host's probe.* requests.
(() => {
  const notes = [];
  const note = (kind, msg, src) => {
    if (notes.length < 300) notes.push({ kind, msg: String(msg).slice(0, 300), src: src ? String(src).slice(0, 200) : "" });
  };
  window.addEventListener(
    "error",
    (e) => {
      const el = e.target && e.target !== window ? e.target : null;
      if (el) note("resource", `${el.tagName} ${el.src || el.href || ""}`);
      else note("error", e.message || "error", e.filename ? `${e.filename}:${e.lineno}` : "");
    },
    true,
  );
  window.addEventListener("unhandledrejection", (e) => note("rejection", (e.reason && e.reason.message) || e.reason));
  document.addEventListener("securitypolicyviolation", (e) =>
    note("csp", `${e.effectiveDirective || e.violatedDirective} blocked ${e.blockedURI || "inline"}`, `${e.sourceFile || ""}:${e.lineNumber || 0}`),
  );
  for (const level of ["error", "warn"]) {
    const original = console[level].bind(console);
    console[level] = (...args) => {
      note(`console.${level}`, args.map(String).join(" "));
      original(...args);
    };
  }

  const sorted = (xs) => xs.slice().sort((a, b) => a - b);
  const at = (xs, q) => (xs.length ? xs[Math.min(xs.length - 1, Math.floor((xs.length * q) / 100))] : null);
  // Frame intervals, and how many display frames went missing between two callbacks. The
  // display period is the median interval: a page cannot ask the engine for it.
  function frameStats(times) {
    const gaps = [];
    for (let i = 1; i < times.length; i++) gaps.push(times[i] - times[i - 1]);
    const s = sorted(gaps);
    const period = at(s, 50);
    let dropped = 0;
    let long = 0;
    for (const g of gaps) {
      if (period && g > period * 1.5) {
        dropped += Math.round(g / period) - 1;
        long += 1;
      }
    }
    const round = (x) => (x === null ? null : Math.round(x * 100) / 100);
    return { frames: times.length, ms: times.length ? round(times[times.length - 1] - times[0]) : 0, period_ms: round(period), p95_ms: round(at(s, 95)), max_ms: round(s.length ? s[s.length - 1] : null), dropped, long_frames: long, over_8_3_ms: gaps.filter((g) => g > 8.34 * 1.5).length, over_16_7_ms: gaps.filter((g) => g > 16.67 * 1.5).length };
  }
  const frames = (ms) =>
    new Promise((resolve) => {
      const times = [];
      const end = performance.now() + ms;
      const tick = (t) => {
        times.push(t);
        if (t < end) requestAnimationFrame(tick);
        else resolve(frameStats(times));
      };
      requestAnimationFrame(tick);
    });

  const log = () => document.getElementById("log");
  const drawn = () => (log() ? log().querySelectorAll(":scope > [data-id]").length : 0);
  // One pass over the chat log at a steady speed, one step per animation frame, turning
  // round at either end, for `ms`. The page draws earlier items as the top comes near.
  function pass(el, pxPerSecond, ms, up) {
    return new Promise((resolve) => {
      const times = [];
      const began = performance.now();
      let last = began;
      let travelled = 0;
      let turns = 0;
      const tick = (t) => {
        times.push(t);
        const step = Math.max(1, ((t - last) * pxPerSecond) / 1000);
        last = t;
        const before = el.scrollTop;
        el.scrollTop = before + (up ? -step : step);
        const moved = Math.abs(el.scrollTop - before);
        travelled += moved;
        if (moved < 0.5) {
          up = !up;
          turns += 1;
        }
        if (t - began < ms) requestAnimationFrame(tick);
        else resolve({ travelled_px: Math.round(travelled), turns, drawn: drawn(), ...frameStats(times) });
      };
      requestAnimationFrame(tick);
    });
  }
  // Holds the log at its top until the page has drawn every earlier item (v2 draws 200 more
  // each time the top is reached), or `maxMs` passed.
  function loadAll(el, maxMs) {
    return new Promise((resolve) => {
      const began = performance.now();
      let count = drawn();
      let still = 0;
      let frames = 0;
      const tick = (t) => {
        frames += 1;
        el.scrollTop = 0;
        const now = drawn();
        still = now === count ? still + 1 : 0;
        count = now;
        if (still > 20 || t - began > maxMs) resolve({ ms: Math.round(t - began), frames, drawn: count, settled: still > 20 });
        else requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
  }
  // The scroll scenario: (1) from the end upwards with the last 200 items drawn, as a reader
  // who goes back a little; (2) to the very top until every item is drawn; (3) from the top
  // downwards with the whole chat in the document, the worst case for the engine.
  async function scroll({ pxPerSecond, passMs, loadMs }) {
    const el = log();
    if (!el) return { error: "no #log" };
    const drawnBefore = drawn();
    el.scrollTop = el.scrollHeight;
    const tail = await pass(el, pxPerSecond, passMs, true);
    const load = await loadAll(el, loadMs);
    const whole = await pass(el, pxPerSecond, passMs, false);
    return { px_per_second: pxPerSecond, drawn_before: drawnBefore, tail, load_all: load, whole, drawn_after: drawn(), scroll_height: el.scrollHeight, client_height: el.clientHeight, nodes: document.getElementsByTagName("*").length };
  }

  function report() {
    const el = log();
    const input = document.getElementById("input");
    const entries = (type) => (performance.getEntriesByType ? performance.getEntriesByType(type) : []);
    const paint = entries("paint").map((p) => ({ name: p.name, ms: Math.round(p.startTime * 10) / 10 }));
    const nav = entries("navigation")[0];
    return {
      notes,
      ua: navigator.userAgent,
      href: location.href,
      origin: location.origin,
      secure: window.isSecureContext,
      cookies: (() => {
        try {
          return document.cookie;
        } catch (e) {
          return `error: ${(e && e.message) || e}`;
        }
      })(),
      top: window.top === window,
      visibility: document.visibilityState,
      width: window.innerWidth,
      height: window.innerHeight,
      dpr: window.devicePixelRatio,
      nodes: document.getElementsByTagName("*").length,
      // What the page itself drew: elements in the body that are not scripts.
      drawn_nodes: document.body ? document.body.querySelectorAll("*:not(script)").length : 0,
      body_text: document.body ? (document.body.innerText || document.body.textContent || "").length : 0,
      log_items: drawn(),
      log_scroll_height: el ? el.scrollHeight : 0,
      composer: input ? { disabled: input.disabled, focused: document.activeElement === input } : null,
      // Rules per style sheet: a sheet that did not load has none.
      sheets: Array.from(document.styleSheets, (s) => {
        try {
          return s.cssRules.length;
        } catch (e) {
          return -1;
        }
      }),
      links: document.querySelectorAll('link[rel="stylesheet"]').length,
      scripts: document.scripts.length,
      paint,
      dom_content_loaded_ms: nav ? Math.round(nav.domContentLoadedEventEnd * 10) / 10 : null,
      heap_bytes: performance.memory ? performance.memory.usedJSHeapSize : null,
      now_ms: Math.round(performance.now() * 10) / 10,
    };
  }

  window.__s3probe = Object.freeze({
    note,
    attach(B) {
      B.on("probe.report", () => report());
      B.on("probe.frames", (env) => frames(env.b.ms));
      B.on("probe.scroll", (env) => scroll(env.b));
      // Two frames after the page's handlers ran, what they drew is on screen.
      // A window that is never shown (a hidden run on a desk machine) may get no frames at
      // all: after half a second the answer goes out anyway and says so.
      B.on(
        "probe.painted",
        (env) =>
          new Promise((resolve) => {
            let done = false;
            const answer = (frames) => {
              if (done) return;
              done = true;
              resolve({ mark: env.b && env.b.mark, now_ms: performance.now(), frames });
            };
            requestAnimationFrame(() => requestAnimationFrame(() => answer(true)));
            setTimeout(() => answer(false), 500);
          }),
      );
      // Typing into the composer, as far as a script can: the value is set and the page's
      // own input handler runs.
      B.on("probe.type", (env) => {
        const input = document.getElementById("input");
        if (!input || input.disabled) return { ok: false };
        input.value = env.b.text;
        input.dispatchEvent(new Event("input", { bubbles: true }));
        return { ok: input.value === env.b.text };
      });
    },
  });
})();
