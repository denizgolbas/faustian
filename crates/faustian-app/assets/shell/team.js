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
// The header's chips (these and v2's own, "Bağlam N%") stand in its first row, after its state
// and before its buttons, as design/'s pane head has them (s928ih: `.pane-head .hchips`): v2
// puts them in a second row that opens when the first one comes, and the chat under the header
// moved down then. Out of room, the account and model line goes first, then the chips get
// shorter (…), then they fold into one "+N" button whose menu lists them; the name and the
// buttons are not cut. What they say is the name's description (`aria-describedby`) all the
// same. They are put after each of v2's draws (the page's mutations) and laid out again when
// the row's width changes (a ResizeObserver), with no timer.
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
        details: "Sohbet bilgisi",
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
        details: "Chat details",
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
  // The button the open menu came from, for focus to go back to.
  let from = null;

  const row = () => chats.find((c) => c.id === shown) || null;

  const closeMenu = (back) => {
    if (!menu) return;
    menu.remove();
    menu = null;
    const was = from;
    from = null;
    if (was) was.setAttribute("aria-expanded", "false");
    if (back) {
      // The button it came from, or, drawn again since, the one in its place.
      const to = [was, document.querySelector("#root .ajan .chead .fa-team"), document.querySelector("#root .ajan .chead .fa-hc-more")].find(
        (b) => b && b.isConnected && !b.hidden && b.getClientRects().length,
      );
      if (to) to.focus();
    }
  };

  // The menu under the button it came from (`at`), first item focused.
  const place = (at) => {
    from = at;
    at.setAttribute("aria-expanded", "true");
    menu.addEventListener("keydown", (e) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        closeMenu(true);
      }
    });
    document.body.append(menu);
    const r = at.getBoundingClientRect();
    menu.style.left = `${Math.max(8, Math.min(r.left, window.innerWidth - menu.offsetWidth - 8))}px`;
    menu.style.top = `${r.bottom + 4}px`;
    const first = menu.querySelector("button, .o");
    if (first) first.focus();
  };

  // `at`: the chip, or the "+N" button it is folded into.
  const openMenu = (at) => {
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
    place(at);
  };

  // What a chip says, as it is read: "↳" is a drawing.
  const sayOf = (c) => c.textContent.replace(/\s+/g, " ").trim().replace(/^↳\s*/, "");

  // The "+N" button's menu: each chip folded into it, one line; a chip that does something does
  // it from there (the team chip opens its menu under "+N"), the others only say.
  const openMore = (more) => {
    closeMenu(false);
    const box = more.parentElement;
    menu = el("div", "fa-team-menu fa-hc-menu");
    menu.setAttribute("role", "menu");
    menu.setAttribute("aria-label", W.details);
    for (const c of box ? [...box.children].filter((x) => x !== more) : []) {
      const does = c.tagName === "BUTTON";
      const o = el(does ? "button" : "div", "o");
      o.setAttribute("role", "menuitem");
      if (does) {
        o.type = "button";
        o.addEventListener("click", () => {
          if (c.classList.contains("fa-team")) openMenu(more);
          else {
            closeMenu(false);
            c.click();
          }
        });
      } else {
        o.setAttribute("aria-disabled", "true");
        o.tabIndex = -1;
        o.classList.add("fa-t-peer");
      }
      o.append(el("span", "fa-t-name", c.textContent.replace(/\s+/g, " ").trim()));
      if (c.title) o.append(el("span", "fa-t-why", c.title.split("\n").join(", ")));
      menu.append(o);
    }
    place(more);
  };

  // The row's peers, `{nick, ask}` each.
  const peersOf = (c) => (c && Array.isArray(c.peers) ? c.peers.filter((p) => p && typeof p.nick === "string" && p.nick) : []);

  document.addEventListener(
    "mousedown",
    (e) => {
      if (menu && !(e.target instanceof Element && (e.target.closest(".fa-team-menu") || e.target.closest(".fa-team") || e.target.closest(".fa-hc-more")))) closeMenu(false);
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
      add(chips, by);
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

  // A chip into the head's chips, before the "+N" button that stays last.
  const add = (box, x) => box.insertBefore(x, box.querySelector(":scope > .fa-hc-more"));

  // The head's chips in its first row (`.fa-hchips`, after its state, before its buttons), with
  // the "+N" button they fold into, last and hidden; v2's second row ("Bağlam N%", where v2
  // draws its chips) is emptied into it. Null with no head.
  const headChips = () => {
    const head = document.querySelector("#root .ajan .chead");
    const first = head && head.querySelector(":scope > .row:first-child");
    if (!first) return null;
    let box = first.querySelector(":scope > .fa-hchips");
    if (!box) {
      box = el("span", "fa-hchips");
      const more = el("button", "chip link fa-hc-more");
      more.type = "button";
      more.hidden = true;
      more.setAttribute("aria-haspopup", "menu");
      more.setAttribute("aria-expanded", "false");
      more.addEventListener("click", () => (menu ? closeMenu(true) : openMore(more)));
      box.append(more);
      const state = first.querySelector(":scope > .fa-st");
      if (state) state.after(box);
      else first.insertBefore(box, first.querySelector(":scope > .grow"));
    }
    const v2 = head.querySelector(":scope > .row.chips");
    if (v2) for (const c of [...v2.children]) add(box, c);
    return box;
  };

  // The chips laid out in the room the row has: all of them (shorter if they must be: CSS),
  // else folded into "+N", else, when the row is too narrow even without them, none (what they
  // say stays the name's description). Each try is measured before the page is drawn; only the
  // last is seen.
  const fit = () => {
    const box = document.querySelector("#root .ajan .chead > .row:first-child > .fa-hchips");
    if (!box) return;
    const row = box.parentElement;
    const name = row.querySelector(":scope > h1");
    const more = box.querySelector(":scope > .fa-hc-more");
    const chips = [...box.children].filter((x) => x !== more);
    // Too narrow: the chips past their box (each at its shortest), the row past its width, or
    // the name cut.
    const over = () =>
      box.scrollWidth > box.clientWidth + 1 || row.scrollWidth > row.clientWidth + 1 || (name && name.scrollWidth > name.clientWidth + 1);
    const show = (n) => {
      for (const c of chips) if (c.hidden !== (n !== 0)) c.hidden = n !== 0;
      if (more.hidden !== (n !== 1)) more.hidden = n !== 1;
    };
    // The name is not made shorter while there is another way (CSS: it does not shrink), only
    // when even no chip leaves it room.
    row.classList.remove("fa-name-shrinks");
    show(0);
    if (chips.length && over()) {
      show(1);
      if (over()) show(2);
    }
    if (over()) row.classList.add("fa-name-shrinks");
  };

  // What the chips say, as the name's description, and the "+N" button's words.
  const describe = (box) => {
    const row = box.parentElement;
    const name = row.querySelector(":scope > h1");
    const more = box.querySelector(":scope > .fa-hc-more");
    const chips = [...box.children].filter((x) => x !== more);
    const words = chips.map(sayOf).filter(Boolean);
    let d = row.querySelector(":scope > .fa-hc-said");
    if (!words.length) {
      if (d) d.remove();
      if (name && name.hasAttribute("aria-describedby")) name.removeAttribute("aria-describedby");
      if (more.textContent) more.textContent = "";
      return;
    }
    if (!d) {
      d = el("span", "fa-sr fa-hc-said");
      d.dataset.faSaid = "";
      d.id = "fa-hc-said";
      if (name) name.after(d);
      else row.prepend(d);
    }
    const text = words.join(", ");
    if (d.textContent !== text) d.textContent = text;
    if (name && name.getAttribute("aria-describedby") !== d.id) name.setAttribute("aria-describedby", d.id);
    const seen = `+${chips.length}`;
    const tip = chips.map((c) => c.textContent.replace(/\s+/g, " ").trim()).join("\n");
    if (more.firstChild?.nodeValue !== seen || more.lastChild?.textContent !== ` ${W.details}: ${text}`) {
      more.textContent = seen;
      const sr = el("span", "fa-sr", ` ${W.details}: ${text}`);
      sr.dataset.faSaid = "";
      more.append(sr);
    }
    if (more.title !== tip) more.title = tip;
  };

  // The row's width is watched: a narrower pane folds the chips, a wider one unfolds them.
  const sized = new ResizeObserver(fit);
  let watched = null;

  // Only what differs is written, so this settles after one round.
  const put = () => {
    putOrphans();
    const chips = headChips();
    if (!chips) return;
    const c = row();
    putStarter(chips, c);
    let chip = chips.querySelector(":scope > .fa-team");
    const peers = peersOf(c);
    if (!c || (c.team !== true && !peers.length)) {
      if (chip) chip.remove();
      // Its menu goes with it ("+N"'s own stays).
      if (menu && !menu.classList.contains("fa-hc-menu")) closeMenu(false);
    } else {
      if (!chip) {
        chip = el("button", "chip link fa-team");
        chip.type = "button";
        chip.setAttribute("aria-haspopup", "menu");
        chip.addEventListener("click", () => (menu ? closeMenu(true) : openMenu(chip)));
        add(chips, chip);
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
    } else {
      if (!note) {
        note = el("span", "fa-team-note");
        note.setAttribute("role", "status");
        add(chips, note);
      } else if (!note.nextElementSibling || !note.nextElementSibling.classList.contains("fa-hc-more")) add(chips, note);
      if (note.textContent !== text) note.textContent = text;
    }
    describe(chips);
    const at = chips.parentElement;
    if (watched !== at) {
      sized.disconnect();
      sized.observe(at);
      watched = at;
    }
    fit();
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
  // A font that comes late makes the chips wider or narrower.
  if (document.fonts) document.fonts.addEventListener("loadingdone", fit);
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
