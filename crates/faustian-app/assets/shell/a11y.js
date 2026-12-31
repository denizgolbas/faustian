
// The shell page for a screen reader (h5mf9j), appended to the page's focus start script. v2's
// files stay as they are: names, roles and states are put on its elements after it drew them
// (aria attributes, no classes).
//
// - v2's `#root` is one polite live region, and v2 draws it anew on every state: a screen
//   reader would read the page again and again. It is switched off; what happens is said in
//   `#fa-live` (role status, polite) and `#fa-alert` (role alert) instead: a chat that is not
//   the one shown asks for permission ("Chat 2 izin istiyor: …"), or stops working ("Chat 2:
//   Bitti"; such lines within five seconds of one another are said together), or fails (the
//   alert).
//   Why the new agent dialog did not start a chat is an alert too.
//   The shown chat's own page says its own.
// - The columns are named landmarks ("Sohbetler", "Sohbet: <title>", "Bağlam"), the list is
//   named, and a row is named by its chat's name, title, state and time, not by its avatar's
//   letters. The search box is named by what it searches, not by its key hint.
// - A key hint drawn in a button ("⌘J") is hidden from the name and given as
//   `aria-keyshortcuts`.
// - The list's group headings ("Bugün", "Seni bekliyor · 2") are groups that own the rows
//   under them (`aria-owns`: v2 draws heading and rows side by side). The context panel's
//   tabs (a tablist, in focus-start.js) are named.
// - The history view: its columns, its list ("Eski sohbetler"), a chat's card, the days as
//   groups, the account filter and the period as named groups of choices, the search box.
// - Focus is seen where v2 resets an element wholesale (`all: unset`, which takes the focus
//   ring with it): the search boxes, and in the new agent dialog the task box, "Klasör seç…",
//   the branch box and the switch get the ring v2 gives its other buttons. With the system's
//   "reduce motion" on, animations and transitions end at once. Both from a style sheet made
//   in script (the island CSP allows no inline style; the page's style files are v2's).
// - In the new agent dialog: the task box, the switch, the groups of choices (account, folder,
//   work place, work mode) and a menu are named.
(() => {
  const root = document.getElementById("root");
  if (!root) return;
  const set = (el, name, value) => {
    if (el && el.getAttribute(name) !== value) el.setAttribute(name, value);
  };
  const clean = (text) => String(text || "").replace(/\s+/g, " ").trim();
  // The text of what is shown in `el` (v2 keeps buttons in a row that the app's styles hide).
  const shownText = (el) =>
    clean(
      Array.from(el.childNodes)
        .map((n) => (n.nodeType === 3 ? n.nodeValue : n.nodeType === 1 && n.getClientRects().length ? shownText(n) : ""))
        .join(" "),
    );
  const textOf = (scope, sel) => {
    const el = scope.querySelector(sel);
    return el ? shownText(el) : "";
  };
  // The names this script gives, in the page's language. v2's shell page is written in Turkish
  // only (`<html lang="tr">`); the English ones are for the day it is not.
  const W = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr")
    ? { chats: "Sohbetler", open: "Açık sohbetler", chat: "Sohbet", context: "Bağlam", menu: "Sohbet menüsü", history: "Geçmiş sohbetler", picked: "Seçili sohbet", old: "Eski sohbetler", account: "Hesap", project: "Proje", period: "Dönem", asks: "izin istiyor", step: "Adım", command: "Terminal komutu" }
    : { chats: "Chats", open: "Open chats", chat: "Chat", context: "Context", menu: "Chat menu", history: "Earlier chats", picked: "The picked chat", old: "Earlier chats", account: "Account", project: "Project", period: "Period", asks: "asks for permission", step: "Step", command: "Terminal command" };

  function region(id, role, live) {
    const el = document.createElement("div");
    el.id = id;
    el.setAttribute("role", role);
    el.setAttribute("aria-live", live);
    el.setAttribute("aria-atomic", "true");
    // Through the CSSOM: the island CSP has no 'unsafe-inline' for style attributes. At the
    // page's top left: with no place of its own it stays where it would be after the page, a
    // pixel under a page as tall as the window, which could then be scrolled by that pixel.
    Object.assign(el.style, { position: "absolute", top: "0", left: "0", width: "1px", height: "1px", overflow: "hidden", clipPath: "inset(50%)", whiteSpace: "nowrap" });
    document.body.appendChild(el);
    return el;
  }
  try {
    const sheet = new CSSStyleSheet();
    const ring = [".ajanlar .switch", ".ajanlar .na-modal .linkbtn", ".ajanlar .na-modal .na-task .txt", ".ajanlar .na-modal .wt .in input", ".ajanlar.ajan .search input", ".ajanlar.hs .srch input", "#root .none.fa-signin .fa-cmd", ".na-modal .fa-setup-step .fa-cmd"]
      .map((sel) => `${sel}:focus-visible`)
      .join(", ");
    sheet.replaceSync(`${ring} { outline: 2px solid var(--ember); outline-offset: 2px; } @media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: 0.01ms !important; animation-iteration-count: 1 !important; transition-duration: 0.01ms !important; scroll-behavior: auto !important; } }`);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  } catch (e) {
    // An engine without such sheets: the page stays as v2 styled it.
  }
  const polite = region("fa-live", "status", "polite");
  const alert = region("fa-alert", "alert", "assertive");
  // What the window says outside the pages (a line under its top bar: a chat's page that did
  // not open) is said here: its own elements are in no accessibility tree.
  window.addEventListener("faustian-page", (e) => {
    const p = e.detail;
    if (p && p.page === "a11y" && p.msg && typeof p.msg.alert === "string") alert.textContent = p.msg.alert;
  });

  // "⌘⌥J" or "Ctrl+Alt+J" as aria-keyshortcuts writes it.
  const KEYS = { "⌘": "Meta", "⌥": "Alt", "⇧": "Shift", "⌃": "Control", "⏎": "Enter", "↵": "Enter" };
  const shortcut = (hint) => {
    const text = clean(hint);
    if (text.includes("+")) return text.replace(/\bCtrl\b/g, "Control").replace(/[⏎↵]/g, "Enter");
    return Array.from(text).map((ch) => KEYS[ch] || ch.toUpperCase()).join("+");
  };

  // A row is named with what it shows, in the order it is drawn: its avatar's letters, its name,
  // the time, its title, its state (and who started it). One who works the page by voice says
  // what they see ("S1'i aç"), and axe's label-content-name-mismatch wants the shown words in the
  // name, one after another (WCAG 2.5.3, label in name; mciqm9). The narrow rail shows the
  // avatar alone: the name starts with it there too, and goes on with the words not drawn.
  const rowName = (row) =>
    [textOf(row, ".av"), textOf(row, ".nm"), textOf(row, ".tm"), textOf(row, ".l2"), textOf(row, ".l3").replace(/^✓\s*/, ""), textOf(row, ".l4").replace(/^↳\s*/, "")].filter(Boolean).join(", ");

  // The list's rows read anew after a change: only those it touched. v2 keeps a row that did not
  // change as it is (ajanlar.js `railRows`), and reading all fifty of them again took most of a
  // frame on Linux' CI. A row's name and state are read from its own elements, and from
  // whether each is shown (`shownText`), which a change outside it can also change (a class on
  // a column, the window's width): then every row is read again.
  const ROW = "#root .inbox .list > .it";
  let seen = new WeakSet(); // rows read since they were last changed
  addEventListener("resize", () => {
    seen = new WeakSet();
  });
  // The rows to read for `records` (none: every row).
  function rowsFor(records) {
    const all = Array.from(root.querySelectorAll(".inbox .list > .it"));
    if (!records) return all;
    for (const r of records) {
      const at = r.target.nodeType === 1 ? r.target : r.target.parentElement;
      const row = at && at.closest(".it");
      if (row && row.matches(ROW)) seen.delete(row);
      else if (r.type === "attributes") seen = new WeakSet();
    }
    return all.filter((row) => !seen.has(row));
  }

  // A heading and the rows that follow it, up to the next heading, as one group.
  let rowIds = 0;
  let askIds = 0;
  function groups(list) {
    let group = null;
    let owned = [];
    const close = () => set(group, "aria-owns", owned.join(" "));
    for (const el of list ? list.children : []) {
      if (el.matches(".grp, .day")) {
        close();
        group = el;
        owned = [];
        set(el, "role", "group");
        set(el, "aria-label", clean(el.textContent));
        // Its text is the group's name; read once.
        for (const child of el.children) set(child, "aria-hidden", "true");
      } else if (group && el.matches(".it, button.fold, .hc")) {
        if (!el.id) el.id = `fa-row-${++rowIds}`;
        owned.push(el.id);
      }
    }
    close();
  }

  function history() {
    const hs = root.querySelector(":scope > .hs");
    if (!hs) return;
    set(hs.querySelector("aside.hs-list"), "aria-label", W.history);
    const middle = hs.querySelector("section.hs-cen");
    set(middle, "role", "region");
    set(middle, "aria-label", middle ? textOf(middle, "h1") : "");
    set(hs.querySelector("aside.hs-rp"), "aria-label", W.picked);
    const list = hs.querySelector(".hs-list .items");
    set(list, "aria-label", W.old);
    for (const card of hs.querySelectorAll(".hs-list .items > .hc")) {
      set(card, "aria-label", [textOf(card, ".n"), textOf(card, ".s"), textOf(card, ".t")].filter(Boolean).join(", "));
    }
    groups(list);
    const filter = hs.querySelector(".hs-list .flt");
    set(filter, "role", "radiogroup");
    set(filter, "aria-label", W.account);
    set(hs.querySelector(".hs-list .flt select"), "aria-label", W.project);
    for (const seg of hs.querySelectorAll(".seg")) {
      set(seg, "role", "radiogroup");
      set(seg, "aria-label", W.period);
    }
  }

  // `rows`: the list's rows to name (`rowsFor`).
  function dress(rows = rowsFor(null)) {
    set(root, "aria-live", "off");
    // The first screen (what to install, in order, then how to sign in): each thing to
    // install is a step with its place among them, and a command line says what it is.
    const steps = Array.from(root.querySelectorAll(".none.fa-setup > .fa-need"));
    steps.forEach((el, i) => {
      set(el, "role", "group");
      set(el, "aria-label", `${W.step} ${i + 1}/${steps.length}`);
    });
    // (Also the command of the new agent dialog's line that says what to install first.)
    for (const el of document.querySelectorAll("#root .none.fa-signin .fa-cmd, .na-modal .fa-setup-step .fa-cmd")) {
      set(el, "role", "textbox");
      set(el, "aria-readonly", "true");
      set(el, "aria-label", W.command);
    }
    const inbox = root.querySelector("aside.panel.inbox");
    set(inbox, "aria-label", W.chats);
    set(root.querySelector(".inbox .list"), "aria-label", W.open);
    const chat = root.querySelector("section.panel.chat");
    if (chat) {
      set(chat, "role", "region");
      set(chat, "aria-label", [W.chat, textOf(chat, ".chead h1")].filter(Boolean).join(": "));
    }
    set(root.querySelector("aside.panel.ctxp"), "aria-label", W.context);
    for (const search of root.querySelectorAll("label.search input, label.srch input")) {
      set(search, "aria-label", search.placeholder.replace(/…$/, ""));
      const hint = search.parentElement.querySelector(".kbd");
      if (hint) {
        set(hint, "aria-hidden", "true");
        set(search, "aria-keyshortcuts", shortcut(hint.textContent));
      }
    }
    for (const hint of document.querySelectorAll("button > .k, button > .kbd")) {
      set(hint, "aria-hidden", "true");
      set(hint.parentElement, "aria-keyshortcuts", shortcut(hint.textContent));
    }
    for (const row of rows) set(row, "aria-label", rowName(row));
    // A fold of the list (the chats an agent started, under it): its arrow is a drawing; that
    // it is open is the button's own `aria-expanded` (v2's).
    for (const chev of root.querySelectorAll(".inbox .list > button.fold .chev")) set(chev, "aria-hidden", "true");
    groups(root.querySelector(".inbox .list"));
    history();
    set(root.querySelector(".rowmenu"), "aria-label", W.menu);
    // A team chat's header (the app's team.js): the chip says whether its menu is open; the
    // arrow before who started the chat is not read; what came of the menu is said below
    // (`watchTeam`), not by the line itself.
    set(root.querySelector(".chead .fa-team"), "aria-expanded", document.querySelector(".fa-team-menu") ? "true" : "false");
    const by = root.querySelector(".chead .fa-started-by");
    if (by) set(by, "aria-label", clean(by.textContent).replace(/^↳\s*/, ""));
    set(root.querySelector(".chead .fa-team-note"), "aria-live", "off");

    // A question of the page's (v2's states.js `confirm`: an alert dialog named by its title;
    // closing a chat at work, forgetting one): what it explains under the title is its
    // description, so a reader says it with the question.
    for (const box of document.querySelectorAll(".st-dialog")) {
      const text = box.querySelector(".st-d-text");
      if (!text) continue;
      if (!text.id) text.id = `fa-ask-${++askIds}`;
      set(box, "aria-describedby", text.id);
    }

    const modal = document.querySelector(".na-modal");
    if (!modal) return;
    for (const el of modal.querySelectorAll(".ember, .fi")) set(el, "aria-hidden", "true");
    for (const el of modal.querySelectorAll("button.switch")) {
      const hint = el.nextElementSibling;
      // A switch with a label of its own in the grid's cell before it ("Ekip"): that is its
      // name, and the sentence beside it what it does. Else the sentence is its name.
      const cell = el.closest(".opts > *");
      const label = cell && cell.previousElementSibling && cell.previousElementSibling.matches(".k") ? clean(cell.previousElementSibling.textContent) : "";
      if (label && hint) {
        set(el, "aria-label", label);
        if (!hint.id) hint.id = `fa-ask-${++askIds}`;
        set(el, "aria-describedby", hint.id);
      } else {
        set(el, "aria-label", clean((hint || {}).textContent));
      }
    }
    // An account in the "Hesap" list is one choice (whose parts a reader does not go into): its
    // name says what it shows, its bars with what they are of ("5 saat %80", "hafta %40"), not
    // two bare numbers.
    for (const card of modal.querySelectorAll(".nacc")) {
      const bars = Array.from(card.querySelectorAll(":scope > .b > .bw")).map((w, i) => {
        const pc = w.querySelector(".pc");
        return pc && !pc.classList.contains("none") && w.getClientRects().length ? `${i === 0 ? "5 saat" : "hafta"} ${clean(pc.textContent)}` : "";
      });
      const name = [textOf(card, ".t .ell"), textOf(card, ".t .pl"), ...bars, textOf(card, ".m"), card.querySelector(".best") ? "en boş" : ""];
      set(card, "aria-label", name.filter(Boolean).join(", "));
    }
    for (const el of modal.querySelectorAll(".seg")) {
      // Its field's label ("Çalıştığı yer").
      const field = el.closest(".fld");
      set(el, "role", "radiogroup");
      set(el, "aria-label", field ? textOf(field, ".lbl") : "");
    }
    for (const el of modal.querySelectorAll(".menuwrap > .menu")) {
      // A field's list is named by the field ("Hesap"); "Şuradan devam" by its button.
      const opener = el.parentElement.querySelector(":scope > button");
      const field = el.closest(".fld");
      set(el, "role", "listbox");
      set(el, "aria-label", field ? textOf(field, ".lbl") : el.closest(".na-proj") ? "Proje" : opener ? clean(opener.textContent).replace(/\s*▾$/, "") : "");
      set(opener, "aria-expanded", "true");
    }
  }

  // What the chats that are not shown do, said when it changes.
  const states = new Map(); // a chat's name → what its row said last
  let primed = false; // the list was read once: what it says at first is not news
  // Lines of chats that stop within five seconds of one another are said together, the
  // earlier ones again: a reader may say only the last text a region got. (No timer holds a
  // line back: in a window that is not seen the system lets a page's timers sleep, a minute
  // and more, and the line would wait with them.)
  let last = 0; // when such lines were said last
  let lastLines = ""; // those lines
  function sayStopped(lines) {
    const at = Date.now();
    const text = lines.join(". ");
    polite.textContent = at - last < 5000 && lastLines && lastLines !== text ? `${lastLines}. ${text}` : text;
    last = at;
    lastLines = text;
  }
  // `rows`: the rows that may have changed (`rowsFor`); the others say what they said.
  function watch(rows) {
    const stopped = [];
    for (const row of rows) {
      const name = textOf(row, ".nm");
      const l3 = row.querySelector(".l3");
      const text = l3 ? shownText(l3).replace(/^✓\s*/, "") : "";
      const dot = l3 && l3.querySelector(".dot");
      const kind = dot && dot.classList.contains("wait") && text.startsWith("İzin:") ? "ask" : dot && dot.classList.contains("run") ? "run" : dot && dot.classList.contains("err") ? "err" : "idle";
      const was = states.get(name);
      states.set(name, kind);
      if (!primed || was === kind || was === undefined || row.classList.contains("on")) continue;
      if (kind === "ask") polite.textContent = `${name} ${W.asks}: ${clean(text.slice(5))}`;
      else if (kind === "err") alert.textContent = `${name}: ${text}`;
      else if (kind === "idle" && was === "run") stopped.push(`${name}: ${text}`);
    }
    primed = true;
    if (stopped.length) sayStopped(stopped);
  }

  // Why the new agent dialog did not start a chat (a folder that is gone, say): said when it
  // appears or changes. Focus stays in the dialog, where nothing else would read it.
  let refused = "";
  function watchDialog() {
    const err = document.querySelector(".na-modal .foot .err");
    // (The app hides the line once another folder is picked: then there is none.)
    const text = err && err.getClientRects().length ? clean(err.textContent) : "";
    if (text === refused) return;
    refused = text;
    if (text) alert.textContent = text;
  }

  // What came of a team chat's menu ("Ekip kapatıldı.", "Ekip durduruldu: 2 sohbet.", or why
  // the hub refused), said when it comes: the line is put into the header with its text, and
  // a status line that arrives with its text already in it is not read by every reader.
  let teamSaid = "";
  function watchTeam() {
    const text = textOf(root, ".chead .fa-team-note");
    if (text === teamSaid) return;
    teamSaid = text;
    if (text) polite.textContent = text;
  }

  // The first screen's next step, said when it comes (the owner installed something, or signed
  // in, and came back to the window): its heading and what it asks for. What is there when the
  // page opens is not news.
  let firstScreen = null;
  function watchFirstScreen() {
    const none = root.querySelector("section.panel.chat > .none.fa-signin");
    const key = none ? none.dataset.faSignIn || "" : "";
    const was = firstScreen;
    firstScreen = key;
    if (was === null || key === was || !key) return;
    // (While something is to be installed: the first thing of them, which is the next.)
    const head = none.querySelector("h1");
    const first = none.querySelector(".fa-need > div") || (head && head.nextElementSibling);
    polite.textContent = [head, first].filter(Boolean).map((el) => clean(el.textContent)).join(". ");
  }

  // Right after v2 drew (before anything is read or painted): a name must be there when focus
  // or a reader's cursor arrives. What this writes itself brings it here once more, to no change.
  function changed(records) {
    const rows = rowsFor(records);
    dress(rows);
    watch(rows);
    for (const row of rows) seen.add(row);
    watchDialog();
    watchFirstScreen();
    watchTeam();
  }
  // (Text put into a row as it is, `characterData`, changes its name too.)
  new MutationObserver(changed).observe(document.body, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ["class", "hidden"] });
  dress();
})();
