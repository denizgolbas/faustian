"use strict";
// The shell page's side of the focus handover (h5mf9j; crates/faustian-app/src/focus.rs), run
// after /focus.js and before v2's scripts.
//
// - The page is up to three stops of the window's ring, its parts: the chat list (`inbox`), the
//   shown chat's header (`head`) and the context panel (`ctx`). The chat itself is another
//   island, which the host puts between `head` and `ctx`. The names are focus.rs's SHELL_PARTS.
//   Escape stays v2's own key (it closes its menus, dialogs and panels).
// - The list is one Tab stop: its rows (a chat, or a fold) take focus one at a time, Up, Down,
//   Home and End move between them, Enter or Space opens a chat's row. The stop is the row
//   that had focus last, else the shown chat's. Only that row's own buttons are Tab stops.
//   F6 into the list lands on it (`data-home`).
// - v2 draws the page anew on every state, so the rows are dressed again after each change, and
//   a row that had focus gets it back. v2's rows carry no id: a row is known again by its name
//   (the list is sorted by last activity, so its place may change), else by its place.
// - ⌘1…⌘9 (the key table's `agent.goto`) come from the host as shell.pageMsg {page: "focus",
//   msg: {goto: n}}, passed on by compat.js as a "faustian-page" event: the n-th chat row as
//   drawn is clicked.
(() => {
  const F = window.faustianFocus;
  F.start(
    { reserved: [] },
    {
      escape: false,
      parts: { inbox: "#root aside.panel.inbox", head: "#root section.panel.chat .chead", ctx: "#root aside.panel.ctxp" },
    },
  );

  const CHATS = "#root .inbox .list > .it";
  const ROWS = `${CHATS}, #root .inbox .list > button.fold`;
  const rows = () => Array.from(document.querySelectorAll(ROWS));
  let at = -1; // the row that is the list's Tab stop
  let name = null; // that row's name, to find it again after v2 drew the list anew
  let held = false; // focus was last put in the list

  const nameOf = (row) => {
    const chat = row.classList.contains("it");
    const text = row.querySelector(chat ? ".nm" : ".fl");
    return (chat ? "chat " : "fold ") + (text ? text.textContent : "");
  };

  const set = (el, name, value) => {
    if (el.getAttribute(name) !== value) el.setAttribute(name, value);
  };

  function dress() {
    const all = rows();
    if (held) {
      const again = all.findIndex((row) => nameOf(row) === name);
      if (again >= 0) at = again;
    } else {
      at = all.findIndex((row) => row.classList.contains("on"));
    }
    at = Math.max(0, Math.min(all.length - 1, at));
    name = all[at] ? nameOf(all[at]) : null;
    const list = document.querySelector("#root .inbox .list");
    if (list && all.length) set(list, "role", "listbox");
    all.forEach((row, i) => {
      const here = i === at;
      set(row, "tabindex", here ? "0" : "-1");
      if (here) set(row, "data-home", "");
      else if (row.hasAttribute("data-home")) row.removeAttribute("data-home");
      if (!row.classList.contains("it")) return;
      set(row, "role", "option");
      set(row, "aria-selected", row.classList.contains("on") ? "true" : "false");
      for (const b of row.querySelectorAll("button")) set(b, "tabindex", here ? "0" : "-1");
    });
    return all;
  }

  function redrawn() {
    const all = dress();
    const lost = !document.activeElement || document.activeElement === document.body;
    if (held && lost && all[at]) all[at].focus({ preventScroll: true });
    F.refresh();
  }

  // Focus (or a key) is in `el`: the list holds it if `el` is in a row, and that row is the stop.
  function seen(el) {
    const row = el && el.closest ? el.closest(ROWS) : null;
    held = !!row;
    if (!row || nameOf(row) === name) return;
    name = nameOf(row);
    dress();
  }

  function move(row) {
    held = true;
    name = nameOf(row);
    dress();
    row.focus();
  }

  document.addEventListener("focusin", (e) => seen(e.target));

  document.addEventListener("keydown", (e) => {
    // A page that is not the key window's gets keys but no focus events: a key says where
    // focus is, too.
    seen(e.target);
    if (e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
    const all = rows();
    const i = all.indexOf(e.target); // a row itself, not a button in it
    if (i < 0) return;
    let to = -1;
    switch (F.chordOf(e)) {
      case "up": to = Math.max(0, i - 1); break;
      case "down": to = Math.min(all.length - 1, i + 1); break;
      case "home": to = 0; break;
      case "end": to = all.length - 1; break;
      case "enter":
      case "space":
        if (!e.target.classList.contains("it")) return; // a fold is a button: its own click
        e.preventDefault();
        e.target.click();
        return;
      default: return;
    }
    e.preventDefault();
    move(all[to]);
  });

  window.addEventListener("faustian-page", (e) => {
    const d = e.detail;
    if (!d || d.page !== "focus" || !d.msg) return;
    const row = document.querySelectorAll(CHATS)[Number(d.msg.goto) - 1];
    if (row) row.click();
  });

  new MutationObserver(redrawn).observe(document.getElementById("root"), { childList: true, subtree: true });
  redrawn();
})();
