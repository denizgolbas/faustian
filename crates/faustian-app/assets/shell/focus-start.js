// The shell page's side of the focus handover (h5mf9j; crates/faustian-app/src/focus.rs), run
// after /focus.js and before v2's scripts. v2's files stay as they are: what the keyboard needs
// is put on its elements after it drew them (roles, tabindex; no classes).
//
// - The page is up to three stops of the window's ring, its parts: the chat list (`inbox`), the
//   shown chat's header (`head`) and the context panel (`ctx`). The chat itself is another
//   island, which the host puts between `head` and `ctx`. The names are focus.rs's SHELL_PARTS.
//   Escape stays v2's own key (it closes its menus, dialogs and panels).
// - The list is one Tab stop: its rows (a chat, or a fold) take focus one at a time, Up, Down,
//   Home and End move between them, Enter or Space opens a chat's row. The stop is the row
//   that had focus last, else the shown chat's. Only that row's own buttons are Tab stops.
//   F6 into the list lands on it (`data-home`). Shift+F10 (or the menu key) on a chat's row
//   opens its menu, as a right click does.
// - The context panel's tabs (v2 draws plain `<a>`s with a click) are a tablist with one Tab
//   stop, the shown tab; Left, Right, Home and End show another one and keep focus on it.
// - A layer over the page (the new agent dialog, a row's menu, a dialog of the app's own) keeps
//   the keyboard while it is there: focus goes into it, Tab and Shift+Tab go round inside it,
//   and when it closes focus is back where it was before (a row is found again by its name).
//   When another chat is shown meanwhile, the list's stop is that chat's row.
//   In a row's menu Up, Down, Home and End move between the options.
// - The new agent dialog's choices that v2 draws as plain elements with a click (the account,
//   the folder, the segments, a menu's options) are Tab stops; Enter or Space picks one.
// - v2 draws the page anew on every state and the dialog anew on every choice, so all of this
//   is put on again after each change, and an element that had focus gets it back: a row by
//   its name (v2's rows carry no id, and the list is sorted by last activity), anything else
//   by its place among the Tab stops of its part or layer.
// - The history view has the same three parts (its list, its middle, the picked chat) and its
//   list the same keys: one Tab stop, the arrows, Enter picks a chat. Its filters and its
//   period are choices like the dialog's; a chat's name in "En çok kullanan sohbetler" is a
//   link. When the view opens focus goes to its list, and back to what opened it when it
//   closes (Escape, v2's key).
// - The first screen (no chat yet: what to install, how to sign in) is the chat column's part
//   while it is there: its command lines are Tab stops, and one that has focus is selected, to
//   be copied.
// - An alert line at the page's foot (a refused call) is closed with Escape.
// - ⌘⌥J (the key table's `chat.search`) comes the same way, as msg: {search: true}: focus goes
//   to the search box that is shown.
// - ⌘1…⌘9 (the key table's `agent.goto`) come from the host as shell.pageMsg {page: "focus",
//   msg: {goto: n}}, passed on by compat.js as a "faustian-page" event: the n-th chat row as
//   drawn is clicked.
(() => {
  const F = window.faustianFocus;
  // The agents view's columns, and the history view's.
  const PARTS = {
    inbox: "#root aside.panel.inbox, #root aside.panel.hs-list",
    head: "#root section.panel.chat .chead, #root section.panel.chat > .none.fa-signin, #root section.panel.hs-cen",
    ctx: "#root aside.panel.ctxp, #root aside.panel.hs-rp",
  };
  F.start({ reserved: [] }, { escape: false, parts: PARTS });

  const STOPS = "a[href], button, input, select, textarea, [tabindex], [contenteditable]";
  const CHATS = "#root .inbox .list > .it";
  const OLD = "#root .hs-list .items > .hc"; // the history's chats
  const ROWS = `${CHATS}, #root .inbox .list > button.fold, ${OLD}`;
  const LISTS = "#root .inbox .list, #root .hs-list .items";
  const TABS = "#root .ctxp .aj-tabs > a";
  const MENU = "#root .rowmenu";
  // The menu of a team chat's "Ekip açık" (the app's team.js puts it on the body, opens it
  // with focus on its first option and closes it on Escape): Tab stays in it and the arrows
  // walk it, as in a row's menu.
  const TEAM_MENU = ".fa-team-menu";
  const MENUS = `${MENU}, ${TEAM_MENU}`;
  // The layers, the topmost first.
  const LAYERS = [".st-dialog", ".na-modal", MENU, TEAM_MENU];
  const CHOICES = ".na-modal .nacc, .na-modal .proj, .na-modal .seg > a, .na-modal .menu .o, #root .hs .seg > a, #root .hs-list .flt > span";
  const LINKS = "#root .hs .wy > span.ell";

  const shown = (el) => el.getClientRects().length > 0;
  const stops = (scope) =>
    Array.from(scope.querySelectorAll(STOPS)).filter(
      (el) => !el.disabled && el.tabIndex >= 0 && shown(el) && !el.hasAttribute("data-faustian-sentinel"),
    );
  const rows = () => Array.from(document.querySelectorAll(ROWS));
  const layerOf = (el) => LAYERS.find((sel) => el.matches(sel));
  const layer = () => {
    for (const sel of LAYERS) {
      const el = document.querySelector(sel);
      if (el && shown(el)) return el;
    }
    return null;
  };
  const nameOf = (row) => {
    if (row.matches(OLD)) return `old ${row.textContent}`;
    const chat = row.classList.contains("it");
    const text = row.querySelector(chat ? ".nm" : ".fl");
    return (chat ? "chat " : "fold ") + (text ? text.textContent : "");
  };
  const set = (el, name, value) => {
    if (el.getAttribute(name) !== value) el.setAttribute(name, value);
  };

  let at = -1; // the row that is the list's Tab stop
  let name = null; // that row's name, to find it again after v2 drew the list anew
  let held = false; // focus was last put in the list
  let shownName = null; // the shown chat's row
  // Where focus was last: {layer, index} in a layer, {row} in a list row, {part, index} in
  // another element of a part. `outside` is the last one that was not in a layer.
  let spot = null;
  let outside = null;
  let open = null; // the layer that is there now
  let view = null; // "hs" while the history view is shown, else "main"
  let before = null; // where focus was when the history view opened
  let landing = false; // the history view opened and its list was not there yet
  // Focus was put back on a stop counted from its part's first one, after v2 drew the part
  // anew: `{ spot, el }`. Other scripts add their own stops to what v2 drew (the app's options
  // in a row's menu, "Devret" in the chat's header) and their observers run after this one, so
  // the count is made again each time the page changes, until the user moves.
  let owed = null;
  let putting = false; // this script is putting focus back: it is no move of the user's

  function spotOf(el) {
    if (!el || !el.closest) return null;
    for (const sel of LAYERS) {
      const inside = el.closest(sel);
      if (!inside) continue;
      const index = stops(inside).indexOf(el);
      return index < 0 ? null : { layer: sel, index };
    }
    const row = el.closest(ROWS);
    if (row) return { row: nameOf(row) };
    for (const [part, sel] of Object.entries(PARTS)) {
      const root = el.closest(sel);
      if (!root) continue;
      const index = stops(root).indexOf(el);
      return index < 0 ? null : { part, index };
    }
    return null;
  }

  // The element a spot names now, if it is still there.
  function find(s) {
    if (!s) return null;
    if (s.row) return rows().find((row) => nameOf(row) === s.row) || null;
    const root = document.querySelector(s.layer || PARTS[s.part]);
    if (!root || !shown(root)) return null;
    const all = stops(root);
    return all[Math.min(s.index, all.length - 1)] || null;
  }

  function dress() {
    const all = rows();
    // Another chat is shown now (opened from elsewhere: ⌘ and a digit, the new agent dialog):
    // the list's stop is its row again, wherever focus was in the list.
    const on = all.find((row) => row.classList.contains("on"));
    const onName = on ? nameOf(on) : null;
    if (onName && onName !== shownName) {
      shownName = onName;
      held = false;
      if (spot && spot.row) spot = { row: onName };
      if (outside && outside.row) outside = { row: onName };
    }
    if (held) {
      const again = all.findIndex((row) => nameOf(row) === name);
      if (again >= 0) at = again;
    } else {
      at = all.findIndex((row) => row.classList.contains("on"));
    }
    at = Math.max(0, Math.min(all.length - 1, at));
    name = all[at] ? nameOf(all[at]) : null;
    const list = document.querySelector(LISTS);
    if (list && all.length) set(list, "role", "listbox");
    all.forEach((row, i) => {
      const here = i === at;
      set(row, "tabindex", here ? "0" : "-1");
      if (here) set(row, "data-home", "");
      else if (row.hasAttribute("data-home")) row.removeAttribute("data-home");
      if (row.tagName === "BUTTON") return; // a fold
      set(row, "role", "option");
      set(row, "aria-selected", row.classList.contains("on") ? "true" : "false");
      if (row.matches(CHATS)) set(row, "aria-haspopup", "menu");
      for (const b of row.querySelectorAll("button")) set(b, "tabindex", here ? "0" : "-1");
    });
    // The context panel's tabs: the shown one is the Tab stop.
    for (const tabs of document.querySelectorAll("#root .ctxp .aj-tabs")) set(tabs, "role", "tablist");
    for (const tab of document.querySelectorAll(TABS)) {
      const on = tab.classList.contains("on");
      set(tab, "role", "tab");
      set(tab, "aria-selected", on ? "true" : "false");
      set(tab, "tabindex", on ? "0" : "-1");
    }
    return all;
  }

  // The layers and the dialog's click-only choices, as the keyboard and a screen reader need them.
  function dressLayers() {
    for (const el of document.querySelectorAll(CHOICES)) {
      if (el.tagName === "BUTTON") continue;
      const option = !!el.closest(".menu");
      set(el, "tabindex", "0");
      set(el, "role", option ? "option" : "radio");
      set(el, option ? "aria-selected" : "aria-checked", el.classList.contains("on") ? "true" : "false");
    }
    for (const el of document.querySelectorAll(LINKS)) {
      set(el, "tabindex", "0");
      set(el, "role", "link");
    }
    for (const el of document.querySelectorAll(".na-modal")) set(el, "aria-modal", "true");
    for (const el of document.querySelectorAll(MENU)) {
      set(el, "role", "menu");
      for (const o of el.querySelectorAll(".o")) set(o, "role", "menuitem");
    }
  }

  // `show`: the user went there with a key, so it is scrolled into view. Not when focus is
  // only put back after v2 drew the list anew: the list must not jump under the user.
  function toRow(row, show) {
    held = true;
    name = nameOf(row);
    dress();
    row.focus({ preventScroll: true });
    if (show) row.scrollIntoView({ block: "nearest" });
  }

  // Focus back on the stop `s` names, which is `el` as the page is now. `spot` stays what it
  // was: the stop may be further on than the part has stops yet (see `owed`).
  function putBack(s, el) {
    owed = { spot: s, el };
    putting = true;
    el.focus({ preventScroll: true });
    putting = false;
  }

  // Focus into a layer: where it was in it, else its first stop.
  function into(L) {
    const all = stops(L);
    const was = spot && spot.layer === layerOf(L) ? all[Math.min(spot.index, all.length - 1)] : null;
    if (was) putBack(spot, was);
    else if (all[0]) all[0].focus({ preventScroll: true });
  }

  // The first screen's command lines (what to install, how to sign in: the app's firstrun.js)
  // are stops, so that a keyboard reaches them. One that has focus is selected whole: Copy (⌘C,
  // the Edit menu) then takes the command, with no mouse to drag over it.
  // (Also the command of the new agent dialog's line that says what to install first.)
  const COMMANDS = "#root .none.fa-signin .fa-cmd, .na-modal .fa-setup-step .fa-cmd";
  document.addEventListener("focusin", (e) => {
    if (!e.target.matches || !e.target.matches(COMMANDS)) return;
    window.getSelection().selectAllChildren(e.target);
  });
  document.addEventListener("focusout", (e) => {
    if (e.target.matches && e.target.matches(COMMANDS)) window.getSelection().removeAllRanges();
  });

  function redrawn() {
    for (const el of document.querySelectorAll(COMMANDS)) if (el.tabIndex !== 0) el.tabIndex = 0;
    dressLayers();
    const all = dress();
    const L = layer();
    const now = L ? layerOf(L) : null;
    if (now !== open) {
      // A layer that went away: focus goes back to where it was before it (with nothing
      // before it, focus.js puts it on the list's stop).
      if (spot && spot.layer && spot.layer !== now) spot = outside;
      open = now;
    }
    // The history view opened (focus goes to its list) or closed (back to what opened it).
    const shown = document.querySelector("#root > .hs") ? "hs" : "main";
    let entered = false;
    if (shown !== view) {
      if (shown === "hs" && view) {
        before = spot;
        spot = null;
        held = false;
        entered = true;
        landing = true;
      } else if (view === "hs") {
        spot = before;
        held = !!(spot && spot.row);
        if (held) name = spot.row;
      }
      view = shown;
    }
    const a = document.activeElement;
    const lost = !a || a === document.body || !a.isConnected;
    if (L) {
      if (lost || !L.contains(a)) into(L);
    } else if (landing && shown === "hs" && all[at]) {
      // The history's chats came a moment after the view, while focus waited on its "back"
      // button (v2 does not draw that column anew, so focus is not lost): it goes on to them.
      landing = false;
      toRow(all[at]);
    } else if (lost && (spot || entered || (landing && shown === "hs"))) {
      // A row that is gone (its chat was closed): the list's stop, else the column's first.
      // (The history view just opened, `landing`: its middle may come a pass after the view, as
      // on Windows, so its "back" button is looked for again until focus is somewhere.)
      const column = document.querySelector(PARTS.inbox);
      // (An empty history: its "back" button, not its search box, where v2's Escape does
      // not leave the view.)
      const back = shown === "hs" ? document.querySelector("#root .hs .hs-cen button.iconbtn") : null;
      const first = () => all[at] || back || (column && stops(column)[0]);
      const there = spot ? find(spot) : null;
      const el = spot ? there || (spot.row ? first() : null) : first();
      if (el && el.matches(ROWS)) toRow(el);
      else if (el && el === there) putBack(spot, el);
      else if (el) el.focus({ preventScroll: true });
    }
    // The part may have more stops now than when focus was put back: the same count again.
    if (owed && document.activeElement === owed.el) {
      const el = find(owed.spot);
      if (el && el !== owed.el) putBack(owed.spot, el);
    }
    F.refresh();
  }

  // Focus (or a key, or the mouse) is on `el`.
  function seen(el) {
    const s = spotOf(el);
    if (!s) return;
    spot = s;
    if (!s.layer) outside = s;
    held = !!s.row;
    if (s.row && s.row !== name) {
      name = s.row;
      dress();
    }
  }

  document.addEventListener("focusin", (e) => {
    if (putting) return;
    owed = null;
    const L = layer();
    if (L && !L.contains(e.target) && !e.target.hasAttribute("data-faustian-sentinel")) into(L);
    else seen(e.target);
  });
  // WebKit does not focus a button the mouse presses: the press says where the user is, too.
  document.addEventListener(
    "mousedown",
    (e) => {
      landing = false;
      owed = null;
      seen(e.target.closest ? e.target.closest(STOPS) : null);
    },
    true,
  );

  // Keys in a layer: Tab goes round inside it, the arrows walk a menu, Enter or Space picks a
  // choice that is not a button (a button's own click is the browser's).
  function layerKey(e, chord, L) {
    const all = stops(L);
    const i = all.indexOf(document.activeElement);
    const go = (to) => {
      e.preventDefault();
      const el = all[(to + all.length) % all.length];
      if (el) el.focus();
    };
    if (chord === "tab") return go(i + 1);
    if (chord === "shift-tab") return go(i < 0 ? all.length - 1 : i - 1);
    if (L.matches(MENUS)) {
      if (chord === "down") return go(i + 1);
      if (chord === "up") return go(i < 0 ? all.length - 1 : i - 1);
      if (chord === "home") return go(0);
      if (chord === "end") return go(all.length - 1);
    }
    const t = e.target;
    if ((chord === "enter" || chord === "space") && t.matches && t.matches(CHOICES) && t.tagName !== "BUTTON") {
      e.preventDefault();
      t.click();
    }
  }

  document.addEventListener("keydown", (e) => {
    // A key says where focus is, too.
    landing = false;
    owed = null;
    seen(e.target);
    if (e.defaultPrevented || e.isComposing || e.keyCode === 229) return;
    const chord = F.chordOf(e);
    const L = layer();
    if (L) return layerKey(e, chord, L);
    // The alert line at the page's foot (a call the hub refused: the app's rowmenu.js) takes no
    // focus, and its "Kapat" is in no column. Escape closes it, before anything else Escape
    // would do here.
    const said = chord === "escape" ? document.querySelector(".fa-notice button") : null;
    if (said) {
      e.preventDefault();
      e.stopImmediatePropagation();
      said.click();
      return;
    }
    const chat = e.target.closest ? e.target.closest(CHATS) : null;
    if (chat && (chord === "shift-f10" || e.key === "ContextMenu")) {
      // v2 opens the row's menu on a right click, where the pointer is.
      e.preventDefault();
      const r = chat.getBoundingClientRect();
      const at = { bubbles: true, cancelable: true, clientX: r.left + 24, clientY: r.top + r.height / 2 };
      chat.dispatchEvent(new MouseEvent("contextmenu", at));
      return;
    }
    // A choice or a link that v2 draws as a plain element with a click.
    if ((chord === "enter" || chord === "space") && e.target.matches(`${CHOICES}, ${LINKS}`) && e.target.tagName !== "BUTTON") {
      e.preventDefault();
      e.target.click();
      return;
    }
    const tab = e.target.closest ? e.target.closest(TABS) : null;
    if (tab) {
      // Showing a tab draws the panel anew; focus comes back to the panel's Tab stop, the
      // tab that is shown then. Only the tabs on screen: the app hides those with nothing
      // behind them (app.css).
      const tabs = Array.from(document.querySelectorAll(TABS)).filter((t) => t.getClientRects().length > 0);
      const i = tabs.indexOf(tab);
      const to = { left: i - 1, right: i + 1, home: 0, end: tabs.length - 1, enter: i, space: i };
      if (!Object.prototype.hasOwnProperty.call(to, chord)) return;
      e.preventDefault();
      tabs[(to[chord] + tabs.length) % tabs.length].click();
      return;
    }
    const all = rows();
    const i = all.indexOf(e.target); // a row itself, not a button in it
    if (i < 0) return;
    let to = -1;
    switch (chord) {
      case "up": to = Math.max(0, i - 1); break;
      case "down": to = Math.min(all.length - 1, i + 1); break;
      case "home": to = 0; break;
      case "end": to = all.length - 1; break;
      case "enter":
      case "space":
        if (e.target.tagName === "BUTTON") return; // a fold is a button: its own click
        e.preventDefault();
        e.target.click();
        return;
      default: return;
    }
    e.preventDefault();
    toRow(all[to], true);
  });

  window.addEventListener("faustian-page", (e) => {
    const d = e.detail;
    if (!d || d.page !== "focus" || !d.msg) return;
    // ⌘⌥J (the key table's `chat.search`): the search box that is shown, the list's or the
    // history's. v2's own handler never sees the key: the app keeps it.
    if (d.msg.search) {
      const box = Array.from(document.querySelectorAll("#root .ajan .search input, #root .hs .srch input")).find(shown);
      if (box) {
        box.focus();
        box.select();
      }
      return;
    }
    const row = document.querySelectorAll(CHATS)[Number(d.msg.goto) - 1];
    if (row) row.click();
  });

  // v2's dialog is a child of body, shown and hidden with `hidden`.
  new MutationObserver(redrawn).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden"] });
  redrawn();
})();
