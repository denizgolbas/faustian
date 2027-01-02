// The real assets/focus.js (with the real s1-bridge bridge.js) under Node's own test runner,
// against a small fake DOM: three elements, focus events with relatedTarget, and keydown
// dispatch in capture and bubble order. No npm packages.
//   node --test crates/s1-focus/js/focus.test.mjs
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const here = new URL(".", import.meta.url);
const BRIDGE = readFileSync(new URL("../../s1-bridge/assets/bridge.js", here), "utf8");
const FOCUS = readFileSync(new URL("../assets/focus.js", here), "utf8");

class Target {
  constructor() {
    this.listeners = [];
  }
  addEventListener(type, fn, capture = false) {
    // true, or {capture: true}
    this.listeners.push({ type, fn, capture: capture === true || capture?.capture === true });
  }
  fire(event, capture) {
    for (const l of this.listeners) {
      if (event.stopped) return;
      if (l.type === event.type && l.capture === capture) l.fn(event);
    }
  }
}

class Element extends Target {
  constructor(doc, tagName, attrs = {}) {
    super();
    this.ownerDocument = doc;
    this.tagName = tagName.toUpperCase();
    this.attrs = { ...attrs };
    this.tabIndex = ["BUTTON", "INPUT", "A", "TEXTAREA", "SELECT"].includes(this.tagName) ? 0 : -1;
    this.disabled = false;
    this.textContent = "";
    this.style = {};
    this.visible = true;
    this.isContentEditable = false;
    this.labels = [];
  }
  getAttribute(name) {
    return Object.prototype.hasOwnProperty.call(this.attrs, name) ? this.attrs[name] : null;
  }
  setAttribute(name, value) {
    this.attrs[name] = String(value);
  }
  hasAttribute(name) {
    return Object.prototype.hasOwnProperty.call(this.attrs, name);
  }
  removeAttribute(name) {
    delete this.attrs[name];
  }
  // The fake page's parts: an element is in the part whose selector its data-part names.
  closest(selector) {
    return this.attrs["data-part"] === selector ? this : null;
  }
  getClientRects() {
    if (!this.visible) return [];
    if (this.hasAttribute("data-faustian-hint")) {
      // A badge: where its style puts it, 7 px a letter and its padding wide, 20 px high.
      const left = parseFloat(this.style.left);
      const top = parseFloat(this.style.top);
      const width = 7 * [...this.textContent].length + 12;
      return [{ left, top, right: left + width, bottom: top + 20, width, height: 20 }];
    }
    const r = this.rect || { left: 10, top: 40, width: 50, height: 20 };
    return [{ ...r, right: r.left + r.width, bottom: r.top + r.height }];
  }
  remove() {
    const all = this.ownerDocument.children;
    if (all.includes(this)) all.splice(all.indexOf(this), 1);
  }
  focus() {
    this.ownerDocument.moveFocus(this);
  }
  blur() {
    if (this.ownerDocument.activeElement === this) this.ownerDocument.moveFocus(null);
  }
}

class Document extends Target {
  constructor(win) {
    super();
    this.win = win;
    this.body = new Element(this, "body");
    this.documentElement = new Element(this, "html");
    this.children = []; // body's children in order
    this.activeElement = this.body;
    this.focused = true; // the web view has the keyboard
  }
  createElement(tag) {
    return new Element(this, tag);
  }
  add(el) {
    this.children.push(el);
    return el;
  }
  hasFocus() {
    return this.focused;
  }
  contains(el) {
    return this.children.includes(el);
  }
  querySelectorAll(selector) {
    if (selector === "[aria-keyshortcuts]") return this.children.filter((el) => el.hasAttribute("aria-keyshortcuts"));
    return this.children.filter((el) => el.tabIndex >= 0 || el.hasAttribute("tabindex"));
  }
  // Moves focus as an engine does: focusout on the old element, then focus and focusin on the
  // new one, each with the other as relatedTarget. `from` overrides the old element, for a
  // focus move that comes from outside the document.
  moveFocus(to, from = undefined) {
    const old = from !== undefined ? from : this.activeElement === this.body ? null : this.activeElement;
    this.activeElement = to || this.body;
    if (old && from === undefined) this.fire({ type: "focusout", target: old, relatedTarget: to }, false);
    if (to) {
      to.fire({ type: "focus", target: to, relatedTarget: old }, false);
      this.fire({ type: "focusin", target: to, relatedTarget: old }, false);
    }
  }
}

function page(reserved = ["ctrl-k", "f6"], options = undefined, platform = undefined) {
  const sent = [];
  const win = new Target();
  const doc = new Document(win);
  const timers = [];
  const ctx = {
    ipc: { postMessage: (text) => sent.push(JSON.parse(text)) },
    document: doc,
    addEventListener: (...a) => win.addEventListener(...a),
    setTimeout: (fn, ms) => (ms === 0 ? timers.push(fn) : setTimeout(fn, ms)),
    clearTimeout,
    Promise,
    Object,
    Array,
    JSON,
    Set,
    Math,
    String,
    innerWidth: 1200,
    innerHeight: 800,
  };
  vm.createContext(ctx);
  vm.runInContext(BRIDGE, ctx, { filename: "bridge.js" });
  vm.runInContext(FOCUS, ctx, { filename: "focus.js" });
  const one = doc.add(new Element(doc, "button"));
  one.textContent = "Bir";
  const field = doc.add(new Element(doc, "input", { type: "text" }));
  field.labels = [{ textContent: " Alan " }];
  const two = doc.add(new Element(doc, "button"));
  two.textContent = "İki";
  // body.insertBefore / appendChild: the sentinels go around the content.
  doc.body.firstChild = one;
  doc.body.insertBefore = (el) => doc.children.unshift(el);
  doc.body.appendChild = (el) => doc.children.push(el);
  ctx.faustianFocus.start({ reserved, platform }, options);
  const [before] = doc.children;
  const after = doc.children.at(-1);
  const flush = () => {
    while (timers.length) timers.shift()();
  };
  // A keydown: capture on window, the page's own handlers on document, bubble on window.
  const pageSaw = [];
  doc.addEventListener("keydown", (e) => pageSaw.push(ctx.faustianFocus.chordOf(e)));
  const press = (init) => {
    const event = {
      type: "keydown", key: "", code: "", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false,
      repeat: false, isComposing: false, keyCode: 0, defaultPrevented: false, stopped: false,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopImmediatePropagation() {
        this.stopped = true;
      },
      ...init,
    };
    win.fire(event, true);
    if (!event.stopped) doc.fire(event, false);
    if (!event.stopped) win.fire(event, false);
    flush();
    return event;
  };
  const release = (key) => {
    win.fire({ type: "keyup", key, code: "", stopped: false }, true);
    flush();
  };
  const host = (t, b) => ctx.__faustian.receive({ v: 1, t, b });
  const of = (t) => sent.filter((m) => m.t === t).map((m) => m.b);
  flush();
  return { ctx, doc, win, sent, of, one, field, two, before, after, flush, press, release, host, pageSaw };
}

const K = { key: "k", code: "KeyK" };

test("chordOf writes the one spelling", () => {
  const { ctx } = page();
  const chord = (e) => ctx.faustianFocus.chordOf({ key: "", code: "", ...e });
  for (const [e, want] of [
    [{ ...K, metaKey: true }, "cmd-k"],
    [{ key: "K", code: "KeyK", ctrlKey: true, shiftKey: true }, "ctrl-shift-k"],
    [{ key: "P", code: "KeyP", metaKey: true, shiftKey: true }, "shift-cmd-p"],
    [{ key: "F6", code: "F6" }, "f6"],
    [{ key: "F6", code: "F6", shiftKey: true }, "shift-f6"],
    [{ key: "Tab", code: "Tab", shiftKey: true }, "shift-tab"],
    [{ key: "Escape", code: "Escape" }, "escape"],
    [{ key: "Enter", code: "Enter", metaKey: true, shiftKey: true }, "shift-cmd-enter"],
    [{ key: "!", code: "Digit1", ctrlKey: true, shiftKey: true }, "ctrl-shift-1"], // Shift changes the character, not the key
    [{ key: "¡", code: "Digit1", altKey: true, metaKey: true }, "alt-cmd-1"], // so does Option on macOS
    [{ key: "∆", code: "KeyJ", altKey: true, metaKey: true }, "alt-cmd-j"],
    [{ key: "`", code: "Backquote", ctrlKey: true }, "ctrl-`"],
    [{ key: "|", code: "Backslash", metaKey: true, shiftKey: true }, "shift-cmd-\\"],
    [{ key: ",", code: "Comma", metaKey: true }, "cmd-,"],
    [{ key: " ", code: "Space" }, "space"],
    [{ key: "ArrowLeft", code: "ArrowLeft", ctrlKey: true, metaKey: true }, "ctrl-cmd-left"],
    [{ key: "ğ", code: "BracketLeft" }, "["], // Turkish Q: the key by position
    [{ key: "F24", code: "F24" }, "f24"],
    // WebKitGTK names no key for Shift+Tab; the position says which key it is.
    [{ key: "Unidentified", code: "Tab", shiftKey: true }, "shift-tab"],
    [{ key: "Unidentified", code: "F6", shiftKey: true }, "shift-f6"],
    [{ key: "Unidentified", code: "ArrowUp" }, "up"],
  ]) {
    assert.equal(chord(e), want);
  }
  for (const e of [
    { key: "Shift", code: "ShiftLeft" }, { key: "Meta", code: "MetaLeft" }, { key: "Dead", code: "" }, { key: "F25", code: "" },
    { key: "ş", code: "" }, { key: "Unidentified", code: "" }, { key: "Unidentified", code: "ShiftLeft" }, { key: "Dead", code: "Tab" },
  ]) {
    assert.equal(chord(e), null);
  }
});

test("a reserved chord goes to the host and nowhere else; others stay in the page", () => {
  const p = page();
  const reserved = p.press({ ...K, ctrlKey: true });
  assert.equal(reserved.defaultPrevented, true);
  assert.deepEqual(p.of("key.chord"), [{ chord: "ctrl-k", repeat: false }]);
  assert.deepEqual(p.pageSaw, []); // the page's own handler never saw it
  p.press({ ...K, ctrlKey: true, repeat: true });
  assert.deepEqual(p.of("key.chord")[1], { chord: "ctrl-k", repeat: true });
  // Not reserved: the same key with another modifier, a plain letter, the macOS spelling.
  for (const e of [{ ...K, ctrlKey: true, shiftKey: true }, K, { ...K, metaKey: true }]) {
    assert.equal(p.press(e).defaultPrevented, false);
  }
  assert.equal(p.of("key.chord").length, 2);
  assert.deepEqual(p.pageSaw, ["ctrl-shift-k", "k", "cmd-k"]);
});

test("never during composition: isComposing or keyCode 229", () => {
  const p = page();
  for (const e of [
    { ...K, ctrlKey: true, isComposing: true },
    { ...K, ctrlKey: true, keyCode: 229 },
    { key: "F6", code: "F6", isComposing: true },
    { key: "Escape", code: "Escape", isComposing: true },
    { key: "Escape", code: "Escape", keyCode: 229 },
  ]) {
    assert.equal(p.press(e).defaultPrevented, false);
  }
  assert.deepEqual(p.of("key.chord"), []);
  assert.deepEqual(p.of("focus.leave"), []);
  assert.equal(p.pageSaw.length, 5);
});

test("key.reserved replaces the list", () => {
  const p = page();
  p.host("key.reserved", { chords: ["cmd-j"] });
  p.press({ ...K, ctrlKey: true });
  p.press({ key: "j", code: "KeyJ", metaKey: true });
  assert.deepEqual(p.of("key.chord"), [{ chord: "cmd-j", repeat: false }]);
  p.host("key.reserved", { chords: "nope" });
  p.press({ key: "j", code: "KeyJ", metaKey: true });
  assert.equal(p.of("key.chord").length, 1);
});

test("\"*\" in the list: every key goes to the host, a bare modifier and composition not", () => {
  const p = page();
  p.host("key.reserved", { chords: ["ctrl-k", "*"] });
  for (const e of [
    { key: "ArrowLeft", code: "ArrowLeft", ctrlKey: true },
    K,
    { key: "Escape", code: "Escape" },
  ]) {
    assert.equal(p.press(e).defaultPrevented, true);
  }
  assert.equal(p.press({ key: "Shift", code: "ShiftLeft" }).defaultPrevented, false);
  assert.equal(p.press({ ...K, isComposing: true }).defaultPrevented, false);
  assert.deepEqual(
    p.of("key.chord").map((b) => b.chord),
    ["ctrl-left", "k", "escape"],
  );
  assert.deepEqual(p.of("focus.leave"), []); // Escape was the host's, not a way out
  // The wait ended: the list without "*" again.
  p.host("key.reserved", { chords: ["ctrl-k"] });
  assert.equal(p.press(K).defaultPrevented, false);
  assert.equal(p.of("key.chord").length, 3);
});

test("key.mod: the command key down alone, then up or another key; the host times the hold", () => {
  const p = page();
  p.press({ key: "Meta", code: "MetaLeft", metaKey: true });
  p.press({ key: "Meta", code: "MetaLeft", metaKey: true, repeat: true });
  p.release("Meta");
  const up = { meta: false, ctrl: false };
  assert.deepEqual(p.of("key.mod"), [{ meta: true, ctrl: false }, up]);
  // A chord on its way: Control, then K while it is down.
  p.press({ key: "Control", code: "ControlLeft", ctrlKey: true });
  p.press({ ...K, ctrlKey: true });
  p.release("Control");
  assert.deepEqual(p.of("key.mod").slice(2), [{ meta: false, ctrl: true }, up]);
  assert.deepEqual(p.of("key.chord"), [{ chord: "ctrl-k", repeat: false }]);
  // Not alone: Meta with Shift down, Control with Alt. Nothing is said.
  p.press({ key: "Meta", code: "MetaLeft", metaKey: true, shiftKey: true });
  p.press({ key: "Control", code: "ControlLeft", ctrlKey: true, altKey: true });
  assert.equal(p.of("key.mod").length, 4);
  // The page loses the keyboard while it is down.
  p.press({ key: "Meta", code: "MetaLeft", metaKey: true });
  p.win.fire({ type: "blur" }, false);
  assert.deepEqual(p.of("key.mod").slice(4), [{ meta: true, ctrl: false }, up]);
});

test("key.mod: a click or a scroll while the key is down alone or the hints show ends hint mode", () => {
  const p = page(undefined, undefined, "mac");
  const up = { meta: false, ctrl: false };
  // Nothing held, nothing shown: a click says nothing.
  p.win.fire({ type: "pointerdown" }, true);
  assert.deepEqual(p.of("key.mod"), []);
  // ⌘ down alone, then a click (⌘-click): up.
  p.press({ key: "Meta", code: "MetaLeft", metaKey: true });
  p.win.fire({ type: "pointerdown" }, true);
  assert.deepEqual(p.of("key.mod"), [{ meta: true, ctrl: false }, up]);
  // Released afterwards: said once only.
  p.release("Meta");
  assert.equal(p.of("key.mod").length, 2);
  // The hints show (the key is held in another page): a scroll here ends them.
  p.host("key.hints", { on: true });
  p.win.fire({ type: "wheel" }, true);
  assert.deepEqual(p.of("key.mod").slice(2), [up]);
  p.host("key.hints", { on: false });
  p.win.fire({ type: "wheel" }, true);
  assert.equal(p.of("key.mod").length, 3);
});

test("key.hints: a badge that does not fit is not drawn; when two touch only the page's own are left", () => {
  const p = page(undefined, undefined, "mac");
  const badges = () => p.doc.children.filter((el) => el.hasAttribute("data-faustian-hint")).map((b) => b.textContent);
  p.one.setAttribute("aria-keyshortcuts", "Meta+1");
  p.two.setAttribute("aria-keyshortcuts", "Shift+Meta+Enter");
  p.two.rect = { left: 300, top: 200, width: 80, height: 24 };
  // At the right edge: its badge would go past the page's width (1200).
  const edge = p.doc.add(new Element(p.doc, "button", { "aria-keyshortcuts": "Meta+Period" }));
  edge.rect = { left: 1190, top: 200, width: 10, height: 24 };
  p.host("key.hints", { on: true });
  assert.deepEqual(badges(), ["⌘1", "⇧⌘↵"]);
  // A narrow pane: another target right beside the second one; their badges touch. Only the
  // page's own badge is left.
  const near = p.doc.add(new Element(p.doc, "button", { "aria-keyshortcuts": "Meta+N" }));
  near.rect = { left: 330, top: 205, width: 20, height: 20 };
  p.one.setAttribute("data-hint-own", "");
  p.host("key.hints", { on: true });
  assert.deepEqual(badges(), ["⌘1"]);
  // None of its own: none at all rather than badges over badges.
  p.one.removeAttribute("data-hint-own");
  p.host("key.hints", { on: true });
  assert.deepEqual(badges(), []);
});

test("key.hints: a badge over each shown element with aria-keyshortcuts, written per system", () => {
  const targets = (p) => {
    p.one.setAttribute("aria-keyshortcuts", "Meta+Alt+J Control+Alt+J");
    p.two.setAttribute("aria-keyshortcuts", "Shift+Meta+Enter");
    p.two.rect = { left: 300, top: 200, width: 80, height: 24 };
    const hidden = p.doc.add(new Element(p.doc, "button", { "aria-keyshortcuts": "Meta+N" }));
    hidden.visible = false;
    return () => p.doc.children.filter((el) => el.hasAttribute("data-faustian-hint"));
  };
  const p = page(undefined, undefined, "mac");
  const badges = targets(p);
  p.host("key.hints", { on: true });
  assert.deepEqual(badges().map((b) => b.textContent), ["⌥⌘J", "⇧⌘↵"]);
  const [b] = badges();
  assert.equal(b.getAttribute("aria-hidden"), "true");
  assert.equal(b.style.position, "fixed");
  assert.equal(b.style.pointerEvents, "none");
  assert.equal(b.style.left, "10px");
  // On again (the host's table changed): drawn anew, not twice.
  p.one.setAttribute("aria-keyshortcuts", "Meta+K");
  p.host("key.hints", { on: true });
  assert.deepEqual(badges().map((b) => b.textContent), ["⌘K", "⇧⌘↵"]);
  p.host("key.hints", { on: false });
  assert.deepEqual(badges(), []);
  // Elsewhere: the names, joined with "+".
  const q = page(undefined, undefined, "win");
  const others = targets(q);
  q.one.setAttribute("aria-keyshortcuts", "Control+Alt+J");
  q.host("key.hints", { on: true });
  assert.deepEqual(others().map((b) => b.textContent), ["Ctrl+Alt+J", "Win+Shift+Enter"]);
  // Tab still walks the page's elements, not the badges.
  assert.equal(p.doc.children.includes(p.after), true);
});

test("focus.enter: first, last, restore, composer", () => {
  const p = page();
  p.host("focus.enter", { entry: "first" });
  assert.equal(p.doc.activeElement, p.one);
  p.host("focus.enter", { entry: "last" });
  assert.equal(p.doc.activeElement, p.two);
  p.field.focus();
  p.doc.moveFocus(null);
  p.host("focus.enter", { entry: "restore" });
  assert.equal(p.doc.activeElement, p.field);
  // No composer on the page: the first element. With one: that one.
  p.host("focus.enter", { entry: "composer" });
  assert.equal(p.doc.activeElement, p.one);
  p.field.setAttribute("data-composer", "");
  p.host("focus.enter", { entry: "composer" });
  assert.equal(p.doc.activeElement, p.field);
  // Restore with nothing focused before (a new page): the composer, since the page has one.
  const fresh = page();
  fresh.field.setAttribute("data-composer", "");
  fresh.host("focus.enter", { entry: "restore" });
  assert.equal(fresh.doc.activeElement, fresh.field);
  // An element that went away or cannot take focus is not restored to: the composer takes
  // its place, and the first element in a page without one.
  p.two.focus();
  p.two.disabled = true;
  p.host("focus.enter", { entry: "restore" });
  assert.equal(p.doc.activeElement, p.field);
  const plain = page();
  plain.two.focus();
  plain.two.disabled = true;
  plain.host("focus.enter", { entry: "restore" });
  assert.equal(plain.doc.activeElement, plain.one);
  p.host("focus.enter", {});
  assert.equal(p.doc.activeElement, p.one);
});

test("Tab past the last element and Shift+Tab before the first leave the island", () => {
  const p = page();
  p.two.focus();
  p.flush();
  // The engine's default action for Tab on the last element: focus the next one, the sentinel.
  p.after.focus();
  p.flush();
  assert.deepEqual(p.of("focus.leave"), [{ dir: "next" }]);
  assert.equal(p.doc.activeElement, p.doc.body); // the sentinel did not keep focus
  // The host has not taken the keyboard yet, but the page already says it does not have it.
  assert.deepEqual(p.of("focus.changed").at(-1), { has: false, editable: false });
  p.host("focus.enter", { entry: "first" });
  p.flush();
  assert.deepEqual(p.of("focus.changed").at(-1), { has: true, editable: false, role: "button", label: "Bir" });
  p.before.focus();
  p.flush();
  assert.deepEqual(p.of("focus.leave"), [{ dir: "next" }, { dir: "prev" }]);
  // Leaving remembered where focus was, for restore.
  p.host("focus.enter", { entry: "restore" });
  assert.equal(p.doc.activeElement, p.one);
});

test("a sentinel focused from outside the document passes focus on", () => {
  const p = page();
  // The engine's own tab-in from before the document lands on the first sentinel.
  p.doc.moveFocus(p.before, null);
  assert.equal(p.doc.activeElement, p.one);
  p.doc.moveFocus(null);
  p.doc.moveFocus(p.after, null);
  assert.equal(p.doc.activeElement, p.two);
  assert.deepEqual(p.of("focus.leave"), []);
});

test("Escape leaves only when no handler of the page used it", () => {
  const p = page();
  p.field.focus();
  p.press({ key: "Escape", code: "Escape" });
  assert.deepEqual(p.of("focus.leave"), [{ dir: "escape" }]);
  p.doc.addEventListener("keydown", (e) => e.key === "Escape" && e.preventDefault());
  p.press({ key: "Escape", code: "Escape" });
  p.press({ key: "Escape", code: "Escape", shiftKey: true });
  assert.equal(p.of("focus.leave").length, 1);
});

test("a page that keeps Escape for itself: start with escape false", () => {
  const p = page(["f6"], { escape: false });
  p.field.focus();
  p.press({ key: "Escape", code: "Escape" });
  assert.deepEqual(p.of("focus.leave"), []);
  // The rest is unchanged: reserved chords and Tab past the end still work.
  p.press({ key: "F6", code: "F6" });
  assert.deepEqual(p.of("key.chord"), [{ chord: "f6", repeat: false }]);
  p.two.focus();
  p.after.focus();
  assert.deepEqual(p.of("focus.leave"), [{ dir: "next" }]);
});

test("focus.changed: sent when it changes, with role, label and editable", () => {
  const p = page();
  assert.deepEqual(p.of("focus.changed"), [{ has: true, editable: false }]);
  p.one.focus();
  p.flush();
  p.field.focus();
  p.flush();
  p.field.focus();
  p.flush();
  assert.deepEqual(p.of("focus.changed").slice(1), [
    { has: true, editable: false, role: "button", label: "Bir" },
    { has: true, editable: true, role: "textbox", label: "Alan" },
  ]);
  // The web view lost the keyboard: the window's blur event.
  p.doc.focused = false;
  p.win.fire({ type: "blur" }, false);
  p.flush();
  assert.deepEqual(p.of("focus.changed").at(-1), { has: false, editable: true, role: "textbox", label: "Alan" });
  // The sentinels are never reported as the focused element, and never a Tab stop of the page.
  assert.equal(p.before.getAttribute("aria-hidden"), "true");
  assert.equal(p.before.tabIndex, 0);
  assert.equal(p.of("focus.changed").some((s) => s.label === ""), false);
});

test("parts: Tab leaves at a part's edge, focus.enter works inside one, focus.changed names them", () => {
  const p = page(["f6"], { parts: { a: ".a", b: ".b", c: ".c" } });
  p.one.attrs["data-part"] = ".a";
  p.field.attrs["data-part"] = ".a";
  p.two.attrs["data-part"] = ".b";
  p.host("focus.enter", { entry: "first", part: "b" });
  assert.equal(p.doc.activeElement, p.two);
  p.flush();
  assert.deepEqual(p.of("focus.changed").at(-1), {
    has: true, editable: false, parts: ["a", "b"], part: "b", role: "button", label: "İki",
  });
  // Tab on the part's last element: the host decides what comes next.
  assert.equal(p.press({ key: "Tab", code: "Tab" }).defaultPrevented, true);
  assert.deepEqual(p.of("focus.leave"), [{ dir: "next", part: "b" }]);
  p.host("focus.enter", { entry: "last", part: "a" });
  assert.equal(p.doc.activeElement, p.field);
  // Inside a part Tab is the browser's; Shift+Tab on its first element leaves.
  p.one.focus();
  assert.equal(p.press({ key: "Tab", code: "Tab" }).defaultPrevented, false);
  assert.equal(p.press({ key: "Tab", code: "Tab", shiftKey: true }).defaultPrevented, true);
  assert.deepEqual(p.of("focus.leave").at(-1), { dir: "prev", part: "a" });
  // "restore" goes to the part's own last element.
  p.host("focus.enter", { entry: "restore", part: "b" });
  assert.equal(p.doc.activeElement, p.two);
  p.host("focus.enter", { entry: "restore", part: "a" });
  assert.equal(p.doc.activeElement, p.one);
  // A part with nothing to focus: the whole page.
  p.host("focus.enter", { entry: "last", part: "c" });
  assert.equal(p.doc.activeElement, p.two);
  // The page drew again and a part lost its elements.
  p.two.visible = false;
  p.ctx.faustianFocus.refresh();
  p.flush();
  assert.deepEqual(p.of("focus.changed").at(-1).parts, ["a"]);
});

test("start is idempotent and the page API is frozen", () => {
  const p = page();
  const n = p.doc.children.length;
  p.ctx.faustianFocus.start({ reserved: [] });
  assert.equal(p.doc.children.length, n);
  p.press({ ...K, ctrlKey: true });
  assert.equal(p.of("key.chord").length, 1); // the first reserved list still holds
  assert.equal(Object.isFrozen(p.ctx.faustianFocus), true);
});
