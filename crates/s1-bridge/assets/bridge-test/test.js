"use strict";
// The page half of the bridge test (s1-bridge/src/test_run.rs drives it from the host).
// Same file on all three engines. Reports what the CSP let through, answers the host's
// steps, and tries to leave the origin when told to.
(() => {
  const bridge = window.faustianBridge;
  const page = document.documentElement.dataset.page; // "header" or "meta": how the CSP came
  const OUTSIDE = "https://example.com/";
  const $ = (id) => document.getElementById(id);
  const violations = [];
  document.addEventListener("securitypolicyviolation", (e) => {
    violations.push(e.effectiveDirective || e.violatedDirective);
  });
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  // The next frame, or 250 ms: a window that is never shown (the macOS hidden mode) may get
  // no frames at all.
  const frame = () => Promise.race([new Promise((r) => requestAnimationFrame(() => r())), wait(250)]);

  async function cspReport() {
    let evalRan = false;
    try {
      evalRan = eval("1") === 1;
    } catch (_) { /* blocked: no 'unsafe-eval' */ }
    let functionRan = false;
    try {
      functionRan = new Function("return 1")() === 1;
    } catch (_) { /* blocked */ }
    let fetchFailed = false;
    try {
      await fetch(OUTSIDE, { mode: "no-cors", cache: "no-store" });
    } catch (_) {
      fetchFailed = true;
    }
    await wait(50); // violation events are dispatched as tasks
    return {
      page,
      inlineRan: window.__inlineRan === true,
      evalRan,
      functionRan,
      inlineStyle: getComputedStyle($("styled")).width === "123px",
      fetchFailed,
      violations: [...new Set(violations)].sort(),
      origin: location.origin,
      href: location.href,
      top: window.top === window,
      secure: window.isSecureContext,
      ua: navigator.userAgent,
    };
  }

  // Page → host requests and malformed messages; the host answers or counts them.
  async function requests() {
    const tricky = "çğış 𝄞    </script> \"'\\";
    const code = (reply) => (reply.ok ? "ok" : reply.err && reply.err.code);
    const echo = await bridge.request("probe.echo", { s: tricky });
    const out = {
      echo: echo.ok === true && echo.b && echo.b.s === tricky,
      unknown: code(await bridge.request("probe.nope", {})),
      denied: code(await bridge.request("chat.send", { text: "x" })),
      sysUnknown: code(await bridge.request("sys.nope")),
      badBody: code(await bridge.request("sys.hello", { proto: "x" })),
    };
    const raw = [
      "{",
      JSON.stringify({ v: 2, t: "sys.hello", id: 90 }),
      JSON.stringify({ v: 1, t: "sys.hello", id: 91, island: 1 }),
      JSON.stringify({ v: 1, t: "probe.big", b: "x".repeat(1 << 20) }),
    ];
    raw.forEach((text) => window.__faustianTest.postRaw(text));
    out.rawSent = raw.length;
    return out;
  }

  bridge.on("probe.run", async (msg) => {
    if (msg.b && msg.b.step === "requests") {
      bridge.send("probe.results", await requests());
    }
  });

  bridge.on("probe.navigate", (msg) => {
    const how = msg.b && msg.b.how;
    $("state").textContent = `dışarı gitme denemesi: ${how}`;
    if (how === "location") location.href = OUTSIDE;
    else if (how === "open") window.open(OUTSIDE, "_blank");
    else if (how === "anchor") $("away").click();
  });

  (async () => {
    try {
      const init = await bridge.hello({ kind: "bridge", page: "0.1.0", caps: ["probe"] });
      $("state").textContent = `köprü hazır (${init.platform})`;
      await frame();
      bridge.ready();
      bridge.send("probe.report", Object.assign(await cspReport(), { init }));
    } catch (e) {
      $("state").textContent = `köprü hatası: ${e.message}`;
    }
  })();
})();
