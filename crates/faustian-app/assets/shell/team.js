"use strict";
// A chat's team ("Ekip"), shown without touching v2's files (plan/13). The shown chat's header
// says when its team is on (the shell pane's row `team`): a chip, "Ekip açık", whose menu turns
// it off ("Ekibi kapat": its agent no longer writes to the other team agents nor starts helpers;
// `areaMsg {op: "teamOff", chat}`, the hub's `chat.team {on: false}`) or stops the whole team
// ("Ekibi durdur": this chat and every chat its agents started, down the chain; `teamStop`, the
// hub's `team.stop`). What came of it is said beside the chip (`shell.pageMsg {page: "team",
// msg: {chat, op, team?, note?, stopped?, error?}}`, a "faustian-page" event from compat.js):
// how many chats stopped, or why the hub refused. v2 draws its header again on every state, so
// the chip and the line are put again after each draw.
// Its words are in the page's language (`<html lang>`), as rowmenu.js's are.
(() => {
  const F = window.faustianShell;
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? {
        on: "Ekip açık",
        onHint: "Bu ajan diğer ekip ajanlarına yazabilir ve kendi klasöründe yardımcı ajan başlatabilir.",
        off: "Ekibi kapat",
        offHint: "Bu ajan artık diğer ekip ajanlarına yazamaz ve yardımcı ajan başlatamaz.",
        stop: "Ekibi durdur",
        stopHint: "Bu sohbet ve ajanlarının başlattığı sohbetler durur; ekipleri kapanır.",
        wasOff: "Ekip kapatıldı.",
        stopped: (n) => `Ekip durduruldu: ${n} sohbet.`,
        offFailed: (e) => `Ekip kapatılamadı: ${e}`,
        stopFailed: (e) => `Ekip durdurulamadı: ${e}`,
      }
    : {
        on: "Team on",
        onHint: "This agent may write to the other team agents and start helper agents in its folder.",
        off: "Turn the team off",
        offHint: "This agent no longer writes to the other team agents nor starts helper agents.",
        stop: "Stop the team",
        stopHint: "This chat and the chats its agents started stop; their team goes off.",
        wasOff: "The team is off.",
        stopped: (n) => `Team stopped: ${n} chat${n === 1 ? "" : "s"}.`,
        offFailed: (e) => `The team could not be turned off: ${e}`,
        stopFailed: (e) => `The team could not be stopped: ${e}`,
      };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };

  let chats = [];
  let shown = null;
  // What the page was told last of a chat's team: {chat, text}.
  let said = null;
  let menu = null;

  const row = () => chats.find((c) => c.id === shown) || null;

  const closeMenu = (back) => {
    if (!menu) return;
    menu.remove();
    menu = null;
    if (back) {
      const chip = document.querySelector("#root .ajan .chead .fa-team");
      if (chip) chip.focus();
    }
  };

  const openMenu = (chip) => {
    closeMenu(false);
    const chat = shown;
    menu = el("div", "fa-team-menu");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", W.on);
    const item = (name, hint, op) => {
      const b = el("button", "o");
      b.type = "button";
      b.setAttribute("role", "menuitem");
      b.append(el("span", "fa-t-name", name), el("span", "fa-t-why", hint));
      b.addEventListener("click", () => {
        closeMenu(true);
        if (F) F.post({ type: "areaMsg", area: "ajanlar", msg: { op, chat } });
      });
      return b;
    };
    menu.append(item(W.off, W.offHint, "teamOff"), item(W.stop, W.stopHint, "teamStop"));
    menu.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeMenu(true);
      }
    });
    document.body.append(menu);
    const r = chip.getBoundingClientRect();
    menu.style.left = `${Math.max(8, Math.min(r.left, window.innerWidth - menu.offsetWidth - 8))}px`;
    menu.style.top = `${r.bottom + 4}px`;
    menu.querySelector("button").focus();
  };

  document.addEventListener(
    "mousedown",
    (e) => {
      if (menu && !(e.target instanceof Element && (e.target.closest(".fa-team-menu") || e.target.closest(".fa-team")))) closeMenu(false);
    },
    true,
  );

  // Only what differs is written, so this settles after one round.
  const put = () => {
    const chips = document.querySelector("#root .ajan .chead .row.chips");
    if (!chips) return;
    const c = row();
    let chip = chips.querySelector(":scope > .fa-team");
    if (!c || c.team !== true) {
      if (chip) chip.remove();
      if (menu) closeMenu(false);
    } else if (!chip) {
      chip = el("button", "chip link fa-team", W.on);
      chip.type = "button";
      chip.title = W.onHint;
      chip.setAttribute("aria-haspopup", "menu");
      chip.addEventListener("click", () => (menu ? closeMenu(true) : openMenu(chip)));
      chips.append(chip);
    }
    let note = chips.querySelector(":scope > .fa-team-note");
    const text = said && said.chat === shown ? said.text : "";
    if (!text) {
      if (note) note.remove();
      return;
    }
    if (!note) {
      note = el("span", "fa-team-note");
      note.setAttribute("role", "status");
      chips.append(note);
    } else if (note.nextElementSibling) chips.append(note);
    if (note.textContent !== text) note.textContent = text;
  };

  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || d.type !== "state" || !Array.isArray(d.chats)) return;
    chats = d.chats;
    const now = d.areaData && typeof d.areaData.chat === "string" ? d.areaData.chat : null;
    if (now !== shown) {
      shown = now;
      closeMenu(false);
    }
    put();
  });

  window.addEventListener("faustian-page", (e) => {
    const p = e.detail;
    if (!p || p.page !== "team" || !p.msg || typeof p.msg.chat !== "string") return;
    const m = p.msg;
    const error = typeof m.error === "string" ? m.error : null;
    let text;
    if (m.op === "stop") text = error ? W.stopFailed(error) : W.stopped(Number(m.stopped) || 0);
    else if (error) text = W.offFailed(error);
    else text = [m.team === true ? "" : W.wasOff, typeof m.note === "string" ? m.note : ""].filter(Boolean).join(" ");
    said = { chat: m.chat, text };
    put();
  });

  const watch = () => new MutationObserver(put).observe(document.body, { childList: true, subtree: true });
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
