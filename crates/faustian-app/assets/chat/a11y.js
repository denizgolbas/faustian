
// The chat page for a screen reader (h5mf9j), appended to the page's focus start script. v2's
// page has the buttons' names; what is missing is put on its elements after it drew them
// (roles and aria attributes, no classes), and what happens is said in two live regions:
//
// - `#log` is a log named "Sohbet", with `aria-live="off"`: v2 draws a message anew with every
//   piece the agent writes, and a live log would read it from the start each time. A message
//   is an article ("Sen, 14:02" / "Ajan"), a permission request a group named by what it asks.
// - `#fa-live` (role status, polite): a permission request that waits for an answer ("İzin
//   istiyor: … . Bir kez izin ver, Reddet"), and the agent's answer once its turn is over (its
//   first 600 characters), how the turn ended when it did not simply end ("Limit doldu ·
//   18:00'de açılır", "Yarım kaldı"), a notice the hub wrote at the log's end (a turn that
//   failed), a message going into the queue or taken back from it, and an image attached to
//   the next message or taken off it. Nothing is said for a
//   chat's history as it loads.
// - `#fa-alert` (role alert): why a chat failed.
// - The composer is named "Mesaj"; the work mode button says what it is and its value.
// - A step's box of input and output opens and closes on a click anywhere in it. Its first
//   label ("IN") is made the button for that: a Tab stop with `aria-expanded`, Enter or Space
//   toggles it. Not the box itself: a button's content is not read as text, and the box holds
//   the command and its output.
// - The menus (the agent's commands behind "/", the work mode, the model and other settings,
//   the sub-agents) are one `#menu` that v2 fills with plain rows and a click. It is a menu
//   now: it takes focus when it opens (on the choice that is set, else the first), Up, Down,
//   Home and End move, Enter or Space picks, Tab stays inside, and when it closes focus is
//   back on what opened it, a button of the bar or a link in a message (Escape is v2's key;
//   a command that puts focus in the composer keeps it there). Each row has a role and says whether it is set; the buttons
//   that open a menu say so.
// - A sub-agent's box opens on a click on its head line. The head is a button (it holds only
//   its own words): a Tab stop with `aria-expanded`, Enter or Space opens the box, and focus
//   stays on it though v2 draws the item anew.
// - A button of the composer's bar keeps focus though v2 draws the bar anew.
// - A change's lines differ by colour only. An added line gets "+" and a removed one "−" in
//   its (empty) line number column, as generated content, so the line's own text stays as v2
//   wrote it; a reader is told "eklendi" / "silindi" for the sign (the content's alternative
//   text, where the engine knows it).
// - Focus is seen on the composer bar's buttons: v2 resets them wholesale (`all: unset`), which
//   takes the engine's focus ring with it, and only the whole composer glowed. They get a
//   ring in v2's accent colour.
// - With the system's "reduce motion" on, the page's animations (the working spinner, the
//   shimmer, the pulse) and transitions end at once, and v2's smooth scroll jumps.
// - A plan is a list whose steps say whether they are done, the queue a list; "Kopyalandı"
//   is said in the polite region when a copy button copied.
(() => {
  const log = document.getElementById("log");
  if (!log) return;
  const tr = !!(window.STR && window.STR.lang === "tr");
  // The page's language, for a reader's voice: v2's page does not say it.
  if (!document.documentElement.lang) document.documentElement.lang = tr ? "tr" : "en";
  const W = tr
    ? { log: "Sohbet", you: "Sen", agent: "Ajan", message: "Mesaj", details: "Adım ayrıntısı", settings: "Ayarlar", done: "tamamlandı", todo: "bekliyor", queue: "Sıradaki mesajlar", added: "eklendi", removed: "silindi", queued: "Sıraya eklendi", unqueued: "Sıradan çıkarıldı", back: "Metni yazı kutusunda", held: "Gönderilmedi", sendNow: "Şimdi gönder", image: "Resim", file: "Dosya", sent: "Eklenen dosyalar", attached: "Eklendi", detached: "Kaldırıldı", copyCommand: "Komutu kopyala" }
    : { log: "Conversation", you: "You", agent: "Agent", message: "Message", details: "Step details", settings: "Settings", done: "done", todo: "to do", queue: "Queued messages", added: "added", removed: "removed", queued: "Queued", unqueued: "Taken out of the queue", back: "Its text is in the message box", held: "Not sent", sendNow: "Send now", image: "Image", file: "File", sent: "Attached files", attached: "Attached", detached: "Removed", copyCommand: "Copy the command" };
  const TOGGLE = '.io[data-act="toggle"] > .row:first-child > .lab';
  const SUB = '#log > .step > .sub-head[data-act="show-sub"]';
  // What v2 keeps closed under a label until it is clicked: the agent's thoughts, the MCP
  // line's reasons, a summary, and a notice's detail ("Ayrıntı": the words of an agent that
  // did not start). A box with the label as its text and the hidden text in `.body` inside it.
  const MORE = '#log .thought[data-act="toggle-thought"]';
  // The buttons of the composer's bar that open the menu.
  const OPENERS = 'button[data-act="commands"], button[data-act="subs"], button[data-act="mode"], button[data-act="settings"], button[data-act="links"], button[data-act="account"]';
  const menu = document.getElementById("menu");
  const shown = (el) => el.getClientRects().length > 0;
  const set = (el, name, value) => {
    if (el.getAttribute(name) !== value) el.setAttribute(name, value);
  };
  const clean = (text) => String(text || "").replace(/\s+/g, " ").trim();

  // A region that is read when its text changes, and is not seen.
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
  // The signs of a change's lines, and a copy button that has focus. A style sheet made in script: the island CSP allows no
  // inline style, and the page's files are not this script's to change.
  try {
    const sheet = new CSSStyleSheet();
    const sign = (cls, mark, said) => `.diff .l.${cls} > .ln::before { content: "${mark}"; content: "${mark}" / "${said}"; }`;
    // v2 shows a copy button only under the pointer; one that has focus must be seen too. (By
    // an attribute as well: WebKit matches :focus only in the window that has the keyboard.)
    const ring = "#bar button:focus-visible, #queue .q button:focus-visible, #composer .fa-chip-x:focus-visible, .diff .sb:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }";
    const still = "@media (prefers-reduced-motion: reduce) { *, *::before, *::after { animation-duration: 0.01ms !important; animation-iteration-count: 1 !important; transition-duration: 0.01ms !important; scroll-behavior: auto !important; } }";
    sheet.replaceSync(`${sign("a", "+", W.added)} ${sign("d", "−", W.removed)} button.copy:focus, button.copy[data-fa-focus] { opacity: 1; } ${ring} ${still}`);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  } catch (e) {
    // An engine without such sheets: the lines stay as they were.
  }
  document.addEventListener("focusin", (e) => {
    if (e.target.matches && e.target.matches("button.copy")) e.target.setAttribute("data-fa-focus", "");
  });
  document.addEventListener("focusout", (e) => {
    if (e.target.removeAttribute) e.target.removeAttribute("data-fa-focus");
  });
  // v2 scrolls to a message smoothly whatever the system says about motion.
  const reduce = window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;
  const scroll = Element.prototype.scrollIntoView;
  Element.prototype.scrollIntoView = function (how) {
    const jump = reduce && reduce.matches && how && typeof how === "object" && how.behavior === "smooth";
    return scroll.call(this, jump ? { ...how, behavior: "auto" } : how);
  };
  const polite = region("fa-live", "status", "polite");
  const moreOpen = new WeakSet(); // the closed boxes (`MORE`) that are open now
  const alert = region("fa-alert", "alert", "assertive");

  const permName = (perm) => {
    const head = perm.querySelector(":scope > .head");
    return head ? [clean((head.querySelector("b") || {}).textContent), clean((head.querySelector(".sum") || {}).textContent)].filter(Boolean).join(": ") : "";
  };

  function dress() {
    set(log, "role", "log");
    set(log, "aria-live", "off");
    set(log, "aria-label", W.log);
    const input = document.getElementById("input");
    if (input) set(input, "aria-label", W.message);
    for (const el of log.querySelectorAll(":scope > .user")) {
      const time = el.querySelector(":scope > time");
      set(el, "role", "article");
      // A message that is not the owner's own carries whose it is before its time (another
      // agent's name, "Devir" for the hub's request): that is its name then, not "Sen".
      const whose = time && time.querySelector(":scope > b");
      set(el, "aria-label", whose ? clean(time.textContent) : [W.you, time ? clean(time.textContent) : ""].filter(Boolean).join(", "));
    }
    for (const el of log.querySelectorAll(":scope > .step")) {
      if (!el.querySelector(":scope > .md")) continue;
      set(el, "role", "article");
      set(el, "aria-label", W.agent);
    }
    for (const el of document.querySelectorAll(".perm")) {
      set(el, "role", "group");
      set(el, "aria-label", permName(el));
    }
    // An answer's letter (`.fa-key`, hidden from a reader) is its key: said as its shortcut.
    for (const b of log.querySelectorAll(".perm .btns button[data-act='decide']")) {
      const key = b.querySelector(":scope > .fa-key");
      if (key) set(b, "aria-keyshortcuts", clean(key.textContent));
    }
    for (const el of document.querySelectorAll(TOGGLE)) {
      set(el, "role", "button");
      set(el, "tabindex", "0");
      set(el, "aria-label", [W.details, clean(el.textContent)].filter(Boolean).join(": "));
      set(el, "aria-expanded", el.closest(".io").classList.contains("open") ? "true" : "false");
    }
    // A notice's command, on its own under the line to paste as it is: its "Kopyala" says what
    // it copies (the command is said with the notice).
    for (const b of log.querySelectorAll(":scope > .notice > pre.cmd > button.copy")) set(b, "aria-label", W.copyCommand);
    for (const el of document.querySelectorAll(MORE)) {
      const body = el.querySelector(":scope > .body");
      const open = el.classList.contains("open");
      set(el, "role", "button");
      set(el, "tabindex", "0");
      set(el, "aria-expanded", open ? "true" : "false");
      // Named by its label alone, not by the text it hides.
      set(el, "aria-label", clean(Array.from(el.childNodes, (n) => (n === body ? "" : n.textContent)).join(" ")));
      // What it shows is said when the one with focus opens: a button's own text is not
      // read on from, and the text was not there to read before.
      if (open && !moreOpen.has(el) && el === document.activeElement && body) polite.textContent = clean(body.textContent);
      if (open) moreOpen.add(el);
      else moreOpen.delete(el);
    }
    for (const el of document.querySelectorAll(SUB)) {
      set(el, "role", "button");
      set(el, "tabindex", "0");
      set(el, "aria-expanded", el.parentElement.classList.contains("shown") ? "true" : "false");
      set(el, "aria-label", Array.from(el.children).filter(shown).map((c) => clean(c.textContent)).filter(Boolean).join(", "));
    }
    for (const plan of log.querySelectorAll(".plan")) {
      const title = plan.querySelector(":scope > b");
      set(plan, "role", "list");
      set(plan, "aria-label", title ? clean(title.textContent) : "Plan");
      if (title) set(title, "aria-hidden", "true");
      for (const step of plan.querySelectorAll(":scope > div")) {
        set(step, "role", "listitem");
        set(step, "aria-label", `${clean(step.textContent).replace(/^[✓○]\s*/, "")}, ${step.classList.contains("done") ? W.done : W.todo}`);
      }
    }
    const queue = document.getElementById("queue");
    if (queue && queue.children.length) {
      set(queue, "role", "list");
      set(queue, "aria-label", W.queue);
      const waits = Array.from(queue.querySelectorAll(":scope > .q"));
      waits.forEach((q, i) => {
        set(q, "role", "listitem");
        // A held message (it waited when the hub ended, and goes only when the owner says):
        // v2 draws it as any waiting one. Its word says that it was not sent, and its ↑ sends
        // it now (v2's name for ↑ speaks of a running turn).
        if (i >= held) return;
        set(q, "data-fa-held", "");
        const word = Array.from(q.childNodes).find((n) => n.nodeType === 3);
        if (word && word.nodeValue !== W.held) word.nodeValue = W.held;
        const up = q.querySelector('button[data-act="steerQueued"]');
        if (up) {
          set(up, "aria-label", W.sendNow);
          set(up, "title", W.sendNow);
        }
      });
    }
    // Attachments (the chat pane's chips): their sign is a drawing, not a word; what went with
    // a message is a list, each one named with what it is ("Resim: shot.png").
    for (const el of document.querySelectorAll(".fa-chip-ic")) set(el, "aria-hidden", "true");
    for (const row of log.querySelectorAll(".user > .fa-sent")) {
      set(row, "role", "list");
      set(row, "aria-label", W.sent);
      for (const chip of row.querySelectorAll(":scope > .fa-chip")) {
        const name = chip.querySelector(".fa-chip-nm");
        set(chip, "role", "listitem");
        set(chip, "aria-label", `${chip.classList.contains("image") ? W.image : W.file}: ${clean(name ? name.textContent : "")}`);
      }
    }
    for (const el of document.querySelectorAll('button[data-act="settings"]')) set(el, "aria-label", `${W.settings}: ${clean(el.textContent)}`);
    for (const el of document.querySelectorAll(OPENERS)) {
      set(el, "aria-haspopup", "menu");
      set(el, "aria-expanded", menu && !menu.hidden && opener && el.matches(opener) ? "true" : "false");
    }
    dressMenu();
    for (const el of document.querySelectorAll("#log > .tail > i, button.mode > .bolt")) set(el, "aria-hidden", "true");
    modeWords();
    for (const el of document.querySelectorAll("button.mode[title]")) {
      const value = clean(Array.from(el.childNodes).filter((n) => n.nodeType === 3).map((n) => n.nodeValue).join(" "));
      set(el, "aria-label", [el.title, value].filter(Boolean).join(": "));
    }
  }

  // v2's chat skin writes the work mode in Turkish for every user (its files have no other
  // language). On an English page its words are put into English right after it wrote
  // them; v2's file stays as it is. (None of these is a name the skin would turn into Turkish
  // again: it reads the agents' own names, "accept edits", "read only".)
  const MODE_EN = {
    "Her şeyi sor": "Ask every time",
    "Düzenlemeleri onayla": "Approve edits",
    "Önce plan": "Plan first",
    Sormadan: "Without asking",
    "Salt okuma": "Reading only",
    Otomatik: "Automatic",
    Kip: "Mode",
    'Faustian her izin sorusuna "bir kez izin ver" diyor': 'Faustian answers every permission question with "allow once"',
  };
  function modeWords() {
    if (tr) return;
    for (const el of document.querySelectorAll("#bar button.mode")) {
      for (const n of el.childNodes) {
        const en = n.nodeType === 3 && MODE_EN[n.nodeValue.trim()];
        if (en) n.nodeValue = en;
      }
      if (MODE_EN[el.title]) el.title = MODE_EN[el.title];
    }
    if (!menu || menu.hidden) return;
    for (const el of menu.querySelectorAll("h6, .it > span:nth-child(2)")) {
      const en = MODE_EN[el.textContent.trim()];
      if (en) el.textContent = en;
    }
  }

  // ---- The menu ----
  let opener = null; // the selector of the bar's button that opened the menu (v2 draws the bar anew)
  let openerEl = null; // what opened it otherwise: a link in a message
  let pressed = null; // what the mouse or a key was on last (WebKit does not focus a pressed button)
  let open = false;
  const rows = () => (menu ? Array.from(menu.querySelectorAll(".it[data-pick]")).filter(shown) : []);

  function dressMenu() {
    if (!menu || menu.hidden) return;
    const heads = Array.from(menu.querySelectorAll("h6")).filter(shown);
    const from = (opener && document.querySelector(opener)) || openerEl;
    set(menu, "role", "menu");
    set(menu, "aria-label", clean((from && (from.getAttribute("aria-label") || from.textContent)) || (heads[0] || {}).textContent));
    const marks = Array.from(menu.querySelectorAll(".chk")).some((c) => clean(c.textContent));
    let section = "";
    for (const el of menu.children) {
      if (el.tagName === "H6") {
        // The rows say their section; the heading is not a thing of a menu.
        section = shown(el) ? clean(el.textContent) : "";
        set(el, "aria-hidden", "true");
        continue;
      }
      if (!el.matches(".it[data-pick]")) continue;
      const mark = el.querySelector(".chk");
      const role = el.classList.contains("tg") ? "menuitemcheckbox" : marks ? "menuitemradio" : "menuitem";
      set(el, "role", role);
      set(el, "tabindex", "-1");
      if (role !== "menuitem") set(el, "aria-checked", mark && clean(mark.textContent) ? "true" : "false");
      if (mark) set(mark, "aria-hidden", "true");
      const text = Array.from(el.children).filter((c) => c !== mark).map((c) => clean(c.textContent)).filter(Boolean).join(", ");
      set(el, "aria-label", heads.length > 1 && section ? `${section}: ${text}` : text);
    }
  }

  // The menu opened or closed: focus goes into it, and back to its button.
  function menuMoved() {
    const now = !!menu && !menu.hidden;
    if (now === open) return;
    open = now;
    const a = document.activeElement;
    if (now) {
      const at = a && a !== document.body && !menu.contains(a) ? a : pressed;
      opener = at && at.matches(OPENERS) ? `button[data-act="${at.dataset.act}"]` : null;
      openerEl = opener ? null : at;
      dressMenu();
      const all = rows();
      const to = all.find((el) => el.getAttribute("aria-checked") === "true") || all[0];
      if (to) to.focus({ preventScroll: true });
    } else if (!a || a === document.body || (menu && menu.contains(a))) {
      // (A command put focus in the composer itself: it stays there.)
      const back = opener ? document.querySelector(opener) : openerEl;
      if (back && back.isConnected && shown(back)) back.focus({ preventScroll: true });
    }
  }

  const STOPS = "button, a[href], [tabindex]";
  document.addEventListener("mousedown", (e) => {
    pressed = e.target.closest ? e.target.closest(STOPS) : null;
  }, true);
  // Before v2's own key handlers: a key in the menu is the menu's.
  document.addEventListener("keydown", (e) => {
    if (menu && !menu.contains(e.target)) pressed = e.target.closest ? e.target.closest(STOPS) : null;
    if (!menu || menu.hidden || !menu.contains(e.target) || e.isComposing) return;
    const all = rows();
    const i = all.indexOf(e.target);
    const go = (to) => {
      e.preventDefault();
      e.stopPropagation();
      const el = all[(to + all.length) % all.length];
      if (el) el.focus();
    };
    switch (e.key) {
      case "ArrowDown": return go(i + 1);
      case "ArrowUp": return go(i < 0 ? all.length - 1 : i - 1);
      case "Home": return go(0);
      case "End": return go(all.length - 1);
      case "Tab": return go(e.shiftKey ? (i < 0 ? all.length - 1 : i - 1) : i + 1);
      case "Enter":
      case " ":
        e.preventDefault();
        e.stopPropagation();
        if (i >= 0) e.target.click();
        return;
      default:
    }
  }, true);

  const asked = new Set(); // the permission requests that were said
  const copied = new WeakSet(); // the copy buttons that say "copied" now
  const failed = new WeakSet();
  const noticed = new Set(); // by place and text: v2 may draw the log's lines anew
  // A notice as it is said: its line, and the command under it when it has one (a block of its
  // own, to copy). Not its buttons ("Kopyala"), nor what it keeps closed (`MORE`, "Ayrıntı":
  // said when it is opened).
  const lineOf = (el) => {
    const copy = el.cloneNode(true);
    for (const x of copy.querySelectorAll("button, .thought")) x.remove();
    for (const x of copy.querySelectorAll("pre")) x.before(" ");
    return clean(copy.textContent);
  };
  let working = false;
  let turned = false; // a turn ran while this page was open
  let ending = ""; // the outcome line that is shown
  let waiting = 0; // how many messages wait in the queue
  let tookBack = false; // the owner pressed a queued message's ✕
  let attached = []; // the names of the images ready to go with the next message
  let tookOff = false; // the owner pressed an attached image's ✕
  document.addEventListener(
    "click",
    (e) => {
      if (e.target.closest && e.target.closest("#composer .fa-chip-x")) tookOff = true;
    },
    true,
  );
  let held = 0; // how many of the queued messages, at the front, are held (the chat's `held`)
  let heldSaid = 0; // how many of them a reader was told of
  // The chat's header as the page gets it (v2 listens to the same message).
  window.addEventListener("message", (e) => {
    const m = e.data;
    if (m && m.type === "update" && m.meta) held = Number(m.meta.held) || 0;
  });
  let waitingTexts = []; // the queued messages' texts
  let takenBack = null; // the text of one taken back, until it is in the message box again
  document.addEventListener(
    "click",
    (e) => {
      if (e.target.closest && e.target.closest('#queue button[data-act="unqueue"]')) tookBack = true;
    },
    true,
  );
  // How a turn ended when it did not simply end ("Limit doldu · 18:00'de açılır", "Yarım
  // kaldı"): the line's own words, without its sign and its buttons.
  function outcome() {
    const tail = log.querySelector(":scope > .tail.outcome");
    if (!tail) return "";
    const copy = tail.cloneNode(true);
    for (const b of copy.querySelectorAll("button")) b.remove();
    return clean(copy.textContent).replace(/^[^\p{L}\p{N}]+/u, "");
  }
  let answered = null; // the last answer that was said
  let saidAt = 0; // when the polite region last got lines from `announce`
  let saidLast = ""; // those lines
  // Lines said as one message: a full stop between them, unless a line ends its own sentence
  // (a notice does; "… gönder.. Ajan …" otherwise).
  const together = (lines) => lines.map((line, i) => (i < lines.length - 1 && !/[.!?…]$/.test(line) ? `${line}.` : line)).join(" ");

  function announce() {
    const said = []; // what the polite region gets, in the order it happened
    for (const step of log.querySelectorAll(":scope > .step.run")) {
      const perm = step.querySelector(":scope > .perm");
      const btns = perm && perm.querySelector(".btns");
      if (!btns || asked.has(step.dataset.id)) continue;
      asked.add(step.dataset.id);
      // A button's key letter (`.fa-key`) is its shortcut, not part of its name.
      const options = Array.from(btns.querySelectorAll("button")).map((b) => clean(Array.from(b.childNodes, (n) => (n.nodeType === 1 && n.classList.contains("fa-key") ? "" : n.textContent)).join("")));
      polite.textContent = `${permName(perm)}. ${options.join(", ")}`;
    }
    const now = !!log.querySelector(":scope > .tail.working");
    const was = working; // a turn ran before this drawing
    if (now) turned = true;
    if (working && !now) {
      const answers = log.querySelectorAll(":scope > .step > .md");
      const last = answers[answers.length - 1];
      const id = last && last.parentElement.dataset.id;
      // (A turn that ended with no answer has the one before it as the last: not news.)
      const users = log.querySelectorAll(":scope > .user");
      const mine = users[users.length - 1];
      const fresh = !mine || !!(mine.compareDocumentPosition(last || mine) & Node.DOCUMENT_POSITION_FOLLOWING);
      if (last && id !== answered && fresh) {
        answered = id;
        const text = clean(last.textContent);
        said.push(`${W.agent}: ${text.length > 600 ? `${text.slice(0, 600)}…` : text}`);
      }
    }
    working = now;
    // The queue: a message that went in behind a running turn, and one the owner took back.
    // (One that left because its turn came is in the log by then, and is not said; nor is one
    // that only passes through the queue on its way to an agent that was not at work.)
    const queue = document.getElementById("queue");
    const count = queue ? queue.querySelectorAll(":scope > .q").length : 0;
    const texts = queue ? Array.from(queue.querySelectorAll(":scope > .q > span"), (el) => el.textContent) : [];
    if (count > waiting && was) {
      const text = queue.querySelector(":scope > .q:last-child > span");
      said.push(`${W.queued}: ${clean(text ? text.textContent : "")}`);
    } else if (count < waiting && tookBack) {
      said.push(W.unqueued);
      // Its text comes back to the message box a moment later: said when it is there.
      takenBack = waitingTexts.find((t) => !texts.includes(t)) || null;
    }
    waitingTexts = texts;
    // An image that is ready to go with the next message, and one the owner took off again
    // (the ones that went with a message are in the log by then, and are not said).
    const ready = Array.from(document.querySelectorAll("#composer .fa-attach .fa-chip.ready .fa-chip-nm"), (el) => clean(el.textContent));
    const added = ready.filter((name, i) => ready.indexOf(name) === i && !attached.includes(name));
    const gone = attached.filter((name) => !ready.includes(name));
    if (added.length) said.push(`${W.attached}: ${added.join(", ")}`);
    if (gone.length && tookOff) said.push(`${W.detached}: ${gone.join(", ")}`);
    if (gone.length || added.length) tookOff = false;
    attached = ready;
    // Held messages that are there now (the hub is back): a reader is told that they were not
    // sent.
    const kept = Math.min(held, count);
    if (kept > heldSaid) said.push(`${W.held}: ${texts.slice(heldSaid, kept).map(clean).join(", ")}`);
    heldSaid = kept;
    const box = document.getElementById("input");
    if (takenBack && box && box.value.includes(takenBack)) {
      said.push(W.back);
      takenBack = null;
    }
    if (count !== waiting) tookBack = false;
    waiting = count;
    // v2 writes "Kopyalandı" on the button for a moment; focus is on it, so a reader says nothing.
    const done = window.STR && window.STR.copied;
    for (const el of done ? document.querySelectorAll("button.copy") : []) {
      if (clean(el.textContent) !== done) copied.delete(el);
      else if (!copied.has(el)) {
        copied.add(el);
        polite.textContent = done;
      }
    }
    // Why a chat failed is an alert. Any other notice the hub wrote at the log's end (a turn
    // that failed, a handover) is said once; the ones above it came with the history.
    const notices = log.querySelectorAll(":scope > .notice");
    notices.forEach((el, i) => {
      if (el.classList.contains("fa-failed")) {
        if (failed.has(el)) return;
        failed.add(el);
        noticed.add(`${i} ${lineOf(el)}`);
        alert.textContent = lineOf(el);
        return;
      }
      const text = lineOf(el);
      if (noticed.has(`${i} ${text}`)) return;
      noticed.add(`${i} ${text}`);
      let after = el.nextElementSibling;
      while (after && !after.matches(".user, .step")) after = after.nextElementSibling;
      if (i === notices.length - 1 && !after) said.push(text);
    });
    // A turn that stopped at a limit or half way says so last ("Limit doldu · 18:00'de açılır"):
    // one of this visit's turns, not what the chat's history ended with.
    const how = outcome();
    if (how !== ending) {
      ending = how;
      if (how && turned) said.push(how);
    }
    if (said.length) {
      // Lines that follow one another at once (a turn that failed, then the limit it ran into)
      // are one message: a reader may say only the last text a region got.
      const at = Date.now();
      const lines = together(said);
      polite.textContent = at - saidAt < 2000 && saidLast.length < 300 ? together([saidLast, lines]) : lines;
      saidAt = at;
      saidLast = lines;
    }
  }

  // Right after v2 drew (before anything is read or painted): a name must be there when focus
  // or a reader's cursor arrives. What this writes itself brings it here once more, to no change.
  // v2 draws the composer's bar anew whenever something about the chat changes (and after a
  // choice in a menu). A button of the bar that had focus gets it back, before focus.js would
  // give it to the composer.
  let barStop = null;
  document.addEventListener("focusin", (e) => {
    const inBar = e.target.closest && e.target.closest("#bar");
    const act = inBar && e.target.dataset ? e.target.dataset.act : null;
    // (The send button's act changes with the chat's state; its id does not.)
    barStop = inBar && e.target.id ? `#${e.target.id}` : act ? `#bar [data-act="${act}"]` : null;
  });
  function keepBar() {
    const a = document.activeElement;
    if (!barStop || (a && a !== document.body && a.isConnected)) return;
    const again = document.querySelector(barStop);
    if (again && !again.disabled && shown(again)) again.focus({ preventScroll: true });
  }

  // The same for a closed box under a label (`MORE`), found again by its key.
  let moreStop = null;
  document.addEventListener("focusin", (e) => {
    moreStop = e.target.matches && e.target.matches(MORE) ? e.target.dataset.key || null : null;
  });
  function keepMore() {
    const a = document.activeElement;
    if (!moreStop || (a && a !== document.body && a.isConnected)) return;
    const again = Array.from(document.querySelectorAll(MORE)).find((el) => el.dataset.key === moreStop);
    if (again) again.focus({ preventScroll: true });
  }

  // The same for a sub-agent's head, found again by its item.
  let subStop = null;
  document.addEventListener("focusin", (e) => {
    subStop = e.target.matches && e.target.matches(SUB) ? e.target.parentElement.dataset.id : null;
  });
  function keepSub() {
    const a = document.activeElement;
    if (!subStop || (a && a !== document.body && a.isConnected)) return;
    const item = Array.from(log.querySelectorAll(":scope > .step")).find((el) => el.dataset.id === subStop);
    const again = item && item.querySelector(":scope > .sub-head");
    if (again) again.focus({ preventScroll: true });
  }

  function changed() {
    menuMoved();
    dress();
    keepBar();
    keepMore();
    keepSub();
    announce();
  }
  // The click goes up to the box, where v2 listens.
  document.addEventListener("keydown", (e) => {
    if (e.defaultPrevented || e.isComposing || !e.target.matches || !e.target.matches(`${TOGGLE}, ${SUB}, ${MORE}`)) return;
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    e.target.click();
  });
  new MutationObserver(changed).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "title", "hidden"] });
  // A text put back into the message box changes no element; v2 fits the box's height to it.
  const box = document.getElementById("input");
  if (box) new MutationObserver(changed).observe(box, { attributes: true, attributeFilter: ["style"] });
  dress();
})();
