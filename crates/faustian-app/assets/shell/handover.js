// The hand-over menu, added to v2's agents area without touching v2's files. The chat header's
// "Devret", "Başka hesapla" on a row stopped by its limit and the history's "Başka hesapla devam
// et" send v2's own messages (`act: "handover"`, `resumeOther`). The shell pane (fa-shell-pane)
// reads the accounts again and answers with `shell.pageMsg {page: "handover", msg: {chat,
// accounts: [{id, name, color, off, opens}]}}`, passed on by compat.js as a "faustian-page"
// event. This script draws the menu at the button that was pressed. An account signed out
// (`off: "signedOut"`) or at its usage limit (`off: "limit"`, `opens`: when it opens) is shown
// but cannot be picked. A pick goes back as `areaMsg {area: "ajanlar", msg: {op: "handoverTo",
// chat, account}}`; nothing is handed over before it.
// With no other signed-in account there is nowhere to hand a chat to: app.css keeps the three
// buttons hidden (`fa-one-account`, set by compat.js).
// Its words are in the page's language (`<html lang>`), as rowmenu.js's are.
(() => {
  const F = window.faustianShell;
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? { title: "Hangi hesaba devredilsin?", signedOut: "Giriş yapılmadı", limit: "Limit doldu", opens: (t) => `Limit doldu · ${t}'da açılır`, none: "Devredilecek başka hesap yok" }
    : { title: "Hand it to which account?", signedOut: "Not signed in", limit: "Usage limit reached", opens: (t) => `Usage limit reached · opens at ${t}`, none: "No other account to hand it to" };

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

  function show(chat, accounts) {
    close();
    const menu = el("div", "rowmenu fa-handover");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", W.title);
    menu.append(el("div", "fa-h-title", W.title));
    if (!accounts.length) menu.append(el("div", "fa-h-none", W.none));
    for (const a of accounts) {
      const o = el("button", "o");
      o.type = "button";
      o.setAttribute("role", "menuitem");
      o.dataset.account = a.id;
      const dot = el("span", "fa-h-dot", "●");
      if (a.color) dot.style.color = a.color;
      o.append(dot, el("span", "fa-h-name", a.name || a.id));
      const note = why(a);
      if (note) {
        o.append(el("small", "fa-h-why", note));
        o.disabled = true;
        o.setAttribute("aria-disabled", "true");
      }
      o.addEventListener("click", () => {
        if (o.disabled) return;
        close();
        if (F) F.post({ type: "areaMsg", area: "ajanlar", msg: { op: "handoverTo", chat, account: a.id } });
      });
      menu.append(o);
    }
    document.body.append(menu);
    const r = anchor && anchor.isConnected ? anchor.getBoundingClientRect() : { left: 16, bottom: 16, top: 16 };
    const w = menu.offsetWidth;
    const h = menu.offsetHeight;
    let left = Math.max(8, Math.min(r.left, window.innerWidth - w - 8));
    const below = r.bottom + 4;
    const top = below + h > window.innerHeight - 8 ? Math.max(8, r.top - h - 4) : below;
    // The chat's island lies over its place in the middle column and would cover the menu: one
    // that would reach into it goes beside it, to its right (over the right panel) or its left.
    const slot = document.querySelector("#root .ajan .slot");
    const s = slot ? slot.getBoundingClientRect() : null;
    if (s && s.width > 1 && left < s.right && left + w > s.left && top < s.bottom && top + h > s.top) {
      if (s.right + 4 + w <= window.innerWidth - 8) left = s.right + 4;
      else if (s.left - 4 - w >= 8) left = s.left - 4 - w;
    }
    menu.style.left = `${left}px`;
    menu.style.top = `${top}px`;
    open = menu;
    document.addEventListener("mousedown", onOutside, true);
    document.addEventListener("keydown", onKey, true);
    const first = menu.querySelector("button.o:not([disabled])");
    if (first) first.focus();
  }

  window.addEventListener("faustian-page", (e) => {
    const d = e.detail || {};
    if (d.page !== "handover" || !d.msg || typeof d.msg.chat !== "string") return;
    show(d.msg.chat, Array.isArray(d.msg.accounts) ? d.msg.accounts : []);
  });
})();
