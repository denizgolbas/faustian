"use strict";
// v2's chat page (media/chat.js) was written for a VS Code web view: it calls acquireVsCodeApi()
// once, posts {type, …} and listens for window "message" events. This shim runs it on bridge v1
// (/bridge.js, window.faustianBridge) and turns each message into its schema row
// (schema/island-bridge.json):
//
//   page → host                      bridge v1
//   {type:"send", text}              chat.send {text, attachments: [], mode: "queue"}
//   {type:"cancel"}                  chat.cancel {}
//   {type:"continueTurn"}            chat.send {text: "Devam et", …}: an interrupted chat's
//                                    "Devam et" asks the agent to go on, as the shell's does
//   {type:"earlier", before, n}      chat.fetchEarlier request {before, count}; the reply comes
//                                    back to the page as {type:"earlier", ok, items}
//   {type:"rendered" | "view" | "decide" | "unqueue" | "steerQueued" | "showSubagent"
//         | "handover" | "restart" | "mcpRefresh"}  the row of the same name
//   {type:"option", id, value}       chat.option {key: id, value}
//   {type:"autoApprove"}             chat.autoApprove {on}, the opposite of what the page shows
//   {type:"copy", text}              nothing: the shim writes the text to the clipboard itself
//                                    (v2's copy buttons and Cmd+C on selected chat text)
//   {type:"openLink", how:"copy"}    the same with the link
//   {type:"openLink", url}           link.open {url, where: "browser"}: the window opens it
//   {type:"ready"}                   nothing: the bridge's sys.ready says it
//   anything else                    dropped (logged once per type)
//
//   host → page: chat.update, chat.insert, chat.draft arrive as {type: "update" | "insert" |
//   "draft", …body}.
//
// Freezing: on sys.visibility {freezing} the half-typed message goes out as sys.stateSave
// {data: {draft}} (the island manager destroys the web view once it came, fa-islands
// IslandManager::saved). The next page's sys.init.state brings it back as {type: "draft"}.
//
// Messages posted before sys.init arrived wait and go out in order.
//
// Images: one dropped on the page or pasted into the message box (PNG, JPEG, GIF, WebP, at most
// 5 MB, at most 10) is handed to the host (attach.begin, attach.chunk in order, attach.end: a
// token) and shown as a chip above the box, with ✕ to take it off; the next message carries the
// ready ones' tokens (chat.send {attachments}), which the pane sends the hub as images. v2's own
// "dropFile" (a file read whole, posted for an extension to keep) is not reached. Another file
// is not taken (a web page cannot know its path, and the hub takes other files by their path
// only): its drag shows it cannot be dropped, and the box says only images can be attached.
// A paste that also has text pastes the text. A sent message's images are chips under it.
//
// Style attributes: the island CSP has no 'unsafe-inline', so the `style="…"` v2's markup
// strings carry (the account dot's colour, a menu mark's) would not apply. Each one is set
// again through the CSSOM (`el.style.cssText`), which the CSP does not govern; the page's
// stylesheets and scripts stay 'self' only.
(() => {
  const B = window.faustianBridge;
  // What the hub takes as an image (faustiand, #449): its types, its most bytes, its most for one
  // message. A chunk is a whole number of 3-byte groups, so the base64 pieces join into one.
  const TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];
  const MAX = 5 * 1024 * 1024;
  const MOST = 10;
  const CHUNK = 3 * 174762;
  const en = () => !!window.STR && window.STR.lang === "en";
  const W = () =>
    en()
      ? {
          tray: "Attached images", remove: "Remove", pasted: "pasted image", loading: "adding…", failed: "could not be added",
          only: "Only images (PNG, JPEG, GIF, WebP) can be attached for now.",
          large: (n) => `${n} is larger than 5 MB.`, many: "At most 10 images in one message.",
        }
      : {
          tray: "Eklenen resimler", remove: "Kaldır", pasted: "yapıştırılan resim", loading: "ekleniyor…", failed: "eklenemedi",
          only: "Şimdilik yalnız resim (PNG, JPEG, GIF, WebP) eklenebilir.",
          large: (n) => `${n} 5 MB'tan büyük.`, many: "Bir iletide en çok 10 resim olur.",
        };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };
  const hasFiles = (dt) => !!dt && Array.prototype.some.call(dt.items || [], (i) => i.kind === "file");
  const hasImages = (dt) => !!dt && Array.prototype.some.call(dt.items || [], (i) => i.kind === "file" && TYPES.includes(i.type));

  // The images for the next message: {token, name, state: loading | ready | failed, gone}.
  const kept = [];
  let said = "";
  let tray = null;
  const draw = () => {
    const composer = document.getElementById("composer");
    const input = document.getElementById("input");
    if (!composer || !input) return;
    if (!tray || !tray.isConnected) {
      tray = el("div", "fa-attach");
      tray.setAttribute("role", "list");
      composer.insertBefore(tray, input);
    }
    tray.setAttribute("aria-label", W().tray);
    tray.replaceChildren();
    for (const k of kept) {
      const chip = el("span", `fa-chip ${k.state}`);
      chip.setAttribute("role", "listitem");
      chip.append(el("span", "fa-chip-ic", "▣"), el("span", "fa-chip-nm", k.name));
      if (k.state !== "ready") chip.append(el("span", "fa-chip-st", k.state === "loading" ? W().loading : W().failed));
      const x = el("button", "fa-chip-x", "✕");
      x.type = "button";
      x.setAttribute("aria-label", `${W().remove}: ${k.name}`);
      x.addEventListener("click", () => {
        k.gone = true;
        kept.splice(kept.indexOf(k), 1);
        said = "";
        draw();
        input.focus();
      });
      chip.append(x);
      tray.append(chip);
    }
    if (said) {
      const line = el("span", "fa-attach-note", said);
      line.setAttribute("role", "status");
      tray.append(line);
    }
    tray.hidden = !kept.length && !said;
  };
  const say = (text) => {
    said = text;
    draw();
  };

  const bytesOf = async (f) => new Uint8Array(await f.arrayBuffer());
  const base64 = (part) => {
    let bin = "";
    for (let j = 0; j < part.length; j += 0x8000) bin += String.fromCharCode.apply(null, part.subarray(j, j + 0x8000));
    return btoa(bin);
  };
  const ok = (r) => !!r && r.ok === true;
  async function add(f) {
    const name = f.name || W().pasted;
    if (!TYPES.includes(f.type)) return say(W().only);
    if (f.size > MAX) return say(W().large(name));
    if (kept.length >= MOST) return say(W().many);
    const k = { token: null, name, state: "loading", gone: false };
    kept.push(k);
    said = "";
    draw();
    try {
      const begun = await B.request("attach.begin", { name, mime: f.type, size: f.size }, 10000);
      if (!ok(begun)) throw new Error("begin");
      k.token = begun.b.token;
      const bytes = await bytesOf(f);
      for (let i = 0, seq = 0; i < bytes.length; i += CHUNK, seq++) {
        if (k.gone) return;
        const sent = await B.request("attach.chunk", { token: k.token, seq, data: base64(bytes.subarray(i, i + CHUNK)) }, 30000);
        if (!ok(sent)) throw new Error("chunk");
      }
      if (!ok(await B.request("attach.end", { token: k.token }, 10000))) throw new Error("end");
      k.state = "ready";
    } catch (_) {
      k.state = "failed";
    }
    if (!k.gone) draw();
  }
  const take = (list) => {
    let other = false;
    for (const f of list) {
      if (TYPES.includes(f.type)) add(f);
      else other = true;
    }
    if (other) say(W().only);
  };

  // For the message going out (compat's "send"): the images ready, taken from the box.
  Object.defineProperty(window, "faustianAttach", {
    value: Object.freeze({
      take() {
        const ready = kept.filter((k) => k.state === "ready");
        for (const k of ready) kept.splice(kept.indexOf(k), 1);
        said = "";
        if (ready.length || tray) draw();
        return ready.map((k) => k.token);
      },
    }),
  });

  // Before v2's own handlers (window, capture), which are then not reached: v2 would read a
  // dropped file whole and post it as {type: "dropFile"}, which nothing carries.
  let depth = 0;
  const done = () => {
    depth = 0;
    document.body.classList.remove("dropping");
  };
  const onDrag = (e) => {
    if (!hasFiles(e.dataTransfer)) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    const images = hasImages(e.dataTransfer);
    if (e.dataTransfer) e.dataTransfer.dropEffect = images ? "copy" : "none";
    if (e.type === "dragenter") {
      depth++;
      document.body.classList.toggle("dropping", images);
    } else if (e.type === "dragleave" && --depth <= 0) done();
  };
  for (const kind of ["dragenter", "dragover", "dragleave"]) window.addEventListener(kind, onDrag, true);
  window.addEventListener(
    "drop",
    (e) => {
      if (!hasFiles(e.dataTransfer)) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      done();
      take(Array.from(e.dataTransfer.files || []));
    },
    true,
  );
  window.addEventListener(
    "paste",
    (e) => {
      const dt = e.clipboardData;
      if (!dt || !dt.files || !dt.files.length) return;
      e.stopImmediatePropagation();
      if (!dt.getData("text/plain")) e.preventDefault();
      take(Array.from(dt.files));
    },
    true,
  );

  // A sent message's images (its user item's `attachments`, the hub's): a chip each under its
  // text, put again whenever v2 paints the item anew.
  const sent = new Map();
  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || (d.type !== "update" && d.type !== "earlier") || !Array.isArray(d.items)) return;
    for (const it of d.items) {
      if (it && it.kind === "user" && Array.isArray(it.attachments) && it.attachments.length) sent.set(it.id, it.attachments);
    }
  });
  const mark = () => {
    for (const node of document.querySelectorAll("#log .user")) {
      const key = node.querySelector("button.copy[data-key]");
      const list = key ? sent.get(key.dataset.key) : null;
      if (!list || node.querySelector(":scope > .fa-sent")) continue;
      const row = el("div", "fa-sent");
      for (const a of list) {
        const chip = el("span", `fa-chip ${a.kind === "image" ? "image" : "file"}`);
        chip.title = typeof a.path === "string" ? a.path : "";
        chip.append(el("span", "fa-chip-ic", a.kind === "image" ? "▣" : "▤"), el("span", "fa-chip-nm", a.name || ""));
        row.append(chip);
      }
      node.append(row);
    }
  };
  const watch = () => {
    const log = document.getElementById("log");
    if (log) new MutationObserver(mark).observe(log, { childList: true, subtree: true });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
(() => {
  const restyled = new WeakMap();
  const restyle = (el) => {
    const text = el.getAttribute("style");
    if (text === null || restyled.get(el) === text) return;
    el.style.cssText = text;
    // Setting cssText rewrites the attribute; that change is ours, not a new style.
    restyled.set(el, el.getAttribute("style"));
  };
  const walk = (node) => {
    if (node.nodeType !== 1) return;
    if (node.hasAttribute("style")) restyle(node);
    for (const el of node.querySelectorAll("[style]")) restyle(el);
  };
  new MutationObserver((records) => {
    for (const r of records) {
      if (r.type === "attributes") restyle(r.target);
      else for (const n of r.addedNodes) walk(n);
    }
  }).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ["style"] });
  walk(document.documentElement);
})();
(() => {
  const B = window.faustianBridge;
  let state;
  let live = false;
  let autoApprove = false;
  const waiting = [];
  const dropped = new Set();
  const clamp = (n, lo, hi) => Math.max(lo, Math.min(hi, Number.isInteger(n) ? n : hi));
  const deliver = (data) => window.dispatchEvent(new MessageEvent("message", { data, origin: location.origin }));
  const same = {
    rendered: (m) => ({ items: m.items, drawn: m.drawn, ms: m.ms }),
    view: (m) => ({ anchor: String(m.anchor || ""), offset: Number(m.offset) || 0 }),
    decide: (m) => ({ item: String(m.item), option: String(m.option) }),
    unqueue: (m) => ({ index: m.index }),
    steerQueued: (m) => ({ index: m.index }),
    showSubagent: (m) => ({ item: String(m.item) }),
    handover: (m) => (m.account ? { account: String(m.account) } : {}),
    restart: () => ({}),
    mcpRefresh: () => ({}),
  };
  // The web view's own copy (a hidden text box selected, "copy" run within the click or key
  // that asked), the async clipboard as the fallback; the focus goes back where it was.
  const toClipboard = (text) => {
    const t = String(text || "");
    if (!t) return;
    const back = document.activeElement;
    const box = document.createElement("textarea");
    box.value = t;
    box.setAttribute("readonly", "");
    box.style.position = "fixed";
    box.style.opacity = "0";
    box.style.pointerEvents = "none";
    document.body.append(box);
    box.select();
    let done = false;
    try {
      done = document.execCommand("copy");
    } catch (_) {
      done = false;
    }
    box.remove();
    if (back && typeof back.focus === "function") back.focus();
    if (!done && navigator.clipboard) navigator.clipboard.writeText(t).catch(() => {});
  };
  const post = (m) => {
    if (!m || typeof m.type !== "string") return;
    switch (m.type) {
      case "ready":
        return;
      case "copy":
        toClipboard(m.text);
        return;
      case "openLink":
        // "Tarayıcıda aç" and "Önizlemede aç" (the app has no preview beside the chat) both open
        // the default browser; the host opens only http and https.
        if (m.how === "copy") toClipboard(m.url);
        else B.send("link.open", { url: String(m.url || ""), where: "browser" });
        return;
      case "send": {
        // With the images added to the message box (above), ready by now.
        const A = window.faustianAttach;
        B.send("chat.send", { text: String(m.text || ""), attachments: A ? A.take() : [], mode: "queue" });
        return;
      }
      case "cancel":
        B.send("chat.cancel", {});
        return;
      case "continueTurn":
        B.send("chat.send", { text: "Devam et", attachments: [], mode: "queue" });
        return;
      case "option":
        B.send("chat.option", { key: String(m.id), value: m.value });
        return;
      case "autoApprove":
        B.send("chat.autoApprove", { on: !autoApprove });
        return;
      case "earlier":
        B.request("chat.fetchEarlier", { before: String(m.before), count: clamp(m.n, 1, 200) }, 30000).then(
          (r) => deliver({ type: "earlier", ok: r.ok === true, items: (r.ok && r.b && r.b.items) || [] }),
          () => deliver({ type: "earlier", ok: false, items: [] }),
        );
        return;
      default:
        if (same[m.type]) {
          B.send(`chat.${m.type}`, same[m.type](m));
        } else if (!dropped.has(m.type)) {
          dropped.add(m.type);
          B.send("sys.log", { level: "info", msg: `chat-compat: ${m.type} is not carried yet` });
        }
    }
  };
  const api = Object.freeze({
    postMessage(m) {
      if (live) post(m);
      else waiting.push(m);
    },
    getState: () => state,
    setState(s) {
      state = s;
      return s;
    },
  });
  let taken = false;
  window.acquireVsCodeApi = () => {
    if (taken) throw new Error("acquireVsCodeApi may only be called once");
    taken = true;
    return api;
  };
  // v2's chat-skin.js and chat-clip.js post { faustianChat: true, msg } to window.parent, which
  // is this window in an island.
  window.addEventListener("message", (e) => {
    if (e.source === window && e.data && e.data.faustianChat === true && e.data.msg) api.postMessage(e.data.msg);
  });
  // The agent's name and mark before each answer (v2's chat-skin.css reads --agent-name and
  // --agent-av). v2's shell wrote window.AGENT into each chat's page; an island's page is one
  // for every chat, so the mark is drawn here from the chat's header when it comes or changes:
  // the nickname's initials on the agent's colour, the tool's logo in a corner.
  let drawn = "";
  const HEX = /^#[0-9a-f]{3,8}$/i;
  const drawAgent = (meta) => {
    const name = String(meta.nickname || "").slice(0, 40);
    const acc = meta.account && typeof meta.account === "object" ? meta.account : {};
    const color = HEX.test(acc.color || "") ? acc.color : "";
    const logo = typeof acc.logoSvg === "string" && /^\s*<svg[\s>]/.test(acc.logoSvg) ? acc.logoSvg : "";
    const key = JSON.stringify([name, color, logo.length]);
    if (key === drawn) return;
    drawn = key;
    const css = getComputedStyle(document.documentElement);
    const token = (n) => {
      const v = css.getPropertyValue(n).trim();
      return HEX.test(v) ? v : "";
    };
    const ink = color || token("--a-violet") || "#a78bfa";
    const esc = (t) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
    const b64 = (t) => btoa(String.fromCharCode(...new TextEncoder().encode(t)));
    const initials = name.split(/\s+/).filter(Boolean).map((w) => w[0]).join("").slice(0, 2).toLocaleUpperCase("tr");
    const corner = logo
      ? `<rect x="15.5" y="15.5" width="15" height="15" rx="5" fill="${token("--bg1")}"/>` +
        `<image x="18.5" y="18.5" width="9" height="9" href="data:image/svg+xml;base64,${b64(logo)}"/>`
      : "";
    const mark =
      `<svg xmlns="http://www.w3.org/2000/svg" width="30" height="30" viewBox="0 0 30 30">` +
      `<rect x="0.5" y="0.5" width="25" height="25" rx="7.5" fill="${token("--bg2")}"/>` +
      `<rect x="0.5" y="0.5" width="25" height="25" rx="7.5" fill="${ink}" fill-opacity=".16" stroke="${ink}" stroke-opacity=".35"/>` +
      `<text x="13" y="17" text-anchor="middle" font-family="-apple-system,'SF Pro Text','Inter','Segoe UI',sans-serif" font-size="10.5" font-weight="600" fill="${ink}">${esc(initials)}</text>` +
      `${corner}</svg>`;
    const root = document.documentElement.style;
    root.setProperty("--agent-name", JSON.stringify(name));
    root.setProperty("--agent-av", `url("data:image/svg+xml;base64,${b64(mark)}")`);
    root.setProperty("--agent-color", ink);
    window.AGENT = { name, color: ink, logo };
  };
  // A chat that failed (its agent could not start or answer) says why, and what to do, in its
  // last notice (faustiand's); v2 draws notices small and faint, so that one is marked
  // (chat-pane.css draws it as an error) whenever the log is painted.
  let failed = false;
  const markFailed = () => {
    const log = document.getElementById("log");
    if (!log) return;
    const notices = log.querySelectorAll(":scope > .notice");
    notices.forEach((n, i) => {
      const on = failed && i === notices.length - 1;
      if (n.classList.contains("fa-failed") !== on) n.classList.toggle("fa-failed", on);
    });
  };
  // A folded box (a thought, the MCP line, a compaction's summary: v2's `.thought`) opens on a
  // click anywhere on it, which a keyboard cannot reach. Its label becomes a button: Enter or
  // Space clicks it, the click goes on to v2's own handler (the box's `data-act`), and
  // `aria-expanded` follows the box's `open`.
  let heads = 0;
  const headFolds = () => {
    const log = document.getElementById("log");
    if (!log) return;
    for (const box of log.querySelectorAll('.thought[data-act="toggle-thought"]')) {
      let head = box.firstElementChild && box.firstElementChild.classList.contains("fa-fold-head") ? box.firstElementChild : null;
      if (!head) {
        const label = box.firstChild;
        if (!label || label.nodeType !== Node.TEXT_NODE) continue;
        head = document.createElement("button");
        head.type = "button";
        head.className = "fa-fold-head";
        head.textContent = label.textContent;
        const body = box.querySelector(":scope > .body");
        if (body) {
          if (!body.id) body.id = `fa-fold-${++heads}`;
          head.setAttribute("aria-controls", body.id);
        }
        box.replaceChild(head, label);
      }
      const open = box.classList.contains("open") ? "true" : "false";
      if (head.getAttribute("aria-expanded") !== open) head.setAttribute("aria-expanded", open);
    }
  };
  const logEl = document.getElementById("log");
  if (logEl) {
    new MutationObserver(() => {
      markFailed();
      headFolds();
    }).observe(logEl, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ["class"],
    });
  }
  // The work mode button only when the chat's agent offers a mode (none before it runs), the
  // commands button only when it named commands; the mode menu's "Faustian" section (auto
  // approval: no hub op for it yet) left out.
  document.documentElement.classList.add("fa-no-mode", "fa-no-commands");
  const menuEl = document.getElementById("menu");
  if (menuEl) {
    new MutationObserver(() => {
      let out = false;
      for (const n of menuEl.children) {
        if (n.tagName === "H6") out = n.textContent.trim() === "Faustian";
        if (out && !n.classList.contains("fa-left-out")) n.classList.add("fa-left-out");
      }
    }).observe(menuEl, { childList: true });
  }
  B.on("chat.update", (env) => {
    if (env.b && env.b.meta) {
      autoApprove = !!env.b.meta.autoApprove;
      const options = Array.isArray(env.b.meta.options) ? env.b.meta.options : [];
      document.documentElement.classList.toggle("fa-no-mode", !options.some((o) => o && o.category === "mode"));
      const commands = Array.isArray(env.b.meta.commands) ? env.b.meta.commands : [];
      document.documentElement.classList.toggle("fa-no-commands", commands.length === 0);
      failed = env.b.meta.state === "failed";
      drawAgent(env.b.meta);
    }
    deliver({ type: "update", ...env.b });
    markFailed();
    headFolds();
    // The shell's "Devret" (and "Başka hesapla"): the account pill's menu, drawn just now, opens
    // for the user to pick from; a pill with no account to offer stays shut.
    if (env.b && env.b.meta && env.b.meta.pickAccount) {
      const pill = document.querySelector('[data-act="account"]');
      if (pill && !pill.disabled) pill.click();
    }
    if (env.b && env.b.meta && typeof env.b.meta.revealItem === "string") reveal(env.b.meta.revealItem);
  });
  // A file row of the shell's right panel: the card of the file's last change, scrolled to the
  // middle and focused. One above those drawn comes as v2 draws earlier items on a scroll up
  // (its "earlier" row, fetched from the computer when needed); tried for a few seconds.
  let revealing = 0;
  function reveal(id) {
    const turn = ++revealing;
    let tries = 0;
    const step = () => {
      if (turn !== revealing) return;
      const card = [...document.querySelectorAll("#log > [data-id]")].find((n) => n.dataset.id === id);
      if (card) {
        card.scrollIntoView({ block: "center" });
        if (!card.hasAttribute("tabindex")) card.tabIndex = -1;
        card.focus({ preventScroll: true });
        card.classList.add("fa-revealed");
        setTimeout(() => card.classList.remove("fa-revealed"), 1600);
        return;
      }
      const more = document.querySelector("#log > .more");
      if (!more || ++tries > 40) return;
      if (!more.classList.contains("loading")) more.click();
      setTimeout(step, 100);
    };
    step();
  }
  B.on("chat.insert", (env) => deliver({ type: "insert", ...env.b }));
  B.on("chat.draft", (env) => deliver({ type: "draft", ...env.b }));
  // At most 64 KB as JSON: 15 000 characters stay under it whatever they are.
  const DRAFT_MAX = 15000;
  const box = () => document.getElementById("input");
  B.on("sys.visibility", (env) => {
    if (!env.b || env.b.state !== "freezing") return;
    const input = box();
    B.send("sys.stateSave", { data: { draft: input ? String(input.value).slice(0, DRAFT_MAX) : "" } });
  });
  B.hello({ kind: "chat", page: "fa-chat-pane-0.1.0", caps: [] }).then(
    (init) => {
      live = true;
      const kept = init && init.state && init.state.draft;
      if (typeof kept === "string" && kept) deliver({ type: "draft", text: kept });
      for (const m of waiting.splice(0)) post(m);
      // After the first frame. A hidden page (a warm island, a window not shown) gets no
      // frames, so it says ready on the next task instead of never; so does a page hidden
      // after the frame was asked for and before it came. Ready is said once.
      let said = false;
      const ready = () => {
        if (said) return;
        said = true;
        document.removeEventListener("visibilitychange", onHide);
        B.ready();
      };
      const onHide = () => {
        if (document.visibilityState === "hidden") setTimeout(ready, 0);
      };
      if (document.visibilityState === "hidden") setTimeout(ready, 0);
      else {
        document.addEventListener("visibilitychange", onHide);
        requestAnimationFrame(ready);
      }
    },
    (e) => console.error(`sys.hello failed: ${e && e.message}`),
  );
})();
