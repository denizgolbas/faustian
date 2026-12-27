"use strict";
// The terminal island (fpbz85): xterm.js (./vendor, as published) draws one terminal of the hub
// (`term.*`). What the program prints comes in as term.output / term.reset, what the user types
// goes out as term.input; the app's window ties them to term.subscribe and term.input.
//
// Only the hub answers the program's queries (where is the cursor, which terminal is this, which
// colours): its own emulator sees the same bytes first and answers them. xterm.js would answer
// them too, and the program would read every answer twice, so the handlers below take those
// sequences from xterm.js before its own do: they draw nothing, and nothing is sent.
//
// The text reaches the page only through xterm.js's write(); the page sets no HTML from it.
(() => {
  const B = window.faustianBridge;
  const boot = window.FAUSTIAN_TERM || {};
  const WORDS = {
    tr: {
      terminal: "Terminal",
      region: "Terminal çekmecesi",
      close: "Terminali kapat",
      opening: "açılıyor…",
      failed: "açılamadı",
      exited: "bitti",
      exitedCode: (c) => `bitti, çıkış kodu ${c}`,
      again: "İşlem bitti. Yeni terminal için Enter'a bas.",
      againFailed: "Terminal açılamadı. Yeni terminal için Enter'a bas.",
    },
    en: {
      terminal: "Terminal",
      region: "Terminal drawer",
      close: "Close the terminal",
      opening: "opening…",
      failed: "did not open",
      exited: "ended",
      exitedCode: (c) => `ended, exit code ${c}`,
      again: "The process ended. Press Enter for a new terminal.",
      againFailed: "The terminal did not open. Press Enter for a new terminal.",
    },
  };
  const lang = boot.lang === "tr" ? "tr" : "en";
  const W = WORDS[lang];
  document.documentElement.lang = lang;

  // The host's own limit is 64 KiB of text per term.input; a long paste goes in pieces.
  const PIECE = 16384;

  const $ = (id) => document.getElementById(id);
  $("drawer").setAttribute("aria-label", W.region);
  $("title").textContent = W.terminal;
  const close = $("close");
  close.setAttribute("aria-label", `${W.close} (⌃\`)`);
  close.title = `${W.close} (⌃\`)`;
  close.addEventListener("click", () => B.send("ui.action", { id: "drawer.toggle" }));

  const term = new window.Terminal({
    allowProposedApi: false,
    cursorBlink: true,
    fontFamily: 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", "DejaVu Sans Mono", monospace',
    fontSize: 12,
    lineHeight: 1.2,
    scrollback: 5000,
    // Option types the layout's third-level characters (@, €, …): no Meta from it.
    macOptionIsMeta: false,
    theme: {
      background: "#111114",
      foreground: "#ededf2",
      cursor: "#ededf2",
      selectionBackground: "#3a3a44",
    },
  });
  const fit = new window.FitAddon.FitAddon();
  term.loadAddon(fit);

  // The queries xterm.js answers itself, by the xterm.js 6.0.0 source (InputHandler.ts and
  // CoreBrowserTerminal.ts): device attributes (CSI c, CSI > c, CSI = c), device status and the
  // cursor position (CSI n, CSI ? n), a mode's state (CSI $ p, CSI ? $ p), the window's reports
  // (CSI t), a setting's state (DCS $ q), and a colour asked with "?" (OSC 4, 10, 11, 12).
  // Returning true takes the sequence from xterm.js's own handler.
  const quiet = () => true;
  const CSI_QUERIES = [
    { final: "c" },
    { prefix: ">", final: "c" },
    { prefix: "=", final: "c" },
    { final: "n" },
    { prefix: "?", final: "n" },
    { intermediates: "$", final: "p" },
    { prefix: "?", intermediates: "$", final: "p" },
    { prefix: ">", final: "q" },
  ];
  for (const id of CSI_QUERIES) term.parser.registerCsiHandler(id, quiet);
  // CSI t: the reports only (11, 13-21); the title stack (22, 23) stays xterm.js's.
  const WINDOW_REPORTS = [11, 13, 14, 15, 16, 18, 19, 20, 21];
  term.parser.registerCsiHandler({ final: "t" }, (params) => WINDOW_REPORTS.includes(params[0]));
  term.parser.registerDcsHandler({ intermediates: "$", final: "q" }, quiet);
  for (const n of [4, 10, 11, 12]) {
    term.parser.registerOscHandler(n, (data) => data.split(";").includes("?"));
  }

  term.open($("term"));

  let ended = false;
  let sized = { cols: 0, rows: 0 };

  const tell = () => {
    if (term.cols === sized.cols && term.rows === sized.rows) return;
    sized = { cols: term.cols, rows: term.rows };
    B.send("term.resize", sized);
  };
  const refit = () => {
    try {
      fit.fit();
    } catch (_) {
      // A hidden page has no size to fit; the next resize fits it.
    }
    tell();
  };
  new ResizeObserver(refit).observe($("term"));

  function input(data) {
    for (let i = 0; i < data.length; ) {
      let end = Math.min(i + PIECE, data.length);
      // Not between the two halves of a character outside the BMP.
      const last = data.charCodeAt(end - 1);
      if (end < data.length && last >= 0xd800 && last <= 0xdbff) end -= 1;
      B.send("term.input", { data: data.slice(i, end) });
      i = end;
    }
  }
  term.onData((data) => {
    if (ended) {
      if (data === "\r") {
        ended = false;
        B.send("term.restart", {});
      }
      return;
    }
    input(data);
  });

  const bytes = (b64) => {
    const s = atob(b64);
    const out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return out;
  };

  B.on("term.output", (env) => {
    term.write(bytes(env.b.data));
  });
  B.on("term.reset", (env) => {
    term.reset();
    // The redraw is for an emulator of the hub's size; after it the page fits its own and
    // tells the hub, whose program draws again.
    term.resize(env.b.cols, env.b.rows);
    sized = { cols: env.b.cols, rows: env.b.rows };
    term.write(bytes(env.b.data), refit);
  });
  B.on("term.state", (env) => {
    const b = env.b;
    if (b.title) $("title").textContent = b.title;
    const st = $("state");
    if (b.state === "opening") st.textContent = W.opening;
    else if (b.state === "failed") {
      // Nothing to type into: Enter asks for the user's terminal, as after a program ended.
      st.textContent = W.failed;
      if (!ended) {
        ended = true;
        term.write(`\r\n\x1b[2m${W.againFailed}\x1b[0m\r\n`);
      }
    } else if (b.state === "exited") {
      st.textContent = typeof b.code === "number" ? W.exitedCode(b.code) : W.exited;
      if (!ended) {
        ended = true;
        term.write(`\r\n\x1b[2m${W.again}\x1b[0m\r\n`);
      }
    } else {
      st.textContent = "";
      ended = false;
    }
  });

  // The page's own handle for tests (automation builds drive it through island.eval).
  Object.defineProperty(window, "faustianTerm", { value: Object.freeze({ term, refit }) });

  B.hello({ kind: "term", page: "faustian-app-term-0.1.0", caps: [] }).then(
    () => {
      refit();
      let said = false;
      const ready = () => {
        if (said) return;
        said = true;
        B.ready();
      };
      if (document.visibilityState === "hidden") setTimeout(ready, 0);
      else {
        document.addEventListener("visibilitychange", () => setTimeout(ready, 0), { once: true });
        requestAnimationFrame(ready);
      }
    },
    (e) => console.error(`sys.hello failed: ${e && e.message}`),
  );
})();
