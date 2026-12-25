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
  // Scrolls the chat log at a steady speed, one step per animation frame: to the top (the
  // page draws earlier items as the top comes near), then back to the end.
  function scroll({ pxPerSecond, maxMs }) {
    return new Promise((resolve) => {
      const el = log();
      if (!el) {
        resolve({ error: "no #log" });
        return;
      }
      const times = [];
      const began = performance.now();
      const drawnBefore = drawn();
      let last = began;
      let up = true;
      let travelled = 0;
      let reachedTop = false;
      let stillAtTop = 0;
      const done = (why) =>
        resolve({ why, reached_top: reachedTop, back_at_end: el.scrollHeight - el.scrollTop - el.clientHeight < 2, travelled_px: Math.round(travelled), scroll_height: el.scrollHeight, client_height: el.clientHeight, drawn_before: drawnBefore, drawn_after: drawn(), nodes: document.getElementsByTagName("*").length, ...frameStats(times) });
      const tick = (t) => {
        times.push(t);
        const step = Math.max(1, ((t - last) * pxPerSecond) / 1000);
        last = t;
        const before = el.scrollTop;
        el.scrollTop = before + (up ? -step : step);
        travelled += Math.abs(el.scrollTop - before);
        if (up && el.scrollTop <= 0) {
          // The page may still add earlier items above; the top is real once nothing
          // was added for ten frames.
          stillAtTop += 1;
          if (stillAtTop > 10) {
            reachedTop = true;
            up = false;
          }
        } else if (up) {
          stillAtTop = 0;
        } else if (el.scrollHeight - el.scrollTop - el.clientHeight < 1) {
          done("finished");
          return;
        }
        if (t - began > maxMs) {
          done("time");
          return;
        }
        requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
  }

  function report() {
    const el = log();
    const input = document.getElementById("input");
    const paint = performance.getEntriesByType("paint").map((p) => ({ name: p.name, ms: Math.round(p.startTime * 10) / 10 }));
    const nav = performance.getEntriesByType("navigation")[0];
    return {
      notes,
      href: location.href,
      origin: location.origin,
      secure: window.isSecureContext,
      top: window.top === window,
      visibility: document.visibilityState,
      width: window.innerWidth,
      height: window.innerHeight,
      dpr: window.devicePixelRatio,
      nodes: document.getElementsByTagName("*").length,
      body_text: document.body ? document.body.innerText.length : 0,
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
      B.on("probe.painted", (env) => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve({ mark: env.b && env.b.mark, now_ms: performance.now() })))));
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
