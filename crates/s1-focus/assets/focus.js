"use strict";
// Focus handover, page side (plan/03-ui-stack-deep.md §4.6). Loaded after /bridge.js by every
// island that takes part in the window's Tab order; one file for all three engines.
//
//   faustianFocus.start(init, options?)   init is what bridge.hello() resolved with (sys.init),
//                               or {reserved: []} when the list comes later with key.reserved;
//                               options {escape: false} for a page that uses Escape itself
//                               without preventDefault (then Escape never leaves the island);
//                               options {parts: {name: selector, …}} for a page that is several
//                               stops of the window's ring (see "Parts" below)
//   faustianFocus.chordOf(e)    the chord of a keydown event, or null (a bare modifier, a dead key)
//   faustianFocus.refresh()     the page drew again: report focus and the parts anew
//
// What it does once started:
// - focus.enter {entry} from the host: focus the first, last or last-focused element, or the
//   composer ([data-composer]). "restore" with nothing focused before goes to the composer if
//   the page has one, else to the element marked [data-home], else to the first element.
// - Two sentinels, one before and one after the page's content. Tab past the last element lands
//   on the end sentinel: focus.leave {dir:"next"}. Shift+Tab before the first lands on the start
//   sentinel: focus.leave {dir:"prev"}. A sentinel focused from outside the document (the
//   engine's own focus move) passes focus on to the first or last element.
// - Escape that no handler of the page used (not defaultPrevented when it reaches window):
//   focus.leave {dir:"escape"}.
// - A keydown whose chord is in the reserved list: preventDefault, stop, key.chord {chord,
//   repeat}. Never while the key belongs to an input method (isComposing or keyCode 229).
// - focus.changed {has, editable, role?, label?} whenever any of the four changes.
// - key.reserved {chords} from the host replaces the reserved list. "*" among them: every
//   keydown with a chord is sent so (the host waits for the second key of ⌘K ⌘←).
// - The focused element was taken out of the page (it drew that part again) and nothing else
//   took focus: the composer gets it, else the element marked [data-home]. A page script that
//   knows better (it finds the same element again) does so first; this runs after it.
//
// Parts: a page with a list, a header and a side panel may be three stops among the window's
// other stops (another island may come between two of them). It names them by selector; an
// element is in the part whose selector matches it or an ancestor. Then:
// - Tab on a part's last element (Shift+Tab on its first) that no handler of the page used:
//   focus.leave {dir, part}; the host says where focus goes next, perhaps back into this page.
// - focus.enter {entry, part} works inside that part; "restore" goes to the part's own last
//   element. A part with nothing to focus falls back to the whole page.
// - focus.changed also says `part` (the focused element's, if any) and `parts` (those with
//   something to focus now), so the host keeps only live parts in its ring.
// Elements outside every part (a dialog over the page) keep the browser's own Tab order.
//
// The chord text is the one of crates/s1-focus/src/chord.rs: ctrl, alt, shift, cmd in that
// order, then the key, joined by "-", lowercase.
(() => {
  const g = globalThis;
  const doc = g.document;
  const bridge = g.faustianBridge;

  const NAMED = {
    Tab: "tab", Enter: "enter", Escape: "escape", " ": "space", Backspace: "backspace", Delete: "delete",
    ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right",
    Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown",
  };
  // Keys named by position: with Shift or Option the character changes, the key does not.
  const BY_CODE = {
    Backquote: "`", Backslash: "\\", Comma: ",", Period: ".", Slash: "/", Semicolon: ";", Quote: "'",
    BracketLeft: "[", BracketRight: "]", Minus: "-", Equal: "=",
  };

  // The same keys by position, for an engine that does not name the key: WebKitGTK reports
  // Shift+Tab as key "Unidentified", code "Tab" (X sends ISO_Left_Tab for it; measured).
  const NAMED_BY_CODE = {
    Tab: "tab", Enter: "enter", NumpadEnter: "enter", Escape: "escape", Space: "space", Backspace: "backspace",
    Delete: "delete", ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right",
    Home: "home", End: "end", PageUp: "pageup", PageDown: "pagedown",
  };
  const FUNCTION_KEY = /^F([1-9]|1[0-9]|2[0-4])$/;

  function keyName(e) {
    const key = e.key;
    const code = e.code || "";
    if (Object.prototype.hasOwnProperty.call(NAMED, key)) return NAMED[key];
    if (FUNCTION_KEY.test(key)) return key.toLowerCase();
    if (key === "Unidentified") {
      if (Object.prototype.hasOwnProperty.call(NAMED_BY_CODE, code)) return NAMED_BY_CODE[code];
      if (FUNCTION_KEY.test(code)) return code.toLowerCase();
    }
    const digit = /^Digit([0-9])$/.exec(code);
    if (digit) return digit[1];
    if (Object.prototype.hasOwnProperty.call(BY_CODE, code)) return BY_CODE[code];
    if (typeof key === "string" && /^[A-Za-z]$/.test(key)) return key.toLowerCase();
    // Option on macOS turns a letter into another character; the key is still that letter.
    const letter = /^Key([A-Z])$/.exec(code);
    if (letter) return letter[1].toLowerCase();
    if (typeof key === "string" && key.length === 1 && key > " " && key <= "~") return key.toLowerCase();
    return null;
  }

  function chordOf(e) {
    const key = keyName(e);
    if (!key) return null;
    return (e.ctrlKey ? "ctrl-" : "") + (e.altKey ? "alt-" : "") + (e.shiftKey ? "shift-" : "") + (e.metaKey ? "cmd-" : "") + key;
  }

  let reserved = new Set();
  let started = false;
  let before = null; // the sentinel before the content
  let after = null; // the sentinel after the content
  let last = null; // the element that had focus last
  let parts = []; // [name, selector] of the page's parts
  const lastIn = new Map(); // part → the element that had focus last in it
  let leaving = false; // focus.leave was sent and the host has not taken the keyboard yet
  let reported = "";
  let reportQueued = false;

  const isSentinel = (el) => el === before || el === after;
  const composing = (e) => e.isComposing || e.keyCode === 229;

  function partOf(el) {
    if (!el || typeof el.closest !== "function") return null;
    const found = parts.find(([, selector]) => el.closest(selector));
    return found ? found[0] : null;
  }

  // The elements Tab stops at, in the whole page or in one part.
  function tabbables(part) {
    const all = doc.querySelectorAll("a[href], button, input, select, textarea, [tabindex], [contenteditable]");
    return Array.from(all).filter(
      (el) =>
        !isSentinel(el) && !el.disabled && el.tabIndex >= 0 && el.getClientRects().length > 0 && (!part || partOf(el) === part),
    );
  }

  function enter(entry, part) {
    leaving = false;
    let list = typeof part === "string" ? tabbables(part) : [];
    let was = lastIn.get(part);
    if (!list.length) {
      list = tabbables();
      was = last;
    }
    let el = null;
    // "restore": where focus was last. What has focus in the page now is that place, also
    // when it is no Tab stop: the page put focus there itself (a card it was asked to show,
    // focusable only from script), and the host's "enter" may come after it. Without this the
    // composer took the keyboard back from the card. Not one that cannot take focus now (it
    // was disabled while it had it): the composer takes its place.
    const now = doc.activeElement;
    const held = now && now !== doc.body && now !== doc.documentElement && !isSentinel(now) && !now.disabled && now.getClientRects().length > 0;
    if (entry === "restore" && held && (list.includes(now) || typeof part !== "string" || partOf(now) === part)) el = now;
    if (!el && entry === "restore" && was && list.includes(was)) el = was;
    // The composer when asked for, and for "restore" in a page nothing was focused in yet:
    // a chat is entered where one types.
    if (!el && (entry === "composer" || entry === "restore")) {
      el = list.find((x) => x.hasAttribute("data-composer")) || null;
    }
    // "restore" where nothing was focused yet and there is no composer: the element the page
    // marked as the place to start ([data-home]: a list's current row).
    if (!el && entry === "restore") el = list.find((x) => x.hasAttribute("data-home")) || null;
    if (!el) el = entry === "last" ? list[list.length - 1] : list[0];
    if (el) el.focus();
    queueReport();
  }

  function leave(dir, part) {
    leaving = true;
    bridge.send("focus.leave", part ? { dir, part } : { dir });
    queueReport();
  }

  const ROLES = { BUTTON: "button", A: "link", TEXTAREA: "textbox", SELECT: "combobox" };
  const TEXT_INPUTS = ["", "text", "search", "url", "tel", "email", "password", "number"];

  function describe() {
    const el = doc.activeElement;
    const real = el && el !== doc.body && el !== doc.documentElement && !isSentinel(el);
    const state = { has: doc.hasFocus() && !leaving, editable: false };
    if (parts.length) {
      const live = new Set(tabbables().map(partOf));
      state.parts = parts.map(([name]) => name).filter((name) => live.has(name));
      const part = real ? partOf(el) : null;
      if (part) state.part = part;
    }
    if (!real) return state;
    const textInput = el.tagName === "INPUT" && TEXT_INPUTS.includes((el.getAttribute("type") || "").toLowerCase());
    state.editable = textInput || el.tagName === "TEXTAREA" || el.isContentEditable === true;
    const role = el.getAttribute("role") || (textInput ? "textbox" : ROLES[el.tagName]);
    if (role) state.role = role;
    const named = el.getAttribute("aria-label") || (el.labels && el.labels[0] && el.labels[0].textContent) || el.textContent || "";
    const label = named.replace(/\s+/g, " ").trim().slice(0, 80);
    if (label) state.label = label;
    return state;
  }

  function report() {
    reportQueued = false;
    const state = describe();
    const text = JSON.stringify(state);
    if (text === reported) return;
    reported = text;
    bridge.send("focus.changed", state);
  }

  // focusout and focusin come as a pair; one report after both.
  function queueReport() {
    if (reportQueued) return;
    reportQueued = true;
    g.setTimeout(report, 0);
  }

  function onSentinel(e) {
    const dir = e.target === after ? "next" : "prev";
    const from = e.relatedTarget;
    if (from && !isSentinel(from) && doc.contains(from)) {
      // Tab moved past the content. The sentinel must not keep focus: the engine would come
      // back to it when the web view gets the keyboard again.
      e.target.blur();
      leave(dir);
    } else {
      enter(dir === "next" ? "last" : "first");
    }
  }

  function onFocusIn(e) {
    if (!isSentinel(e.target)) {
      last = e.target;
      const part = partOf(e.target);
      if (part) lastIn.set(part, e.target);
      leaving = false;
    }
    queueReport();
  }

  function onKeyDown(e) {
    if (composing(e)) return;
    const chord = chordOf(e);
    if (chord === null || !(reserved.has(chord) || reserved.has("*"))) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    bridge.send("key.chord", { chord, repeat: e.repeat === true });
  }

  function onKeyDownUnused(e) {
    if (e.defaultPrevented || composing(e) || chordOf(e) !== "escape") return;
    leave("escape");
  }

  // Tab at the edge of a part: the host decides what comes next.
  function onTabUnused(e) {
    if (e.defaultPrevented || composing(e)) return;
    const chord = chordOf(e);
    if (chord !== "tab" && chord !== "shift-tab") return;
    const el = doc.activeElement;
    const part = partOf(el);
    if (!part) return;
    const list = tabbables(part);
    if (el !== (chord === "tab" ? list[list.length - 1] : list[0])) return;
    e.preventDefault();
    leave(chord === "tab" ? "next" : "prev", part);
  }

  function sentinel() {
    const el = doc.createElement("div");
    el.tabIndex = 0;
    el.setAttribute("data-faustian-sentinel", "");
    el.setAttribute("aria-hidden", "true");
    // Set through the CSSOM: the island CSP has no 'unsafe-inline' for style attributes. At the
    // window's top left: with no place of its own a fixed box stays where it would be after the
    // page, a pixel under a page as tall as the window, and the page could be scrolled by that
    // pixel (a 15 px scrollbar on macOS and Windows with classic scrollbars, the page narrower).
    Object.assign(el.style, { position: "fixed", top: "0", left: "0", width: "1px", height: "1px", opacity: "0", outline: "none", pointerEvents: "none" });
    el.addEventListener("focus", onSentinel);
    return el;
  }

  // After the page's own mutation observers, which may have put focus back themselves.
  function recover() {
    const el = doc.activeElement;
    if (!last || last.isConnected !== false) return;
    if (el && el !== doc.body && el.isConnected !== false) {
      last = el;
      return;
    }
    last = null;
    const list = tabbables();
    const to = list.find((x) => x.hasAttribute("data-composer")) || list.find((x) => x.hasAttribute("data-home"));
    if (to) to.focus({ preventScroll: true });
    queueReport();
  }

  function setReserved(chords) {
    reserved = new Set(Array.isArray(chords) ? chords.filter((c) => typeof c === "string") : []);
  }

  function start(init, options) {
    if (started) return;
    started = true;
    const escapeLeaves = !(options && options.escape === false);
    if (options && options.parts) {
      parts = Object.entries(options.parts).filter(([, selector]) => typeof selector === "string");
    }
    setReserved(init && init.reserved);
    before = sentinel();
    after = sentinel();
    doc.body.insertBefore(before, doc.body.firstChild);
    doc.body.appendChild(after);
    // Capture on window: before any handler of the page.
    g.addEventListener("keydown", onKeyDown, true);
    // Bubble on window: after every handler of the page.
    if (escapeLeaves) g.addEventListener("keydown", onKeyDownUnused, false);
    if (parts.length) g.addEventListener("keydown", onTabUnused, false);
    doc.addEventListener("focusin", onFocusIn);
    doc.addEventListener("focusout", queueReport);
    g.addEventListener("focus", queueReport);
    g.addEventListener("blur", queueReport);
    if (g.MutationObserver) {
      const seen = () => {
        if (last && last.isConnected === false) Promise.resolve().then(recover);
      };
      new g.MutationObserver(seen).observe(doc.body, { childList: true, subtree: true });
    }
    bridge.on("focus.enter", (msg) => enter(msg.b && msg.b.entry, msg.b && msg.b.part));
    bridge.on("key.reserved", (msg) => setReserved(msg.b && msg.b.chords));
    queueReport();
  }

  // At once, not with the next task: the host should know the page's parts by the time
  // anything else the page sends after this drawing reaches it.
  function refresh() {
    if (started) report();
  }

  Object.defineProperty(g, "faustianFocus", { value: Object.freeze({ start, chordOf, refresh }) });
})();
