// The hand-over menu, added to v2's agents area without touching v2's files. The chat header's
// "Devret", "Başka hesapla" on a row stopped by its limit and the history's "Başka hesapla devam
// et" send v2's own messages (`act: "handover"`, `resumeOther`). The shell pane (fa-shell-pane)
// reads the accounts again and answers with `shell.pageMsg {page: "handover", msg: {chat,
// accounts: [{id, name, color, off, opens, h5, week}]}}`, passed on by compat.js as a
// "faustian-page" event. This script draws the menu at the button that was pressed. An account
// signed out (`off: "signedOut"`) or at its usage limit (`off: "limit"`, `opens`: when it opens)
// is shown but cannot be picked; one that can says under its name how much of its 5-hour window
// and week its agents last said was used (`h5`, `week`: percent, null when not known). Then the menu asks how, as v2's did: "Özetle" (the chat's agent writes a
// handover note, on the old account's usage; not while the chat is at work, `busy`, which the hub
// would refuse) or "Dökümle" (the conversation as it is, no usage). The pick goes back as
// `areaMsg {area: "ajanlar", msg: {op: "handoverTo", chat, account, way: "summary"|"transcript"}}`;
// nothing is handed over before it.
// With no other signed-in account there is nowhere to hand a chat to: app.css keeps the three
// buttons hidden (`fa-one-account`, set by compat.js).
// Its words are in the page's language (`<html lang>`), as rowmenu.js's are.
(() => {
  const F = window.faustianShell;
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? {
        title: "Hangi hesaba devredilsin?", signedOut: "Giriş yapılmadı", limit: "Limit doldu", opens: (t) => `Limit doldu · ${t}'da açılır`, none: "Devredilecek başka hesap yok",
        h5: (p) => `5 saat %${p}`, week: (p) => `hafta %${p}`,
        how: (a) => `Sohbet ${a} hesabına nasıl devredilsin?`,
        summary: "Özetle", summaryHint: (n) => `${n || "Ajan"} yazar; bu hesabın kullanımından düşer`, busy: "Sohbet çalışırken yazılamaz",
        transcript: "Dökümle", transcriptHint: "kullanım harcamaz; bu hesap limitteyken de çalışır",
      }
    : {
        title: "Hand it to which account?", signedOut: "Not signed in", limit: "Usage limit reached", opens: (t) => `Usage limit reached · opens at ${t}`, none: "No other account to hand it to",
        h5: (p) => `5-hour ${p}%`, week: (p) => `week ${p}%`,
        how: (a) => `How should the chat be handed to ${a}?`,
        summary: "With a summary", summaryHint: (n) => `${n || "The agent"} writes it; uses this account`, busy: "Not while the chat is at work",
        transcript: "With the transcript", transcriptHint: "no usage; works when this account is at its limit",
      };

  // The button last pressed in the agents area: the menu opens at it.
  let anchor = null;
  document.addEventListener(
    "click",
    (e) => {
      const b = e.target instanceof Element ? e.target.closest("#root button") : null;
      if (b && !b.closest(".fa-handover")) anchor = b;
    },
    true,
  );

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  let open = null;
  function close() {
    if (!open) return;
    document.removeEventListener("mousedown", onOutside, true);
    document.removeEventListener("keydown", onKey, true);
    open.remove();
    open = null;
    if (anchor && anchor.isConnected) anchor.focus();
  }
  const onOutside = (e) => {
    if (open && !open.contains(e.target)) close();
  };
  const onKey = (e) => {
    if (!open) return;
    const items = [...open.querySelectorAll("button.o:not([disabled])")];
    const at = items.indexOf(document.activeElement);
    if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); close(); }
    else if (e.key === "ArrowDown" && items.length) { e.preventDefault(); e.stopPropagation(); items[(at + 1) % items.length].focus(); }
    else if (e.key === "ArrowUp" && items.length) { e.preventDefault(); e.stopPropagation(); items[(at - 1 + items.length) % items.length].focus(); }
  };

  function why(a) {
    if (a.off === "signedOut") return W.signedOut;
    if (a.off !== "limit") return "";
    if (typeof a.opens !== "number") return W.limit;
    const t = new Date(a.opens).toLocaleTimeString(tr ? "tr-TR" : undefined, { hour: "2-digit", minute: "2-digit" });
    return W.opens(t);
  }

  // How much of its limits an account that can be picked has used, as its agents last said.
  function used(a) {
    const n = (v) => typeof v === "number";
    return [n(a.h5) ? W.h5(a.h5) : "", n(a.week) ? W.week(a.week) : ""].filter(Boolean).join(" · ");
  }

  // One of the menu's rows: a name, a word under it (why it cannot be picked, or a hint).
  function row(name, note, off, run) {
    const o = el("button", "o");
    o.type = "button";
    o.setAttribute("role", "menuitem");
    o.append(el("span", "fa-h-name", name));
    if (note) o.append(el("small", "fa-h-why", note));
    if (off) {
      o.disabled = true;
      o.setAttribute("aria-disabled", "true");
    }
    o.addEventListener("click", () => {
      if (!o.disabled) run();
    });
    return o;
  }

  // The second step, in the same menu: how the chat goes to the account picked.
  function ask(menu, msg, a) {
    const title = W.how(a.name || a.id);
    menu.replaceChildren(el("div", "fa-h-title", title));
    menu.setAttribute("aria-label", title);
    const go = (way) => {
      close();
      if (F) F.post({ type: "areaMsg", area: "ajanlar", msg: { op: "handoverTo", chat: msg.chat, account: a.id, way } });
    };
    const summary = row(W.summary, msg.busy ? W.busy : W.summaryHint(msg.name), msg.busy === true, () => go("summary"));
    const transcript = row(W.transcript, W.transcriptHint, false, () => go("transcript"));
    summary.dataset.way = "summary";
    transcript.dataset.way = "transcript";
    for (const o of [summary, transcript]) o.classList.add("fa-h-way");
    menu.append(summary, transcript);
    place(menu);
    const first = menu.querySelector("button.o:not([disabled])");
    if (first) first.focus();
  }

  function show(msg) {
    close();
    const accounts = Array.isArray(msg.accounts) ? msg.accounts : [];
    const menu = el("div", "rowmenu fa-handover");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", W.title);
    menu.append(el("div", "fa-h-title", W.title));
    if (!accounts.length) menu.append(el("div", "fa-h-none", W.none));
    for (const a of accounts) {
      const o = row(a.name || a.id, why(a) || used(a), !!why(a), () => ask(menu, msg, a));
      o.dataset.account = a.id;
      const dot = el("span", "fa-h-dot", "●");
      if (a.color) dot.style.color = a.color;
      o.prepend(dot);
      menu.append(o);
    }
    document.body.append(menu);
    place(menu);
    open = menu;
    document.addEventListener("mousedown", onOutside, true);
    document.addEventListener("keydown", onKey, true);
    const first = menu.querySelector("button.o:not([disabled])");
    if (first) first.focus();
  }

  // At the button that was pressed, clear of the chat's island.
  function place(menu) {
    const r = anchor && anchor.isConnected ? anchor.getBoundingClientRect() : { left: 16, bottom: 16, top: 16 };
    const w = menu.offsetWidth;
    const h = menu.offsetHeight;
    let left = Math.max(8, Math.min(r.left, window.innerWidth - w - 8));
    const below = r.bottom + 4;
    const top = below + h > window.innerHeight - 8 ? Math.max(8, r.top - h - 4) : below;
    // The chat's island lies over its place in the middle column and would cover the menu: one
    // that would reach into it goes beside it, on the side of its button (the list's "Başka
    // hesapla" on the left, the header's "Devret" on the right), else on the other side.
    const slot = document.querySelector("#root .ajan .slot");
    const s = slot ? slot.getBoundingClientRect() : null;
    if (s && s.width > 1 && left < s.right && left + w > s.left && top < s.bottom && top + h > s.top) {
      const toLeft = s.left - 4 - w;
      const toRight = s.right + 4;
      const fitsLeft = toLeft >= 8;
      const fitsRight = toRight + w <= window.innerWidth - 8;
      const leftSide = (r.left + r.right) / 2 < s.left + s.width / 2;
      if (fitsLeft && (leftSide || !fitsRight)) left = toLeft;
      else if (fitsRight) left = toRight;
    }
    menu.style.left = `${left}px`;
    menu.style.top = `${top}px`;
  }

  window.addEventListener("faustian-page", (e) => {
    const d = e.detail || {};
    if (d.page !== "handover" || !d.msg || typeof d.msg.chat !== "string") return;
    show(d.msg);
  });
})();
