"use strict";
// The shown chat's MCP servers (98k3ly; design/app/screens/ajanlar.js's mcp states), in its head:
// a chip after "Bağlam N%", "MCP N" (the servers that go to its agent), with a dot and its words
// for the ear when one did not start or waits for a sign-in; it never gets shorter
// (`fa-hc-whole`), and folds into the head's "+N" with the others (team.js). Clicked, it opens
// the chat's panel under it: each server with where it is from and how it stands for this chat,
// a switch for the ones this chat may take or leave (`mcpSet {chat, key, on}`, the hub's
// `chat.mcpSet`), "Araçları yenile" (`mcpRefresh {chat}`, `chat.mcpRefresh`) and "Ayarlar › MCP
// sunucuları". A choice the agent cannot take now says it waits for the turn ("Tur bitince
// geçerli"); an agent that cannot take up its session again says the chat cannot change them
// (`mcp_no_reload`). Tab goes round inside it; Escape closes it and the keyboard goes back to
// the chip. The data is the
// pane's `areaData.mcp` (`chat.mcp`'s answer, read again as the chat's state changes); a server's
// key is all that is sent, never a setting of it. Its words are in the page's language.
(() => {
  const F = window.faustianShell;
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? {
        chip: "MCP ",
        chipTip: "Bu sohbetin MCP sunucuları",
        failed: (n) => `${n} sunucu başlamadı`,
        signIn: (n) => `${n} sunucu giriş bekliyor`,
        title: "MCP sunucuları",
        close: "Kapat",
        kindCommand: "Komut",
        kindAddress: "Adres",
        sources: {
          builtin: "Faustian'ın kendisi",
          faustian: "Faustian'da eklendi",
          mcpjson: "Projenin .mcp.json'u",
          claude: "Claude ayarları",
          codex: "Codex ayarları",
          gemini: "Gemini ayarları",
        },
        project: (p) => `${p} projesinde`,
        running: "çalışıyor",
        given: "verildi",
        onlyChats: "Yalnız izin verilen sohbetlere",
        notGiven: "bu sohbete verilmedi",
        offHere: "bu sohbette kapalı",
        takenHere: "bu sohbetten çıkarıldı",
        offAll: "Ayarlar'da kapalı, hiçbir sohbete verilmiyor",
        same: "Aynı adlı başka bir sunucu önce geliyor",
        account: "Bu sohbetin hesabına verilmiyor",
        unusable: "Bu ajan bu türden bir adrese bağlanmıyor",
        missing: "komutu bulunamadı",
        nativeTag: "Kendisi okuyor",
        nativeHint: (tool) => `${tool || "Ajanın aracı"} kendisi okuyor; onun ayarında kapatılır.`,
        failedTag: "Başlamadı",
        failedHint: "Düzeltince Araçları yenile ile yeniden dene.",
        signInWords: {
          needed: "giriş gerekiyor",
          ask: "giriş kartı sohbette",
          waiting: "giriş bekleniyor",
          done: "giriş yapıldı",
          skipped: "giriş atlandı",
          expired: "giriş kartının süresi doldu",
        },
        signInHint: "Giriş sohbetteki kartla yapılır.",
        afterTurn: "Tur bitince geçerli",
        give: (n) => `${n}: bu sohbete ver`,
        toSettings: "Ayarlar'da aç",
        lockedTitle: "Bu sohbette değiştirilemez.",
        lockedWhy: "Ajan oturumunu yeniden açamıyor; sunucular değişirse konuşma kaybolur. Yeni bir sohbet Ayarlar'daki gibi alır.",
        waitTitle: "Tur bitince geçerli.",
        waitWhy: {
          running: "Ajan çalışıyor; tur bitince oturumunu kaldığı yerden yeniden açar. Yazdığın taslak kalır.",
          permission: "Ajan senden bir izin bekliyor; cevaplanınca oturumunu kaldığı yerden yeniden açar. Yazdığın taslak kalır.",
          other: "Ajan boşa çıkınca oturumunu kaldığı yerden yeniden açar. Yazdığın taslak kalır.",
        },
        now: "Ajan oturumunu kaldığı yerden yeniden açıyor. Yazdığın taslak kalır.",
        next: "Ajanın bir sonraki oturumunda geçerli.",
        refreshed: "Sunuculara yeniden bağlanıyor; yeni araçlar bir sonraki mesajda görünür.",
        refreshQueued: "Tur bitince sunuculara yeniden bağlanır.",
        notRead: (e) => `Okunamadı: ${e}`,
        reading: "Okunuyor…",
        none: "Bu sohbete verilecek bir sunucu yok.",
        refresh: "Araçları yenile",
        settings: "Ayarlar › MCP sunucuları",
      }
    : {
        chip: "MCP ",
        chipTip: "This chat's MCP servers",
        failed: (n) => `${n} server${n === 1 ? "" : "s"} did not start`,
        signIn: (n) => `${n} server${n === 1 ? "" : "s"} waiting for a sign-in`,
        title: "MCP servers",
        close: "Close",
        kindCommand: "Command",
        kindAddress: "Address",
        sources: {
          builtin: "Faustian's own",
          faustian: "Added in Faustian",
          mcpjson: "The project's .mcp.json",
          claude: "Claude settings",
          codex: "Codex settings",
          gemini: "Gemini settings",
        },
        project: (p) => `In ${p}`,
        running: "running",
        given: "given",
        onlyChats: "Only to the chats it is given to",
        notGiven: "not given to this chat",
        offHere: "off in this chat",
        takenHere: "taken from this chat",
        offAll: "off in the Settings, given to no chat",
        same: "Another server of the same name comes first",
        account: "Not given to this chat's account",
        unusable: "This agent does not connect to such an address",
        missing: "command not found",
        nativeTag: "Reads it itself",
        nativeHint: (tool) => `${tool || "The agent's tool"} reads it itself; it is turned off in its own settings.`,
        failedTag: "Did not start",
        failedHint: "Once fixed, try again with Refresh tools.",
        signInWords: {
          needed: "needs a sign-in",
          ask: "sign-in card in the chat",
          waiting: "waiting for the sign-in",
          done: "signed in",
          skipped: "sign-in skipped",
          expired: "the sign-in card expired",
        },
        signInHint: "The sign-in is done on the card in the chat.",
        afterTurn: "After the turn",
        give: (n) => `${n}: give to this chat`,
        toSettings: "Open in Settings",
        lockedTitle: "Cannot be changed in this chat.",
        lockedWhy: "Its agent cannot take its session up again; if the servers changed, the conversation would be lost. A new chat takes them as the Settings say.",
        waitTitle: "Applies after the turn.",
        waitWhy: {
          running: "The agent is working; when the turn ends it takes its session up again where it was. Your draft stays.",
          permission: "The agent waits for your permission; once answered it takes its session up again where it was. Your draft stays.",
          other: "Once the agent is at rest it takes its session up again where it was. Your draft stays.",
        },
        now: "The agent takes its session up again where it was. Your draft stays.",
        next: "Applies from the agent's next session.",
        refreshed: "Connecting to the servers again; new tools show from the next message.",
        refreshQueued: "Connects to the servers again after the turn.",
        notRead: (e) => `Could not be read: ${e}`,
        reading: "Reading…",
        none: "No server to give to this chat.",
        refresh: "Refresh tools",
        settings: "Settings › MCP servers",
      };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };
  const post = (msg) => {
    if (F) F.post({ type: "areaMsg", area: "ajanlar", msg });
  };

  // `areaData.mcp` (null: not read, or another chat's) and the chat shown.
  let view = null;
  let shown = null;
  // The chat rows (`chats`): the shown one's tool, by its name ("Claude Code").
  let chats = [];
  const toolName = () => {
    const c = chats.find((x) => x && x.id === shown);
    return c && typeof c.toolName === "string" && c.toolName ? c.toolName : "";
  };
  // The open panel, and the button it came from (the chip, or "+N" it is folded into).
  let panel = null;
  let from = null;

  const servers = () => (view && Array.isArray(view.servers) ? view.servers : []);
  // Goes to this chat's agent: given to it, or read by its tool itself.
  const goes = (r) => r.status === "given" || r.status === "native";
  const failed = (r) => r.status === "given" && r.failed === true;
  const waitsSignIn = (r) => r.status === "given" && ["needed", "ask", "waiting", "expired"].includes(r.signIn);
  // The chat may give it or take it here: one the Settings give it, or keep for the chats it is
  // given to; one whose command is not found as well (fixed, it starts).
  const switchable = (r) => r.status === "given" || r.status === "chat" || r.status === "missing";
  // Its choice waits for the agent: the session has it otherwise.
  const waits = (r) => view && view.pending === true && view.agent === true && switchable(r) && r.on !== r.running;

  // What the dot says: none, or "1 sunucu başlamadı, 1 sunucu giriş bekliyor".
  const warning = () => {
    const f = servers().filter(failed).length;
    const s = servers().filter(waitsSignIn).length;
    return [f ? W.failed(f) : "", s ? W.signIn(s) : ""].filter(Boolean).join(", ");
  };

  // The button the panel hangs from: the chip, or the "+N" it is folded into.
  const anchor = () => {
    const chip = document.querySelector("#root .ajan .chead .fa-mcp");
    if (chip && !chip.hidden && chip.getClientRects().length) return chip;
    const more = document.querySelector("#root .ajan .chead .fa-hc-more");
    return more && !more.hidden && more.getClientRects().length ? more : chip;
  };

  const close = (back) => {
    if (!panel) return;
    panel.remove();
    panel = null;
    from = null;
    putChip();
    if (back) {
      const to = anchor();
      if (to) to.focus();
    }
  };

  // The chip, after "Bağlam N%" in the head's chips (team.js's `.fa-hchips`); none while the
  // chat has no server or is not read. Only what differs is written: this runs on every draw.
  const putChip = () => {
    const box = document.querySelector("#root .ajan .chead > .row:first-child > .fa-hchips");
    let chip = document.querySelector("#root .ajan .chead .fa-mcp");
    if (!box || !view || !servers().length) {
      if (chip) chip.remove();
      return;
    }
    if (!chip || chip.parentElement !== box) {
      if (chip) chip.remove();
      chip = el("button", "chip link fa-mcp fa-hc-whole");
      chip.type = "button";
      chip.setAttribute("aria-haspopup", "dialog");
      chip.addEventListener("click", () => (panel ? close(true) : open()));
    }
    // After "Bağlam N%", else first; before "+N" in any case.
    const ctx = box.querySelector(":scope > .fa-ctx");
    const want = ctx ? ctx.nextElementSibling : box.firstElementChild;
    if (want !== chip) box.insertBefore(chip, want);
    const n = String(servers().filter(goes).length);
    const warn = warning();
    const b = chip.querySelector(":scope > b");
    const said = chip.querySelector(":scope > .fa-sr");
    if (!b || b.textContent !== n || (said ? said.textContent : "") !== (warn ? `, ${warn}` : "")) {
      chip.textContent = "";
      chip.append(document.createTextNode(W.chip), el("b", null, n));
      if (warn) {
        const dot = el("span", "fa-mcp-dot");
        dot.setAttribute("aria-hidden", "true");
        const sr = el("span", "fa-sr", `, ${warn}`);
        sr.dataset.faSaid = "";
        chip.append(dot, sr);
      }
    }
    const tip = warn ? `${W.chipTip}\n${warn}` : W.chipTip;
    if (chip.title !== tip) chip.title = tip;
    const expanded = panel ? "true" : "false";
    if (chip.getAttribute("aria-expanded") !== expanded) chip.setAttribute("aria-expanded", expanded);
  };

  const toSettings = () => {
    close(false);
    window.dispatchEvent(new CustomEvent("faustian-settings", { detail: { section: "servers" } }));
    post({ op: "route", route: "settings" });
  };

  // One server's line: its name and kind, where it is from and how it stands for this chat,
  // and its switch when the chat may give it or take it.
  const line = (r, locked, busy) => {
    const li = el("li", "fa-mcp-row");
    li.dataset.server = r.key;
    const dot = el("span", `fa-mcp-st ${failed(r) ? "err" : goes(r) && r.running !== false ? "on" : waits(r) || waitsSignIn(r) ? "wait" : "off"}`);
    dot.setAttribute("aria-hidden", "true");
    const text = el("div", "fa-mcp-tx");
    const l1 = el("div", "fa-mcp-l1");
    l1.append(el("span", "fa-mcp-nm", r.name), el("span", "fa-mcp-tag", r.type === "stdio" ? W.kindCommand : W.kindAddress));
    if (r.status === "native") l1.append(el("span", "fa-mcp-tag info", W.nativeTag));
    if (failed(r)) l1.append(el("span", "fa-mcp-tag err", W.failedTag));
    if (waits(r)) l1.append(el("span", "fa-mcp-tag wait", W.afterTurn));
    const where = r.status === "native" ? null : r.source === "mcpjson" && r.scope ? W.project(String(r.scope).split(/[\\/]/).filter(Boolean).pop() || r.scope) : W.sources[r.source] || r.source;
    const how = (() => {
      switch (r.status) {
        case "given":
          return [r.onlyChats ? W.onlyChats : where, r.signIn ? W.signInWords[r.signIn] || r.signIn : r.running ? W.running : W.given];
        case "chat":
          return [r.onlyChats ? W.onlyChats : where, waits(r) ? W.takenHere : r.onlyChats ? W.notGiven : W.offHere];
        case "missing":
          return [where, W.missing];
        case "off":
          return [where, W.offAll];
        case "same":
          return [where, W.same];
        case "account":
          return [where, W.account];
        case "unusable":
          return [where, W.unusable];
        case "native":
          return [];
        default:
          return [where];
      }
    })();
    text.append(l1);
    if (how.length) text.append(el("div", "fa-mcp-meta", how.filter(Boolean).join(" · ")));
    if (r.status === "native") text.append(el("div", "fa-mcp-meta", W.nativeHint(toolName())));
    if (failed(r)) text.append(el("div", "fa-mcp-hint", W.failedHint));
    else if (waitsSignIn(r)) text.append(el("div", "fa-mcp-hint", W.signInHint));
    if (r.status === "off" || r.status === "account") {
      const go = el("button", "btn sm ghost fa-mcp-go", W.toSettings);
      go.type = "button";
      go.dataset.k = `mcp-settings:${r.key}`;
      go.addEventListener("click", toSettings);
      text.append(go);
    }
    li.append(dot, text);
    if (switchable(r)) {
      const sw = el("button", `fa-mcp-sw${r.on ? " on" : ""}`);
      sw.type = "button";
      sw.setAttribute("role", "switch");
      sw.setAttribute("aria-checked", r.on ? "true" : "false");
      sw.setAttribute("aria-label", W.give(r.name));
      sw.dataset.k = `mcp-on:${r.key}`;
      sw.disabled = locked || busy;
      sw.append(el("i"));
      sw.addEventListener("click", () => post({ op: "mcpSet", chat: view.chat, key: r.key, on: !r.on }));
      li.append(sw);
    }
    return li;
  };

  // A band at the panel's top: an icon, its first words bold, the rest after.
  const band = (cls, title, why, role) => {
    const b = el("div", `fa-mcp-band ${cls}`);
    if (role) b.setAttribute("role", role);
    const t = el("div");
    t.append(el("b", null, title), document.createTextNode(why ? ` ${why}` : ""));
    b.append(t);
    return b;
  };

  // The panel's inside, drawn again whenever its data changes; the keyboard stays where it was.
  const fill = () => {
    if (!panel) return;
    const had = panel.contains(document.activeElement) ? document.activeElement.dataset.k : null;
    panel.textContent = "";
    const head = el("div", "fa-mcp-h");
    const title = el("h2", null, W.title);
    title.id = "fa-mcp-title";
    // The chat's name, as its head says it.
    const nm = document.querySelector("#root .ajan .chead > .row:first-child > h1");
    const row = nm ? nm.textContent.trim() : "";
    const x = el("button", "fa-mcp-x");
    x.type = "button";
    x.dataset.k = "mcp-close";
    x.setAttribute("aria-label", W.close);
    x.textContent = "✕";
    x.addEventListener("click", () => close(true));
    head.append(title);
    if (row) head.append(el("span", "fa-mcp-chat", row));
    head.append(el("span", "grow"), x);
    panel.append(head);
    const locked = !!view && view.reloads === false;
    const busy = !!(view && view.busy);
    const note = view && view.note;
    if (locked) panel.append(band("halt", W.lockedTitle, W.lockedWhy));
    else if (view && view.pending === true) {
      const w = view.waitsFor === "running" || view.waitsFor === "permission" ? W.waitWhy[view.waitsFor] : W.waitWhy.other;
      panel.append(band("wait", W.waitTitle, w, "status"));
    }
    if (note && note.error) panel.append(band("halt", note.error, "", "alert"));
    else if (note && note.applies === "now") panel.append(band("ok", W.now, "", "status"));
    else if (note && note.applies === "next") panel.append(band("ok", W.next, "", "status"));
    else if (note && note.refresh) panel.append(band("ok", note.queued ? W.refreshQueued : W.refreshed, "", "status"));
    if (!view || (!Array.isArray(view.servers) && !view.error)) panel.append(el("p", "fa-mcp-quiet", W.reading));
    else if (view.error) {
      const e = el("p", "fa-mcp-quiet err", W.notRead(view.error));
      e.setAttribute("role", "alert");
      panel.append(e);
    } else if (!servers().length) panel.append(el("p", "fa-mcp-quiet", W.none));
    else {
      const list = el("ul", "fa-mcp-list");
      list.setAttribute("aria-labelledby", "fa-mcp-title");
      for (const r of servers()) list.append(line(r, locked, busy));
      panel.append(list);
    }
    const foot = el("div", "fa-mcp-f");
    const again = el("button", "btn sm fa-mcp-refresh", W.refresh);
    again.type = "button";
    again.dataset.k = "mcp-refresh";
    again.disabled = busy || !view || view.agent !== true;
    again.addEventListener("click", () => post({ op: "mcpRefresh", chat: view.chat }));
    const go = el("button", "btn sm ghost fa-mcp-go", W.settings);
    go.type = "button";
    go.dataset.k = "mcp-settings";
    go.addEventListener("click", toSettings);
    foot.append(again, el("span", "grow"), go);
    panel.append(foot);
    const back = had ? panel.querySelector(`[data-k="${CSS.escape(had)}"]`) : null;
    if (back && !back.disabled) back.focus();
    else if (had) x.focus();
  };

  // Under the button it came from, inside the window.
  const place = () => {
    if (!panel) return;
    const at = anchor();
    if (!at) return close(false);
    const r = at.getBoundingClientRect();
    const w = Math.min(440, window.innerWidth - 16);
    panel.style.width = `${w}px`;
    panel.style.left = `${Math.max(8, Math.min(r.left, window.innerWidth - w - 8))}px`;
    panel.style.top = `${r.bottom + 6}px`;
    panel.style.maxHeight = `${Math.max(160, window.innerHeight - r.bottom - 14)}px`;
  };

  const open = () => {
    close(false);
    panel = el("div", "fa-mcp-panel");
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-labelledby", "fa-mcp-title");
    panel.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close(true);
      } else if (e.key === "Tab") {
        // Tab stays in it (it sits on the body, outside the page's parts), as the head's menus.
        const all = [...panel.querySelectorAll("button")].filter((b) => !b.disabled && b.getClientRects().length);
        if (!all.length) return;
        const at = all.indexOf(document.activeElement);
        const to = e.shiftKey ? (at <= 0 ? all.length - 1 : at - 1) : at === all.length - 1 ? 0 : at + 1;
        e.preventDefault();
        e.stopPropagation();
        all[to].focus();
      }
    });
    document.body.append(panel);
    from = anchor();
    putChip();
    fill();
    place();
    // Its first switch, else its first button (its ✕).
    const first = panel.querySelector(".fa-mcp-sw:not(:disabled)") || panel.querySelector("button:not(:disabled)");
    if (first) first.focus();
  };

  document.addEventListener(
    "mousedown",
    (e) => {
      if (panel && !(e.target instanceof Element && (e.target.closest(".fa-mcp-panel") || e.target.closest(".fa-mcp") || e.target.closest(".fa-hc-more")))) close(false);
    },
    true,
  );
  window.addEventListener("resize", place);

  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || d.type !== "state" || !d.areaData) return;
    const now = typeof d.areaData.chat === "string" ? d.areaData.chat : null;
    if (Array.isArray(d.chats)) chats = d.chats;
    const route = d.areaData.route;
    const was = JSON.stringify(view);
    view = d.areaData.mcp && d.areaData.mcp.chat === now ? d.areaData.mcp : null;
    if (now !== shown || route !== "chat") close(false);
    shown = now;
    putChip();
    if (panel && JSON.stringify(view) !== was) fill();
  });

  // v2 draws the head again on every state: the chip is put back after each draw (team.js has
  // made the head's chips by then: its observer was made first).
  const watch = () =>
    new MutationObserver(() => {
      putChip();
      if (panel && from && !from.isConnected) {
        from = anchor();
        place();
      }
    }).observe(document.body, { childList: true, subtree: true });
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
