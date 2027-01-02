"use strict";
// v2's chat page (media/chat.js) was written for a VS Code web view: it calls acquireVsCodeApi()
// once, posts {type, …} and listens for window "message" events. This shim runs it on bridge v1
// (/bridge.js, window.faustianBridge) and turns each message into its schema row
// (schema/island-bridge.json):
//
//   page → host                      bridge v1
//   {type:"send", text}              chat.send {text, attachments: [], mode: "steer"}: the
//                                    user's own message joins a running turn when the agent
//                                    can take it in (v2's send), else it waits for the turn
//   {type:"cancel"}                  chat.cancel {}
//   {type:"continueTurn"}            chat.send {text: "Devam et", …}: an interrupted chat's
//                                    "Devam et" asks the agent to go on, as the shell's does
//   {type:"earlier", before, n}      chat.fetchEarlier request {before, count}; the reply comes
//                                    back to the page as {type:"earlier", ok, items}
//   {type:"rendered" | "view" | "decide" | "unqueue" | "steerQueued" | "showSubagent"
//         | "handover" | "restart" | "mcpRefresh" | "openHandedFrom" | "openFrom"}  the row of
//                                    the same name
//   {type:"balanceFree", item}       chat.balanceFree {item}: a balance card's free model
//   {type:"signin", item, accept}    chat.signin {item, accept}: an MCP sign-in card's "Giriş
//                                    yap" (accept) or "Geç"; the window opens the page, whose
//                                    address the page never has (the card says its host)
//   {type:"balanceOther", item, account}  chat.balanceOther {item, account}: the account picked
//                                    from a balance card's "Başka hesap seç"
//   {type:"option", id, value}       chat.option {key: id, value}
//   {type:"autoApprove"}             chat.autoApprove {on}, the opposite of what the page shows;
//                                    on only after the page asked the user (a dialog of its own:
//                                    "Otomatik onayla" or "Vazgeç"), then with confirmed: "yes"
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
// IslandManager::saved). The next page's sys.init.state brings it back as {type: "draft"}. It
// goes out each time it changes too, so a page loaded again after its process ended gets it.
// And as chat.draft {text} (1 s after the last change, at once when the box empties or loses
// focus), which the pane keeps on disk: the app's next page of the chat gets it back after a
// crash or a quit.
//
// Messages posted before sys.init arrived wait and go out in order.
//
// Files: one dropped on the page or pasted into the message box (any type, at most 10 and 11 MB
// in all) is handed to the host (attach.begin, attach.chunk in order, attach.end: a token) and
// shown as a chip above the box, with ✕ to take it off; the next message carries the ready
// ones' tokens (chat.send {attachments}), which the pane sends the hub with their bytes (a web
// page cannot know their path): images as images, the others as files. v2's own "dropFile" (a
// file read whole, posted for an extension to keep) is not reached. The composer's "+" asks the
// host for its file picker (attach.pick); the files picked come back by path (attach.added,
// any size), chips ready at once. On macOS and Linux the host takes a file dropped on the island
// itself (the page sees no `drop`): those come back by path too; on Windows the page reads them.
// A paste that also has text pastes the text. On Linux WebKitGTK gives a paste no file, a picture
// neither: a paste with none asks the host (clip.readFiles, sys.init's platform "linux" only),
// which reads the clipboard's picture after the user's Ctrl+V or Shift+Insert, once for each, and
// keeps it for the next message: its chip comes back ready, as attach.added's (no picture: none).
// A paste with text and a picture pastes the text and adds the picture, as on macOS and Windows. A sent message's files are chips under it. A
// message the hub refused comes back to the box (chat.draft {text, prepend}), its `note` (why, in
// the user's language) said in the tray's line. A message typed longer than chat.draftMax (the
// host's chat.limits {draftMax}: when the page opens, and when a refusal names it) is said in that
// line while it is: the words the hub would refuse it with. Nothing is cut and send still goes;
// the hub's refusal is the last word. Back at the limit or under it, the line goes. The
// tray itself is attach-tray.js (the shell's new agent dialog has it too), served before this.
//
// Whatever the page's CSP stops is a fault of the page: each report goes to the host as a
// `sys.log` warning ("csp: <directive>", where it came from), which the window writes as
// `page_log`. The island CSP has no 'unsafe-inline' for styles, and the app's copies of v2's
// files carry no `style="…"` (they set their colours through the CSSOM, which the CSP does not
// govern). v2's own files do (the account dot's colour, a menu mark's: fa-chat-scene draws
// them as they are), so a style attribute is still set again through the CSSOM
// (`el.style.cssText`) below; the page's stylesheets and scripts stay 'self' only.
(() => {
  const B = window.faustianBridge;
  const path = (u) => String(u || "").replace(/^[a-z][a-z0-9+.-]*:\/\/[^/]*/i, "").slice(0, 300);
  document.addEventListener("securitypolicyviolation", (e) => {
    B.send("sys.log", {
      level: "warn",
      msg: `csp: ${e.effectiveDirective}`,
      data: { directive: e.effectiveDirective, source: path(e.sourceFile), line: e.lineNumber || 0,
        blocked: path(e.blockedURI), sample: String(e.sample || "").slice(0, 120) },
    });
  });
})();
(() => {
  // The tray (`attach-tray.js`, which comes first in this file) over the message box.
  const T = window.faustianAttachTray;
  const tray = T({
    place: () => {
      const composer = document.getElementById("composer");
      const input = document.getElementById("input");
      return composer && input ? { parent: composer, before: input } : null;
    },
    focus: () => document.getElementById("input"),
  });

  // Linux (sys.init's platform): the host reads the picture a paste did not give the page.
  let hostReadsPicture = false;
  const B = window.faustianBridge;
  // The name the host's pane gives a pasted picture, as WebKit names one it gives a page.
  const PASTED = "image.png";
  const readPasted = async () => {
    let r;
    try {
      r = await B.request("clip.readFiles", {}, 30000);
    } catch {
      return;
    }
    if (r && r.ok === true) {
      const files = (r.b && r.b.files) || [];
      if (files.length) tray.added({ files });
      return;
    }
    // Refused: no paste key of the user's (a menu's paste) says nothing; the limits say what
    // they say for a picture the page hands over.
    const code = r && r.err && r.err.msg;
    const why = code === "attachment_too_large" ? T.words().large(PASTED) : T.refusal(code);
    if (why) tray.note(why);
  };

  // For the message going out (compat's "send"): the files ready, taken from the box.
  // `note(text)`: why a message came back (chat.draft {note}), said beside the box.
  // `added(b)`: files picked with "+" or dropped on the island (attach.added), by path. A drop
  // the host took never reaches the page as `drop` or `dragleave`: the drop look ends here.
  Object.defineProperty(window, "faustianAttach", {
    value: Object.freeze({
      take: tray.take,
      note: tray.note,
      over: tray.over,
      added: (b) => {
        done();
        tray.added(b);
      },
      // sys.init's platform: on Linux the host reads a pasted picture.
      platform: (name) => {
        hostReadsPicture = name === "linux";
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
    if (!T.hasFiles(e.dataTransfer)) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
    if (e.type === "dragenter") {
      depth++;
      document.body.classList.add("dropping");
    } else if (e.type === "dragleave" && --depth <= 0) done();
  };
  for (const kind of ["dragenter", "dragover", "dragleave"]) window.addEventListener(kind, onDrag, true);
  window.addEventListener(
    "drop",
    (e) => {
      if (!T.hasFiles(e.dataTransfer)) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      done();
      tray.takeFiles(Array.from(e.dataTransfer.files || []));
    },
    true,
  );
  window.addEventListener(
    "paste",
    (e) => {
      const dt = e.clipboardData;
      if (!dt || !dt.files || !dt.files.length) {
        if (hostReadsPicture) readPasted();
        return;
      }
      e.stopImmediatePropagation();
      if (!dt.getData("text/plain")) e.preventDefault();
      tray.takeFiles(Array.from(dt.files));
    },
    true,
  );

  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };

  // A sent message's attachments (its user item's `attachments`, the hub's): a chip each under
  // its text, put again whenever v2 paints the item anew; one in the chat's folder (a copy the
  // hub made in its .faustian/attachments, too) by its path from it after an "@", as v2 put it
  // in the message.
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
        chip.append(el("span", "fa-chip-ic", a.kind === "image" ? "▣" : "▤"), el("span", "fa-chip-nm", typeof a.rel === "string" && a.rel ? `@${a.rel}` : a.name || ""));
        row.append(chip);
      }
      node.append(row);
    }
  };
  // Where an edit stands in its file, told to v2's skin (chat-skin.js) as v2's shell told it: a
  // `{ faustianSkin: { op: "info", lines } }` message from the page's parent (this window in an
  // island), "<item>|<diff>" to the edit's first line, which the skin numbers its lines from.
  // The line is the tool call's `locations` for the edit's file, as the agent said it (the
  // shell's review panel reads the same, fa-shell-pane `edit_lines`); a new file's is 1. An edit
  // whose line is not said is drawn with no numbers.
  // Told in the same update, before v2 draws it: this listener comes before chat.js's and the
  // skin's (this file runs first), and the skin's message is dispatched at once, as from the
  // parent, not posted (a posted one came a task later, after the change was drawn without
  // numbers: drive.rs:1659:9 on macOS, run 52426279792). So a change is numbered when first
  // drawn.
  const starts = {};
  let startsSaid = "{}";
  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || (d.type !== "update" && d.type !== "earlier") || !Array.isArray(d.items)) return;
    for (const it of d.items) {
      if (!it || typeof it.id !== "string" || !Array.isArray(it.diffs)) continue;
      const at = Array.isArray(it.locations) ? it.locations : [];
      it.diffs.forEach((df, k) => {
        const loc = df && at.find((l) => l && l.path === df.path && Number.isInteger(l.line) && l.line > 0);
        const line = loc ? loc.line : df && !df.oldText ? 1 : 0;
        if (line) starts[`${it.id}|${k}`] = line;
        else delete starts[`${it.id}|${k}`];
      });
    }
    const now = JSON.stringify(starts);
    if (now === startsSaid) return;
    startsSaid = now;
    const info = { faustianSkin: { op: "info", lines: { ...starts }, phones: false } };
    window.dispatchEvent(new MessageEvent("message", { data: info, origin: location.origin, source: window }));
  });
  // Nothing opens a file yet (chat-pane.css hides "Kodda aç"): a change too long to draw says
  // only that, not v2's "Uzun bir değişiklik: Kodda aç.".
  const LONG = "Uzun bir değişiklik: Kodda aç.";
  const long = () => {
    for (const gap of document.querySelectorAll("#log .diff .lines.skin > .gap:only-child")) {
      if (gap.textContent === LONG) gap.textContent = "Uzun bir değişiklik.";
    }
  };
  const watch = () => {
    const log = document.getElementById("log");
    if (log) new MutationObserver(() => { mark(); long(); }).observe(log, { childList: true, subtree: true });
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
// The log follows its end while the user is at it. v2 keeps the log at its end only as it draws
// (when it was within 80 px of it); what is drawn after that (a line written into the log by
// another script, a turn's last line that grew) or a log made shorter (the message box below it,
// #dock, grown) left its last lines, a stopped turn's "Devam et", below its bottom, out of
// reach. Here the log goes to its end again on any such change while it was at it (within 80 px,
// as v2 says): measured with the log's height before the change and where it is scrolled now, so
// a scroll away from the end (the user's, the page's to show a card, or a new page put back
// where the chat's last page was) is not undone.
(() => {
  const keep = () => {
    const log = document.getElementById("log");
    if (!log) return;
    let high = log.scrollHeight;
    let seen = log.clientHeight;
    const note = () => {
      high = log.scrollHeight;
      seen = log.clientHeight;
    };
    log.addEventListener("scroll", note, { passive: true });
    // A new page put back where the chat's last page was (chat.update's view): v2 scrolls it
    // there as it draws, before the scroll event says so; from here on that is where it is.
    document.addEventListener("fa-log-placed", note);
    const follow = () => {
      const was = high - log.scrollTop - seen;
      if (was < 80 && log.scrollHeight - log.scrollTop - log.clientHeight > 0) log.scrollTop = log.scrollHeight;
      note();
    };
    new MutationObserver(follow).observe(log, { childList: true, subtree: true, characterData: true });
    if (typeof ResizeObserver === "function") new ResizeObserver(follow).observe(log);
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", keep, { once: true });
  else keep();
})();
// macOS 15's WebKit keeps the style it worked out for an element (v2 lays a menu out at once to
// place it) though the element's own style changes after: a running subagent's mark stayed the
// menu's accent, not green, in a window shown or not. Taken out of the layout and put back once,
// the element is styled again; the ones set in one go are taken out together. Only a style the
// CSP left unused is: one the page set itself through the CSSOM (the message box's height as it
// is typed in, the root's accent) is in use already, and an element that holds the focus or the
// log is never taken out (its caret and scroll stay).
(() => {
  const restyled = new WeakMap();
  const restyle = (el, again) => {
    const text = el.getAttribute("style");
    if (text === null || restyled.get(el) === text) return;
    if (el.style.cssText !== text) {
      el.style.cssText = text;
      again.push(el);
    }
    restyled.set(el, el.getAttribute("style"));
  };
  const keeps = (el) => {
    const log = document.getElementById("log");
    return el === document.documentElement || el === document.body
      || el.contains(document.activeElement) || (log !== null && el.contains(log));
  };
  const drawAgain = (all) => {
    const again = all.filter((el) => !keeps(el));
    if (!again.length) return;
    const was = again.map((el) => [el.style.getPropertyValue("display"), el.style.getPropertyPriority("display")]);
    for (const el of again) el.style.setProperty("display", "none");
    void document.documentElement.offsetWidth;
    again.forEach((el, i) => {
      if (was[i][0]) el.style.setProperty("display", was[i][0], was[i][1]);
      else el.style.removeProperty("display");
      // Setting the style rewrites the attribute; that change is ours, not a new style.
      restyled.set(el, el.getAttribute("style"));
    });
  };
  const walk = (node, again) => {
    if (node.nodeType !== 1) return;
    if (node.hasAttribute("style")) restyle(node, again);
    for (const el of node.querySelectorAll("[style]")) restyle(el, again);
  };
  new MutationObserver((records) => {
    const again = [];
    for (const r of records) {
      if (r.type === "attributes") restyle(r.target, again);
      else for (const n of r.addedNodes) walk(n, again);
    }
    drawAgain(again);
  }).observe(document.documentElement, { subtree: true, childList: true, attributes: true, attributeFilter: ["style"] });
  const again = [];
  walk(document.documentElement, again);
  drawAgain(again);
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
  // Faustian's automatic approval lets the agent act without asking: turning it on asks first,
  // in a dialog over the page (Escape or "Vazgeç": no). Whether the user said yes.
  const askAutoApprove = () => new Promise((resolve) => {
    const W = (window.STR && window.STR.lang) === "en"
      ? {
          title: "Approve permissions automatically?",
          text: "This chat's agent will run commands and change files without asking you: Faustian answers \"allow once\" to every permission question. You can turn it off from the mode menu at any time.",
          yes: "Approve automatically",
          no: "Cancel",
        }
      : {
          title: "İzinler otomatik onaylansın mı?",
          text: "Bu sohbetin ajanı sana sormadan komut çalıştıracak ve dosyaları değiştirecek: Faustian her izin sorusuna \"bir kez izin ver\" diyecek. Kip menüsünden istediğin an kapatabilirsin.",
          yes: "Otomatik onayla",
          no: "Vazgeç",
        };
    const d = document.createElement("dialog");
    d.className = "fa-confirm";
    d.setAttribute("aria-labelledby", "fa-confirm-title");
    d.setAttribute("aria-describedby", "fa-confirm-text");
    const h = document.createElement("h2");
    h.id = "fa-confirm-title";
    h.textContent = W.title;
    const p = document.createElement("p");
    p.id = "fa-confirm-text";
    p.textContent = W.text;
    const row = document.createElement("div");
    row.className = "fa-confirm-btns";
    const button = (text, cls, value) => {
      const b = document.createElement("button");
      b.type = "button";
      b.className = cls;
      b.dataset.answer = value;
      b.textContent = text;
      b.addEventListener("click", () => d.close(value));
      return b;
    };
    const no = button(W.no, "btn", "no");
    row.append(no, button(W.yes, "btn pri", "yes"));
    d.append(h, p, row);
    d.addEventListener("close", () => {
      d.remove();
      resolve(d.returnValue === "yes");
    });
    document.body.append(d);
    d.showModal();
    no.focus();
  });
  const same = {
    rendered: (m) => ({ items: m.items, drawn: m.drawn, ms: m.ms }),
    // Where the log is scrolled to and what is opened, for the chat's next page (the pane keeps
    // it: fa-chat-pane views.rs); the draft goes as chat.draft.
    view: (m) => {
      const v = { anchor: String(m.anchor || ""), offset: Number(m.offset) || 0, atBottom: m.atBottom === true };
      if (Number.isFinite(m.scrollTop)) v.scrollTop = m.scrollTop;
      if (Array.isArray(m.opened)) v.opened = m.opened.filter((id) => typeof id === "string" && id && id.length <= 160).slice(0, 500);
      if (typeof m.sub === "string" && m.sub) v.sub = m.sub;
      return v;
    },
    decide: (m) => ({ item: String(m.item), option: String(m.option) }),
    unqueue: (m) => ({ index: m.index }),
    steerQueued: (m) => ({ index: m.index }),
    showSubagent: (m) => ({ item: String(m.item) }),
    handover: (m) => (m.account ? { account: String(m.account) } : {}),
    restart: () => ({}),
    mcpRefresh: () => ({}),
    openHandedFrom: () => ({}),
    openFrom: (m) => ({ item: String(m.item) }),
    balanceFree: (m) => ({ item: String(m.item) }),
    balanceOther: (m) => ({ item: String(m.item), account: String(m.account) }),
    signin: (m) => ({ item: String(m.item), accept: m.accept === true }),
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
        // "Tarayıcıda aç" opens the default browser (the menu has no "Önizlemede aç": the app
        // has no preview beside the chat); the host opens only http and https.
        if (m.how === "copy") toClipboard(m.url);
        else B.send("link.open", { url: String(m.url || ""), where: "browser" });
        return;
      case "send": {
        // With the images added to the message box (above), ready by now.
        const A = window.faustianAttach;
        B.send("chat.send", { text: String(m.text || ""), attachments: A ? A.take() : [], mode: "steer" });
        // v2 empties the box before it posts: what is saved is empty again.
        keepDraft();
        sayLength();
        return;
      }
      case "cancel":
        B.send("chat.cancel", {});
        return;
      // The composer's "+": the host opens the system's file picker; what is picked comes back
      // as attach.added (below), by path.
      case "attach":
        B.send("attach.pick", {});
        return;
      case "continueTurn":
        B.send("chat.send", { text: "Devam et", attachments: [], mode: "queue" });
        return;
      case "option":
        B.send("chat.option", { key: String(m.id), value: m.value });
        return;
      case "autoApprove":
        if (autoApprove) B.send("chat.autoApprove", { on: false });
        else askAutoApprove().then((yes) => yes && B.send("chat.autoApprove", { on: true, confirmed: "yes" }));
        return;
      case "earlier":
        B.request("chat.fetchEarlier", { before: String(m.before), count: clamp(m.n, 1, 200) }, 30000).then(
          (r) => {
            const items = (r.ok && r.b && r.b.items) || [];
            noteHosts(items);
            deliverAfter({ type: "earlier", ok: r.ok === true, items });
            signinHosts();
          },
          () => deliverAfter({ type: "earlier", ok: false, items: [] }),
        );
        return;
      default:
        // A container's shell is the shell page's alone (xssa3k): a chat's page shows what an
        // agent wrote, so none opens from here. Refused, with why, in the window's log.
        if (m.type === "areaMsg" && m.msg && m.msg.op === "dockerShell") {
          B.send("sys.log", {
            level: "warn",
            msg: "chat-compat: dockerShell refused: a container's shell opens only from the shell page, not from a chat",
          });
          return;
        }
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
    // The agent's own colour (`agentColor`, the list's), else its account's.
    const color = [meta.agentColor, acc.color].find((c) => HEX.test(c || "")) || "";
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
  // macOS 15's WebKit leaves a notice already laid out with its old style when the mark is
  // added (still small, faint, without the padding: v2's rules for a notice win though the
  // mark's rule is the more specific); a new element, or one drawn again, gets the rule. So a
  // notice whose mark changed is taken out of the layout and put back once.
  let failed = false;
  const restyle = (n) => {
    const was = n.style.display;
    n.style.display = "none";
    void n.offsetWidth;
    n.style.display = was;
  };
  const markFailed = () => {
    const log = document.getElementById("log");
    if (!log) return;
    const notices = log.querySelectorAll(":scope > .notice");
    notices.forEach((n, i) => {
      const on = failed && i === notices.length - 1;
      if (n.classList.contains("fa-failed") !== on) {
        n.classList.toggle("fa-failed", on);
        restyle(n);
      }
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
  // A right click: v2's chat-clip.js takes it for the editor's menu, which v2's shell drew over
  // the chat's frame (`op: "menu"`); nothing here draws one, so it would leave no menu at all.
  // Until the app has its own, the right click is the web view's (the system's menu: copy the
  // selection, look it up). Caught at the window before chat-clip's listener on the document.
  window.addEventListener("contextmenu", (e) => e.stopPropagation(), true);
  // The work mode button only when the chat's agent offers a mode (none before it runs) or
  // Faustian's automatic approval is on (the button says so, and its menu turns it off), the
  // commands button only when it named commands.
  document.documentElement.classList.add("fa-no-mode", "fa-no-commands");
  // A streaming turn sends an update for each piece of the agent's answer (tens a second), and
  // v2 paints the whole growing message again for each one (its markdown, its copy buttons) with
  // the bar, then the page's watchers run: the web view's memory grew by megabytes a turn and was
  // not given back. Updates that are not the whole chat are put together here and given to v2 at
  // most once every UPDATE_MS: each item as it last came, the last meta and order, what came
  // before the first counted up; an ask that comes once (`pickAccount`, `revealItem`) is kept for
  // when they go. A state of the chat (at work, asking, done) that would be joined away before it
  // was ever drawn goes first, alone, UPDATE_MS before the rest: a turn that ran is drawn and said
  // to have run (a11y.js tells its end only then), however fast it ended. The whole chat, and
  // anything else given to v2, goes at once, after what waits.
  const UPDATE_MS = 100;
  let batches = [];
  let timer = 0;
  let shown = { state: undefined, order: null }; // the chat's state and order as v2 last got them
  const join = (a, b) => {
    const items = a.items.slice();
    const at = new Map(items.map((it, i) => [it && it.id, i]));
    for (const it of Array.isArray(b.items) ? b.items : []) {
      const i = at.get(it && it.id);
      if (i === undefined) {
        at.set(it && it.id, items.length);
        items.push(it);
      } else items[i] = it;
    }
    const meta = b.meta || a.meta;
    return { ...a, ...b, meta, items, earlier: (a.earlier || 0) + (b.earlier || 0) };
  };
  // An MCP sign-in card says where its page is, by host only (the hub keeps the address), so
  // the user sees where "Giriş yap" goes before choosing; v2's card names the server only. One
  // whose page is gone (its agent ended, or the hub started again: state expired, which v2 has
  // no words for) says so and how to go on. Put in after v2 draws, in the same update.
  const hosts = new Map();
  const expired = new Set();
  const noteHosts = (items) => {
    for (const it of Array.isArray(items) ? items : []) {
      if (!it || it.kind !== "signin") continue;
      if (typeof it.host === "string" && it.host) hosts.set(it.id, it.host);
      if (it.state === "expired") expired.add(it.id);
      else expired.delete(it.id);
    }
  };
  const signinHosts = () => {
    if (!hosts.size && !expired.size) return;
    const en = (window.STR && window.STR.lang) === "en";
    for (const node of document.querySelectorAll("#log > [data-id]")) {
      const id = node.dataset.id;
      const head = (hosts.has(id) || expired.has(id)) && node.querySelector(".perm > .head");
      if (!head) continue;
      if (hosts.has(id) && !node.querySelector(".fa-signin-host")) {
        const line = document.createElement("div");
        line.className = "dec fa-signin-host";
        line.textContent = (en ? "Sign-in page: " : "Giriş sayfası: ") + hosts.get(id);
        head.after(line);
      }
      const last = node.querySelector(".perm > .dec:last-child");
      if (expired.has(id) && last && !last.textContent) {
        last.classList.add("fa-signin-expired");
        last.textContent = en ? "Expired; try again with /mcp." : "Süresi doldu; /mcp ile yeniden dene.";
      }
    }
  };
  const show = (b) => {
    noteHosts(b.items);
    if (b.meta) {
      autoApprove = !!b.meta.autoApprove;
      const options = Array.isArray(b.meta.options) ? b.meta.options : [];
      document.documentElement.classList.toggle("fa-no-mode", !autoApprove && !options.some((o) => o && o.category === "mode"));
      const commands = Array.isArray(b.meta.commands) ? b.meta.commands : [];
      document.documentElement.classList.toggle("fa-no-commands", commands.length === 0);
      failed = b.meta.state === "failed";
      drawAgent(b.meta);
    }
    const { asks, ...update } = b;
    if (b.meta) shown.state = b.meta.state;
    if (Array.isArray(b.order)) shown.order = b.order;
    deliver({ type: "update", ...update });
    if (update.full && update.view) document.dispatchEvent(new Event("fa-log-placed"));
    markFailed();
    headFolds();
    signinHosts();
    // The shell's "Devret" (and "Başka hesapla"): the account pill's menu, drawn just now, opens
    // for the user to pick from; a pill with no account to offer stays shut.
    if (asks && asks.pickAccount) {
      const pill = document.querySelector('[data-act="account"]');
      if (pill && !pill.disabled) pill.click();
    }
    if (asks && typeof asks.revealItem === "string") reveal(asks.revealItem);
  };
  const flushOne = () => {
    timer = 0;
    const b = batches.shift();
    if (b) show(b);
    if (batches.length) timer = setTimeout(flushOne, UPDATE_MS);
  };
  const flush = () => {
    clearTimeout(timer);
    timer = 0;
    const all = batches;
    batches = [];
    for (const b of all) show(b);
  };
  const deliverAfter = (data) => {
    flush();
    deliver(data);
  };
  B.on("chat.update", (env) => {
    const b = { ...(env.b || {}) };
    if (!Array.isArray(b.items)) b.items = [];
    const meta = b.meta || {};
    const asks = { pickAccount: !!meta.pickAccount, revealItem: typeof meta.revealItem === "string" ? meta.revealItem : null };
    if (b.full) {
      flush();
      show({ ...b, asks });
      return;
    }
    const last = batches[batches.length - 1];
    if (!last) batches.push({ ...b, asks });
    else {
      const prev = batches.length > 1 ? batches[batches.length - 2] : null;
      const before = prev ? (prev.meta || {}).state : shown.state;
      const order = (prev && Array.isArray(prev.order) && prev.order) || shown.order;
      const unseen = last.meta && b.meta && last.meta.state !== b.meta.state && last.meta.state !== before;
      const joined = join(last, b);
      joined.asks = { pickAccount: last.asks.pickAccount || asks.pickAccount, revealItem: asks.revealItem || last.asks.revealItem };
      if (unseen && order) {
        // The chat as drawn, in the state it would skip; what came with it waits with the rest.
        batches[batches.length - 1] = { meta: last.meta, order, items: [], asks: { pickAccount: false, revealItem: null } };
        batches.push(joined);
      } else batches[batches.length - 1] = joined;
    }
    if (!timer) timer = setTimeout(flushOne, UPDATE_MS);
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
  B.on("chat.insert", (env) => {
    noteHosts(env.b && env.b.items);
    deliverAfter({ type: "insert", ...env.b });
    signinHosts();
    keepDraft();
    sayLength();
  });
  B.on("attach.added", (env) => {
    if (window.faustianAttach) window.faustianAttach.added(env.b);
  });
  B.on("chat.draft", (env) => {
    const { note, ...draft } = env.b || {};
    deliverAfter({ type: "draft", ...draft });
    keepDraft();
    if (typeof note === "string" && note && window.faustianAttach) window.faustianAttach.note(note);
    sayLength();
  });
  // chat.draftMax: the most characters a message may have (null until the host says it). The
  // hub counts characters (code points), not UTF-16 units: a text no longer in units than the
  // most is never longer in characters, so only a longer one is counted again.
  let draftMax = null;
  const lengthOf = (text) => (draftMax !== null && text.length > draftMax ? [...text].length : text.length);
  function sayLength() {
    if (!window.faustianAttach || draftMax === null) return;
    const n = lengthOf(draftNow());
    if (n <= draftMax) return window.faustianAttach.over("");
    const en = window.STR ? window.STR.lang === "en" : !(document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
    window.faustianAttach.over(
      en
        ? `The message has ${n} characters; it may have at most ${draftMax} (setting: chat.draftMax).`
        : `Mesaj ${n} karakter; en çok ${draftMax} karakter olabilir (ayar: chat.draftMax).`,
    );
  }
  B.on("chat.limits", (env) => {
    const most = env.b && env.b.draftMax;
    if (!Number.isInteger(most) || most < 1) return;
    draftMax = most;
    sayLength();
  });
  // sys.stateSave is at most 64 KB as JSON: 15 000 characters stay under it whatever they are.
  // A longer draft is not cut short there: the frozen page's state then carries none, and the
  // whole draft comes back from the pane's disk copy (chat.draft, up to chat.draftMax's most),
  // which the next page gets when its box is empty.
  const DRAFT_MAX = 15000;
  const saved = (text) => (text.length <= DRAFT_MAX ? text : "");
  const box = () => document.getElementById("input");
  const draftNow = () => {
    const input = box();
    return input ? String(input.value) : "";
  };
  B.on("sys.visibility", (env) => {
    if (!env.b || env.b.state !== "freezing") return;
    kept = draftNow();
    // The pane's copy first: the web view goes once the state came.
    toDisk(kept);
    B.send("sys.stateSave", { data: { draft: saved(kept) } });
  });
  // The box goes to the host as chat.draft {text} too, which the pane keeps on disk
  // (fa_chat_pane::drafts), so a crash or a quit loses no typing: 1 s after the last change,
  // at once when the box empties (sent, cleared) or loses focus.
  const DISK_MS = 1000;
  let onDisk = null;
  let diskTimer = 0;
  function toDisk(text) {
    clearTimeout(diskTimer);
    diskTimer = 0;
    if (text === onDisk) return;
    onDisk = text;
    // At most chat.draftMax's most (the bridge's chat.draft): no message may be longer.
    B.send("chat.draft", { text: text.slice(0, 1000000) });
  }
  // The half-typed message is saved as it changes too (typed, sent, put back), not only on a
  // freeze: a page whose web content process ended is loaded again (fa-island-host), and its
  // sys.init.state brings back what was saved last. At once, not after a pause: a freeze takes
  // the web view once something is saved, so what was saved must be the box as it is.
  let kept = null;
  function keepDraft() {
    if (!live) return;
    const now = draftNow();
    if (now === kept || (kept === null && !now)) return;
    kept = now;
    B.send("sys.stateSave", { data: { draft: saved(now) } });
    // Empty, or too long for the state (only the pane's copy has it then): to the pane at once.
    if (!now || !saved(now)) toDisk(now);
    else {
      clearTimeout(diskTimer);
      diskTimer = setTimeout(() => toDisk(draftNow()), DISK_MS);
    }
  }
  document.addEventListener("input", (e) => {
    if (e.target && e.target.id === "input") {
      keepDraft();
      sayLength();
    }
  }, true);
  document.addEventListener("blur", (e) => {
    if (e.target && e.target.id === "input" && diskTimer) toDisk(draftNow());
  }, true);
  // Hello at once (the host takes nothing of the page before it: the focus script's first
  // report comes next), but its answer is taken only once every script of the page has run
  // (DOMContentLoaded): v2's scripts after this one (chat.js, chat-skin.js, chat-clip.js)
  // listen for messages from their first run, and the page's scripts are classic ones, run in
  // order as the page is read, DOMContentLoaded after the last. The host sends the page
  // nothing else before its sys.ready (the pane posts only after it), which comes after the
  // answer is taken. Taken at once, the answer could come between two of v2's scripts
  // (WebView2 runs the host's script while the page waits for its next file) and what it
  // brought (the frozen page's draft, then the chat itself) went to no one: the box then got
  // the pane's disk copy, up to a second older (drive.rs:7845:9 on Windows, run 52352027432).
  const loaded = new Promise((done) => {
    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", () => done(), { once: true });
    else done();
  });
  Promise.all([B.hello({ kind: "chat", page: "fa-chat-pane-0.1.0", caps: [] }), loaded]).then(
    ([init]) => {
      live = true;
      if (window.faustianAttach) window.faustianAttach.platform(init && init.platform);
      const saved = init && init.state && init.state.draft;
      if (typeof saved === "string" && saved) {
        kept = saved;
        deliver({ type: "draft", text: saved });
      }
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
