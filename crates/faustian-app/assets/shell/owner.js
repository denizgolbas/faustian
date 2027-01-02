// The owner card (98k3ly box 5, plan/19 §3 "Sahip kartı"; design/app/screens/sahip-karti.js):
// something from outside this window (the faustian command in the user's terminal, or an MCP
// client) asks to change the MCP servers the agents are given, and the hub asks the owner here,
// in the proven window only. The shell pane posts `shell.pageMsg {page: "owner", msg}` (a
// "faustian-page" event from compat.js):
//
//   {op: "cards", cards}       the open cards as the hub has them (at the start, after a reset,
//                              to a page made again)
//   {op: "card", card}         one card's `owner.card` event: `state` "open", "armed" (it may be
//                              approved now), "allowed", "rejected", "expired" or "gone"
//   {op: "answered", card, allowed | error}   the hub took the answer, or why not
//
// and the answer goes as v2's messages do (`areaMsg {op: "ownerAnswer", card, allow}`, the hub's
// `owner.answer`).
//
// The cards are drawn in a layer of their own on the body (outside what v2 draws again), over
// whatever page is shown: a `.st-scrim` as v2's questions, so the chats lie under it, taken away
// while it is open (compat.js's slot) and back once it closes. It is an alert dialog with one
// card per asker, oldest first; a new one goes below, so no button moves under the pointer, and
// the focus stays where it is (a screen reader is told "new request"). Each card says who asks,
// what it wants with the hub's masked `what` (a key's value never comes), and when it is refused
// unanswered. "Onayla" is off until the hub says the card is armed (its `owner.card` "armed", a
// second after it opened: an event, never a page timer) and has no key; the focus starts on
// "Reddet", and Escape rejects the card it is in. A card ended by the hub (its two minutes gone,
// or its terminal closed) stays, saying so, until "Kapat"; an answered one goes. What each card
// showed is kept for the tests (`faustianOwner.drawn()`: each card's states drawn, with whether
// "Onayla" was on).
//
// The outside MCP clients' changes come on the same card (g19yb1, plan/19 §3c): the user's
// terminal's `mcpClients.add | update | remove` (`faustian mcp clients`). The card says the
// client's name and what it may do, with the grants named as in Settings (settings.js), and what a
// removal does. A client's key (its token) is never on it: the hub makes it only once allowed and
// writes it once to the terminal that asked; the card says so. The layer's line under its title
// says what the open cards change: the MCP servers, the clients, or both.
//
// Its words are in the page's language (`<html lang>`). Everything is built with el() and
// textContent.
(() => {
  "use strict";
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? {
        title: "Onayın gerekiyor",
        titleN: (n) => `Onayın gerekiyor · ${n} istek`,
        sub: "Bu pencerenin dışından gelen bir istek ajanlara verilen MCP sunucularını değiştirmek istiyor. Yalnız bu pencere cevaplar; ajanlar bu kartı görmez.",
        none: "Bekleyen istek kalmadı. Kapatınca pencere kaldığı yerden devam eder.",
        terminal: "Terminal", terminalIs: "bu bilgisayardaki faustian komutu", clientIs: "MCP istemcisi",
        ops: {
          "mcpServers.add": "MCP sunucusu eklemek istiyor",
          "mcpServers.edit": "MCP sunucusunu değiştirmek istiyor",
          "mcpServers.set": "MCP sunucusunun kime verildiğini değiştirmek istiyor",
          "mcpServers.remove": "MCP sunucusunu kaldırmak istiyor",
          "chat.mcpSet": "Bir sohbete MCP sunucusu vermek ya da almak istiyor",
          "mcpClients.add": "Bir MCP istemcisi bağlamak istiyor",
          "mcpClients.update": "Bir MCP istemcisinin yapabileceklerini değiştirmek istiyor",
          "mcpClients.remove": "Bir MCP istemcisini kaldırmak istiyor",
        },
        other: "MCP sunucularını değiştirmek istiyor",
        subClients: "Bu pencerenin dışından gelen bir istek Faustian'a bağlanan MCP istemcilerini değiştirmek istiyor. Yalnız bu pencere cevaplar; ajanlar bu kartı görmez.",
        subBoth: "Bu pencerenin dışından gelen istekler MCP sunucularını ve istemcilerini değiştirmek istiyor. Yalnız bu pencere cevaplar; ajanlar bu kartları görmez.",
        client: "İstemci", mayDo: "Yapabilecekleri", mayDoNow: "Bundan sonra yapabilecekleri",
        nothing: "hiçbir şey", key: "Anahtar",
        keyNever: "Burada hiç gösterilmez. Onaylarsan yalnız isteyen terminale bir kez yazılır; Faustian yalnız özetini saklar.",
        happens: "Ne olur", removeDoes: "Anahtarı bir daha hiçbir şey açmaz; açık bağlantısı hemen kesilir.",
        grants: {
          read: "Okuma", message: "Mesaj", autoChats: "Otomatik sohbetlere mesaj", start: "Ajan başlatma",
          permissions: "İzinleri yanıtlama", jobs: "Görevler", jobsAdmin: "Görevleri değiştir",
          mcpServers: "MCP sunucularını değiştirme",
        },
        name: "Ad", how: "Nasıl ulaşılır", command: "Komut", address: "Adres", env: "Ortam değişkenleri",
        headers: "Başlıklar", namesOnly: (l) => `${l} (yalnız adı)`, where: "Nerede", everywhere: "Her yerde",
        inFolder: (f) => `${f} klasöründe`, server: "Sunucu", unsetEnv: "Kaldırılan değişkenler",
        unsetHeaders: "Kaldırılan başlıklar", on: "Açık", yes: "açık", no: "kapalı", accounts: "Hesaplar",
        sourceAccounts: "Kendisi okuyan hesaplar", onlyChats: "Hangi sohbetler",
        onlyYes: "Yalnız izin verilenler", onlyNo: "Tüm sohbetler", chat: "Sohbet", what: "Ne",
        give: "verilsin", take: "alınsın", none2: "yok",
        until: (t) => `Cevapsız kalırsa reddedilir: ${t}`,
        arming: "Onayla birazdan açılır: kart açılır açılmaz gelen tıklama sayılmaz.",
        armingSr: ", birazdan açılır",
        reject: "Reddet", approve: "Onayla", close: "Kapat", sending: "Gönderiliyor…",
        expired: "Süresi doldu", expiredText: (t) => `${t} içinde cevap gelmedi; istek reddedildi, hiçbir şey değişmedi.`,
        minutes: (n) => `${n} dakika`, seconds: (n) => `${n} saniye`,
        gone: "İsteyen gitti", goneTerminal: "Terminal kapandı; istek düştü, hiçbir şey değişmedi.",
        goneOther: "İsteyen gitti; istek düştü, hiçbir şey değişmedi.",
        newCard: (who, what) => `Yeni istek: ${who}, ${what}`,
        notSent: (why) => `Gönderilemedi: ${why}`,
      }
    : {
        title: "Your approval is needed",
        titleN: (n) => `Your approval is needed · ${n} requests`,
        sub: "A request from outside this window wants to change the MCP servers given to the agents. Only this window answers; agents never see this card.",
        none: "No request is left. Close and the window goes on where it was.",
        terminal: "Terminal", terminalIs: "the faustian command on this computer", clientIs: "MCP client",
        ops: {
          "mcpServers.add": "Wants to add an MCP server",
          "mcpServers.edit": "Wants to change an MCP server",
          "mcpServers.set": "Wants to change who gets an MCP server",
          "mcpServers.remove": "Wants to remove an MCP server",
          "chat.mcpSet": "Wants to give a chat an MCP server or take it away",
          "mcpClients.add": "Wants to connect an MCP client",
          "mcpClients.update": "Wants to change what an MCP client may do",
          "mcpClients.remove": "Wants to remove an MCP client",
        },
        other: "Wants to change the MCP servers",
        subClients: "A request from outside this window wants to change the MCP clients connected to Faustian. Only this window answers; agents never see this card.",
        subBoth: "Requests from outside this window want to change the MCP servers and clients. Only this window answers; agents never see these cards.",
        client: "Client", mayDo: "May do", mayDoNow: "From now on it may do",
        nothing: "nothing", key: "Key",
        keyNever: "Never shown here. If you approve, it is written once to the terminal that asked; Faustian keeps only its hash.",
        happens: "What happens", removeDoes: "Its key opens nothing from then on; its open connection is cut at once.",
        grants: {
          read: "Read", message: "Message", autoChats: "Message automatic chats", start: "Start agents",
          permissions: "Answer permissions", jobs: "Jobs", jobsAdmin: "Change jobs",
          mcpServers: "Change MCP servers",
        },
        name: "Name", how: "How it is reached", command: "Command", address: "Address", env: "Environment variables",
        headers: "Headers", namesOnly: (l) => `${l} (names only)`, where: "Where", everywhere: "Everywhere",
        inFolder: (f) => `In ${f}`, server: "Server", unsetEnv: "Variables removed",
        unsetHeaders: "Headers removed", on: "On", yes: "on", no: "off", accounts: "Accounts",
        sourceAccounts: "Accounts that read it themselves", onlyChats: "Which chats",
        onlyYes: "Only those allowed", onlyNo: "Every chat", chat: "Chat", what: "What",
        give: "give it", take: "take it away", none2: "none",
        until: (t) => `If unanswered, refused at ${t}`,
        arming: "Approve opens in a moment: a click as the card opens does not count.",
        armingSr: ", opens in a moment",
        reject: "Reject", approve: "Approve", close: "Close", sending: "Sending…",
        expired: "Expired", expiredText: (t) => `No answer came in ${t}; the request was refused and nothing changed.`,
        minutes: (n) => (n === 1 ? "1 minute" : `${n} minutes`), seconds: (n) => (n === 1 ? "1 second" : `${n} seconds`),
        gone: "The asker left", goneTerminal: "The terminal closed; the request was dropped and nothing changed.",
        goneOther: "The asker left; the request was dropped and nothing changed.",
        newCard: (who, what) => `New request: ${who}, ${what}`,
        notSent: (why) => `Could not send: ${why}`,
      };

  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };
  const post = (msg) => {
    const F = window.faustianShell;
    if (F) F.post({ type: "areaMsg", area: "ajanlar", msg });
  };

  /** The cards, in the order they came: `{card, op, by, what, expiresMs, state, sending, error}`. */
  let cards = [];
  /** What each card was drawn as, for the tests: `[{card, state, approve}]` in order. */
  const drawn = [];
  /** The element the focus was on before the layer opened (it goes back there). */
  let before = null;
  let said = "";

  const open = (c) => c.state === "open" || c.state === "armed";
  const who = (c) => (c.by && c.by.kind === "terminal" ? W.terminal : (c.by && c.by.name) || W.clientIs);
  const whoIs = (c) => (c.by && c.by.kind === "terminal" ? W.terminalIs : W.clientIs);
  const opText = (c) => W.ops[c.op] || W.other;
  const time = (ms) => {
    const d = new Date(Number(ms) || 0);
    return d.toLocaleTimeString(tr ? "tr-TR" : "en-GB", { hour: "2-digit", minute: "2-digit" });
  };
  /** How long the card was open for an answer (its `expiresMs` less its `openedMs`). */
  const span = (c) => {
    const s = Math.max(1, Math.round((Number(c.expiresMs) - Number(c.openedMs)) / 1000) || 120);
    return s % 60 === 0 ? W.minutes(s / 60) : W.seconds(s);
  };
  const list = (v) => (Array.isArray(v) ? v.filter((x) => typeof x === "string") : []);
  const clientOp = (c) => typeof c.op === "string" && c.op.startsWith("mcpClients.");
  /** The grants a client has on (the hub's `{grant: true|false}`), named as in Settings. */
  const grantNames = (g) => {
    const on = g && typeof g === "object" ? Object.keys(W.grants).filter((k) => g[k] === true) : [];
    return on.map((k) => W.grants[k]).join(", ") || W.nothing;
  };

  /** The card's `what` as rows of [label, value, mono]: the hub's masked view, never a value. */
  function rows(c) {
    const w = c.what && typeof c.what === "object" ? c.what : {};
    const out = [];
    const stdio = w.type === "stdio";
    const server = (w.key || w.name) != null ? String(w.name || w.key) : null;
    if (c.op === "mcpServers.add" || c.op === "mcpServers.edit") {
      if (server) out.push([c.op === "mcpServers.add" ? W.name : W.server, server, true]);
      if (w.type) out.push([W.how, stdio ? W.command : W.address, false]);
      if (w.target) out.push([stdio ? W.command : W.address, String(w.target), true]);
      const env = list(w.envKeys);
      if (env.length) out.push([W.env, W.namesOnly(env.join(", ")), false]);
      const heads = list(w.headerKeys);
      if (heads.length) out.push([W.headers, W.namesOnly(heads.join(", ")), false]);
      if (c.op === "mcpServers.edit") {
        const ue = list(w.unsetEnv);
        if (ue.length) out.push([W.unsetEnv, ue.join(", "), true]);
        const uh = list(w.unsetHeaders);
        if (uh.length) out.push([W.unsetHeaders, uh.join(", "), true]);
      }
      if (c.op === "mcpServers.add") out.push([W.where, w.scope ? W.inFolder(String(w.scope)) : W.everywhere, false]);
    } else if (c.op === "mcpServers.remove") {
      if (server) out.push([W.server, server, true]);
    } else if (c.op === "mcpServers.set") {
      if (server) out.push([W.server, server, true]);
      if (typeof w.enabled === "boolean") out.push([W.on, w.enabled ? W.yes : W.no, false]);
      if (Array.isArray(w.accounts)) out.push([W.accounts, list(w.accounts).join(", ") || W.none2, false]);
      if (Array.isArray(w.sourceAccounts)) out.push([W.sourceAccounts, list(w.sourceAccounts).join(", ") || W.none2, false]);
      if (typeof w.onlyChats === "boolean") out.push([W.onlyChats, w.onlyChats ? W.onlyYes : W.onlyNo, false]);
    } else if (c.op === "chat.mcpSet") {
      out.push([W.chat, String(w.nickname || w.chat || ""), false]);
      if (server) out.push([W.server, server, true]);
      if (typeof w.on === "boolean") out.push([W.what, w.on ? W.give : W.take, false]);
    } else if (c.op === "mcpClients.add") {
      // Its name and grants; its key is never in `what`, and the card says where it goes.
      if (w.name != null) out.push([W.name, String(w.name), false]);
      out.push([W.mayDo, grantNames(w.grants), false]);
      out.push([W.key, W.keyNever, false]);
    } else if (c.op === "mcpClients.update") {
      out.push([W.client, String(w.name || w.client || ""), false]);
      out.push([W.mayDoNow, grantNames(w.grants), false]);
    } else if (c.op === "mcpClients.remove") {
      out.push([W.client, String(w.name || w.client || ""), false]);
      out.push([W.happens, W.removeDoes, false]);
    }
    return out;
  }

  function answer(c, allow) {
    if (!open(c) || c.sending) return;
    if (allow && c.state !== "armed") return;
    c.sending = true;
    c.error = null;
    post({ op: "ownerAnswer", card: c.card, allow });
    draw();
  }

  /** Escape's key cap on a card's "Reddet" or "Kapat": shown while the focus is in that card
   *  (owner.css), as design/ has it; said to a reader by `aria-keyshortcuts`. */
  function esc(button) {
    // Not v2's `.kbd`: a11y.js reads a `.kbd` in a button as its keys, letter by letter.
    const k = el("kbd", "fa-oc-esc", "Esc");
    k.setAttribute("aria-hidden", "true");
    button.append(k);
    button.setAttribute("aria-keyshortcuts", "Escape");
  }

  function dismiss(c) {
    cards = cards.filter((x) => x !== c);
    draw();
  }

  /** One card. */
  function card(c) {
    const box = el("div", `fa-oc${open(c) ? "" : " done"}`);
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", `${who(c)}: ${opText(c)}`);
    box.dataset.card = c.card;
    box.dataset.state = c.state;
    const hd = el("div", "fa-oc-hd");
    hd.append(el("span", "fa-oc-ic"), el("span", "fa-oc-op", opText(c)));
    if (!open(c)) {
      const gone = c.state === "gone";
      const st = el("span", `fa-oc-st ${gone ? "idle" : "halt"}`, gone ? W.gone : W.expired);
      hd.append(st);
    }
    const by = el("div", "fa-oc-by");
    by.append(el("b", null, who(c)), el("span", null, `· ${whoIs(c)}`));
    const kv = el("dl", "fa-oc-kv");
    for (const [k, v, mono] of rows(c)) {
      kv.append(el("dt", null, k), el("dd", mono ? "mono" : null, v));
    }
    box.append(hd, by, kv);
    const acts = el("div", "fa-oc-acts");
    if (open(c)) {
      box.append(el("span", "fa-oc-when", W.until(time(c.expiresMs))));
      const armed = c.state === "armed";
      if (!armed) box.append(el("span", "fa-oc-arm", W.arming));
      if (c.error) {
        const e = el("p", "fa-oc-err", W.notSent(c.error));
        e.setAttribute("role", "alert");
        box.append(e);
      }
      const no = el("button", "btn fa-oc-no", W.reject);
      no.type = "button";
      no.dataset.k = `owner-reject:${c.card}`;
      no.addEventListener("click", () => answer(c, false));
      esc(no);
      const yes = el("button", "btn primary fa-oc-yes", c.sending ? W.sending : W.approve);
      yes.type = "button";
      yes.dataset.k = `owner-approve:${c.card}`;
      const on = armed && !c.sending;
      // Off, still a Tab stop for a reader to hear why (aria-disabled, not disabled).
      if (!on) {
        yes.setAttribute("aria-disabled", "true");
        if (!armed) yes.append(el("span", "sr-only", W.armingSr));
      }
      yes.addEventListener("click", () => { if (on) answer(c, true); });
      if (c.sending) no.setAttribute("aria-disabled", "true");
      acts.append(no, el("span", "grow"), yes);
      drawn.push({ card: c.card, state: c.state, approve: on });
    } else {
      const text = c.state === "gone" ? (c.by && c.by.kind === "terminal" ? W.goneTerminal : W.goneOther) : W.expiredText(span(c));
      box.append(el("p", "fa-oc-ended", text));
      const close = el("button", "btn fa-oc-close", W.close);
      close.type = "button";
      close.dataset.k = `owner-close:${c.card}`;
      close.addEventListener("click", () => dismiss(c));
      esc(close);
      acts.append(el("span", "grow"), close);
      drawn.push({ card: c.card, state: c.state, approve: false });
    }
    box.append(acts);
    return box;
  }

  /** The layer: drawn again whole; the focus kept on the same button where it can be. */
  function draw() {
    const was = document.querySelector("body > .fa-owner");
    const focused = document.activeElement;
    const on = was && was.contains(focused) ? focused.dataset.k || null : null;
    if (!cards.length) {
      if (was) {
        was.remove();
        const back = before;
        before = null;
        if (back && back.isConnected && typeof back.focus === "function") back.focus();
      }
      return;
    }
    if (!was) before = document.activeElement;
    const scrim = el("div", "st-scrim fa-owner");
    const box = el("div", "fa-owner-d");
    box.setAttribute("role", "alertdialog");
    box.setAttribute("aria-modal", "true");
    box.setAttribute("aria-labelledby", "fa-owner-h");
    box.setAttribute("aria-describedby", "fa-owner-p");
    const n = cards.length;
    const left = cards.filter(open).length;
    const head = el("div", "fa-owner-hd");
    const words = el("div", "fa-owner-words");
    const h = el("h2", null, n > 1 ? W.titleN(n) : W.title);
    h.id = "fa-owner-h";
    const waiting = cards.filter(open);
    const clients = waiting.filter(clientOp).length;
    const sub = clients === 0 ? W.sub : clients === waiting.length ? W.subClients : W.subBoth;
    const p = el("p", null, left ? sub : W.none);
    p.id = "fa-owner-p";
    words.append(h, p);
    head.append(el("span", "fa-oc-ic"), words);
    const body = el("div", "fa-owner-b");
    for (const c of cards) body.append(card(c));
    const live = el("div", "sr-only", said);
    live.setAttribute("role", "status");
    live.setAttribute("aria-live", "polite");
    box.append(head, body, live);
    scrim.append(box);
    if (was) was.replaceWith(scrim);
    else document.body.append(scrim);
    // Where the focus was, else the first open card's "Reddet" (the safe answer), else the
    // first "Kapat".
    const to = (on && box.querySelector(`[data-k="${CSS.escape(on)}"]`))
      || box.querySelector(".fa-oc:not(.done) .fa-oc-no")
      || box.querySelector(".fa-oc-close");
    if (to && (!was || !box.contains(document.activeElement))) to.focus();
  }

  /** Tab stays in the layer; Escape rejects the card it is in (or closes an ended one). */
  document.addEventListener(
    "keydown",
    (e) => {
      const layer = document.querySelector("body > .fa-owner");
      if (!layer) return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        const at = document.activeElement && document.activeElement.closest(".fa-oc");
        const c = at ? cards.find((x) => x.card === at.dataset.card) : cards.find(open) || cards[0];
        if (!c) return;
        if (open(c)) answer(c, false);
        else dismiss(c);
        return;
      }
      if (e.key === "Tab") {
        const stops = [...layer.querySelectorAll("button")];
        if (!stops.length) return;
        const i = stops.indexOf(document.activeElement);
        e.preventDefault();
        e.stopPropagation();
        const next = i < 0 ? 0 : (i + (e.shiftKey ? -1 : 1) + stops.length) % stops.length;
        stops[next].focus();
      }
    },
    true,
  );

  function take(row) {
    if (!row || typeof row.card !== "string") return null;
    return { card: row.card, op: row.op, by: row.by || {}, what: row.what || {}, openedMs: row.openedMs, expiresMs: row.expiresMs, state: row.state || "open", sending: false, error: null };
  }

  window.addEventListener("faustian-page", (e) => {
    const d = e.detail;
    if (!d || d.page !== "owner" || !d.msg) return;
    const m = d.msg;
    if (m.op === "cards" && Array.isArray(m.cards)) {
      // The hub's open cards; an ended one still shown stays until it is closed.
      const ended = cards.filter((c) => !open(c));
      const fresh = m.cards.map(take).filter(Boolean);
      cards = fresh.concat(ended.filter((c) => !fresh.some((f) => f.card === c.card)));
      said = "";
      draw();
    } else if (m.op === "card" && m.card) {
      const row = take(m.card);
      if (!row) return;
      const have = cards.find((c) => c.card === row.card);
      if (row.state === "allowed" || row.state === "rejected") {
        if (have) dismiss(have);
        return;
      }
      if (have) {
        have.state = row.state;
        if (!open(have)) have.sending = false;
      } else if (open(row)) {
        cards.push(row);
        said = W.newCard(who(row), opText(row));
      } else {
        return;
      }
      draw();
    } else if (m.op === "answered" && typeof m.card === "string") {
      const c = cards.find((x) => x.card === m.card);
      if (!c) return;
      c.sending = false;
      if (m.error) {
        c.error = String(m.error);
        draw();
      }
      // Taken: the card's own event closes it.
    }
  });

  // For the tests: what each card was drawn as, in order.
  Object.defineProperty(window, "faustianOwner", { value: Object.freeze({ drawn: () => drawn.slice() }) });
})();
