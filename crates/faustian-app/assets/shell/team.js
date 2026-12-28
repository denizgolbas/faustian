"use strict";
// A chat's team ("Ekip"), shown without touching v2's files (plan/13). The shown chat's header
// says whom its agent may write to (the shell pane's row `peers`, the hub's reach rules as
// list_chats' canMessage says them: `{nick, ask}` each), as v2's head did: a chip, "Konuşabilir:
// N ajan", the names in its tip, "(önce sana sorulur)" beside one the user is asked about first;
// no chip with none. Outside the team its menu only lists them (no link is made there). On the
// team ("Ekip açık" while there is no one yet) its menu turns
// it off ("Ekibi kapat": its agent's tools stop at once for this session; then it is no longer on
// the team's work, and reaches the others only as the user's setting lets it;
// `areaMsg {op: "teamOff", chat}`, the hub's `chat.team {on: false}`) or stops the whole team
// ("Ekibi durdur": this chat and every chat its agents started, down the chain; `teamStop`, the
// hub's `team.stop`). What came of it is said beside the chip (`shell.pageMsg {page: "team",
// msg: {chat, op, team?, note?, stopped?, error?}}`, a "faustian-page" event from compat.js):
// how many chats stopped, or why the hub refused. A chat an agent started says so in its header
// too (the row's `starter`): "↳ <name> başlattı", a button to that chat while it is open (`under`,
// v2's own `show`), else with "başlatanı kapandı" (`orphan`), which its line in v2's list then
// says as well. v2 draws its header and list again on every state, so all of it is put again
// after each draw.
// Its words are in the page's language (`<html lang>`), as rowmenu.js's are.
(() => {
  const F = window.faustianShell;
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? {
        on: "Ekip açık",
        talks: "Konuşabilir: ",
        agents: (n) => `${n} ajan`,
        onHint: "Bu ajan ekipteki bütün ajanlarla sormadan, aynı işteymiş gibi konuşur.",
        off: "Ekibi kapat",
        offHint: "Ajanın araçları bu oturumda hemen kesilir. Sonra yalnız aynı klasördeki ajanlarla, kendi başlattıklarıyla ve onu başlatanla konuşur; ötekiler için Ayarlar'daki seçim geçer.",
        stop: "Ekibi durdur",
        stopHint: "Bu sohbet ve ajanlarının başlattığı sohbetler durur; ekipleri kapanır.",
        wasOff: "Ekip kapatıldı.",
        stopped: (n) => `Ekip durduruldu: ${n} sohbet.`,
        offFailed: (e) => `Ekip kapatılamadı: ${e}`,
        stopFailed: (e) => `Ekip durdurulamadı: ${e}`,
        startedBy: (n) => `↳ ${n} başlattı`,
        starterClosed: "başlatanı kapandı",
        toStarter: (n) => `${n} sohbetine git`,
        asked: "önce sana sorulur",
      }
    : {
        on: "Team on",
        talks: "Talks with: ",
        agents: (n) => `${n} agent${n === 1 ? "" : "s"}`,
        onHint: "This agent talks with every agent on the team without asking, as if on the same work.",
        off: "Turn the team off",
        offHint: "The agent's tools stop at once for this session. After that it talks only with the agents in its folder, the ones it started and the one that started it; for the others, the choice in Settings applies.",
        stop: "Stop the team",
        stopHint: "This chat and the chats its agents started stop; their team goes off.",
        wasOff: "The team is off.",
        stopped: (n) => `Team stopped: ${n} chat${n === 1 ? "" : "s"}.`,
        offFailed: (e) => `The team could not be turned off: ${e}`,
        stopFailed: (e) => `The team could not be stopped: ${e}`,
        startedBy: (n) => `↳ started by ${n}`,
        starterClosed: "its starter is closed",
        toStarter: (n) => `Go to ${n}`,
        asked: "you are asked first",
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
    const c = row();
    if (c && c.team === true) menu.append(item(W.off, W.offHint, "teamOff"), item(W.stop, W.stopHint, "teamStop"));
    else {
      // Outside the team: whom only, each a line that does nothing.
      menu.setAttribute("aria-label", W.talks.replace(/[:\s]+$/, ""));
      for (const p of peersOf(c)) {
        const o = el("div", "o fa-t-peer");
        o.setAttribute("role", "menuitem");
        o.setAttribute("aria-disabled", "true");
        o.tabIndex = -1;
        o.append(el("span", "fa-t-name", p.nick));
        if (p.ask) o.append(el("span", "fa-t-why", W.asked));
        menu.append(o);
      }
    }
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
    const first = menu.querySelector("button, .o");
    if (first) first.focus();
  };

  // The row's peers, `{nick, ask}` each.
  const peersOf = (c) => (c && Array.isArray(c.peers) ? c.peers.filter((p) => p && typeof p.nick === "string" && p.nick) : []);

  document.addEventListener(
    "mousedown",
    (e) => {
      if (menu && !(e.target instanceof Element && (e.target.closest(".fa-team-menu") || e.target.closest(".fa-team")))) closeMenu(false);
    },
    true,
  );

  // A chat an agent started, in its header: who started it.
  const putStarter = (chips, c) => {
    let by = chips.querySelector(":scope > .fa-started-by");
    const name = c && typeof c.starter === "string" && c.starter ? c.starter : "";
    const to = name && c.under ? c.under : "";
    const text = name ? (to ? W.startedBy(name) : `${W.startedBy(name)} · ${W.starterClosed}`) : "";
    if (!text) {
      if (by) by.remove();
      return;
    }
    if (by && (by.dataset.to || "") !== to) {
      by.remove();
      by = null;
    }
    if (!by) {
      by = el(to ? "button" : "span", to ? "chip link fa-started-by" : "chip fa-started-by");
      by.dataset.to = to;
      if (to) {
        by.type = "button";
        by.addEventListener("click", () => {
          if (F) F.post({ type: "areaMsg", area: "ajanlar", msg: { op: "show", chat: by.dataset.to } });
        });
      }
      chips.append(by);
    }
    if (by.textContent !== text) by.textContent = text;
    const title = to ? W.toStarter(name) : "";
    if (by.title !== title) by.title = title;
  };

  // A chat whose starter is closed, standing in v2's list: its "↳ <name> başlattı" says so.
  const putOrphans = () => {
    for (const it of document.querySelectorAll("#root .ajan .list .it")) {
      const nm = it.querySelector(".l1 .nm");
      const c = nm ? chats.find((x) => x.name === nm.textContent) : null;
      const line = it.querySelector(":scope > .grow > .l4:not(.fa-branch)");
      if (!c || !c.orphan || !c.starter || !line) continue;
      const text = `${W.startedBy(c.starter)} · ${W.starterClosed}`;
      if (line.textContent !== text) line.textContent = text;
    }
  };

  // Only what differs is written, so this settles after one round.
  const put = () => {
    putOrphans();
    const chips = document.querySelector("#root .ajan .chead .row.chips");
    if (!chips) return;
    const c = row();
    putStarter(chips, c);
    let chip = chips.querySelector(":scope > .fa-team");
    const peers = peersOf(c);
    if (!c || (c.team !== true && !peers.length)) {
      if (chip) chip.remove();
      if (menu) closeMenu(false);
    } else {
      if (!chip) {
        chip = el("button", "chip link fa-team");
        chip.type = "button";
        chip.setAttribute("aria-haspopup", "menu");
        chip.addEventListener("click", () => (menu ? closeMenu(true) : openMenu(chip)));
        chips.append(chip);
      }
      // Whom it may write to, as the design and v2 say it: "Konuşabilir: 3 ajan"; a team chat
      // with no one yet, "Ekip açık".
      const label = peers.length ? W.talks + W.agents(peers.length) : W.on;
      if (chip.textContent !== label) {
        chip.textContent = "";
        if (peers.length) chip.append(document.createTextNode(W.talks), el("b", null, W.agents(peers.length)));
        else chip.append(W.on);
      }
      const names = peers.map((p) => (p.ask ? `${p.nick} (${W.asked})` : p.nick));
      const title = (c.team === true ? [W.onHint, ...names] : names).join("\n");
      if (chip.title !== title) chip.title = title;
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
