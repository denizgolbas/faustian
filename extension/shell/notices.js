// Notices in the bell instead of the editor's toasts, while one of the shell's drawn areas is shown
// (Pano, Ajanlar, Projeler, İşler): a toast in the corner would cover the page. Two kinds:
// - Faustian's own messages (vscode.window.show*Message from this extension, not modal): kept here
//   with their buttons; a button pressed in the bell answers the call as the toast would have.
// - The editor's and other extensions' toasts: the frame hides them in the drawn areas and passes
//   their text (plain, cut) on; the bell offers the editor's notification centre and Kod for them.
// In Kod the editor's toasts stay as they are.

const LEVELS = ['info', 'warning', 'error'];
const MAX = 30;
const TEXT = 300;
const SOURCE = 80;

/** Whether a message goes to the bell now: the shell is open and shows one of the areas it draws. */
function routeToBell({ open, area, drawn }) {
  return !!open && typeof area === 'string' && area !== 'kod' && Array.isArray(drawn) && drawn.includes(area);
}

/** A text for the bell: a string on one line, cut. */
const line = (v, max) => String(v == null ? '' : v).replace(/\s+/g, ' ').trim().slice(0, max);

/**
 * The editor's own warnings that come in English (Faustian ships no language pack), said in Turkish
 * in the bell; any other text stays as the editor wrote it.
 */
const KNOWN = [
  [/^It is not recommended to run (.{1,40}) as root user\.?$/i, (m) => `${m[1]}’ı root kullanıcısıyla çalıştırmak önerilmez.`],
  [/^Extension host terminated unexpectedly/i, () => 'Eklentiler beklenmedik biçimde kapandı.'],
  [/^Window is not responding/i, () => 'Pencere yanıt vermiyor.'],
];
function turkish(text) {
  for (const [re, say] of KNOWN) { const m = re.exec(text); if (m) { return say(m); } }
  return text;
}

/** The toast the frame passed on (through the shell page), checked; null when it is not one. */
function toastOf(m) {
  if (!m || typeof m !== 'object') { return null; }
  if (typeof m.text !== 'string' || !m.text.trim() || m.text.length > TEXT) { return null; }
  if (m.source !== undefined && (typeof m.source !== 'string' || m.source.length > SOURCE)) { return null; }
  if (!LEVELS.includes(m.level)) { return null; }
  return { text: turkish(line(m.text, TEXT)), source: line(m.source || '', SOURCE), level: m.level };
}

class Notices {
  /** @param {() => void} changed called when the list changes */
  constructor(changed) {
    this.list = [];
    this.seq = 0;
    this.changed = changed || (() => {});
  }

  /**
   * Adds a notice. `own` ones carry the message's items and the call's resolve; the editor's ones
   * only their text. The same editor text from the same source is kept once.
   */
  add(n) {
    const notice = {
      id: `n${++this.seq}`, own: !!n.own, level: LEVELS.includes(n.level) ? n.level : 'info',
      text: line(n.text, TEXT), detail: line(n.detail || '', TEXT), source: line(n.source || '', SOURCE),
      items: Array.isArray(n.items) ? n.items.slice(0, 4) : [], resolve: typeof n.resolve === 'function' ? n.resolve : null,
      time: Date.now(),
    };
    if (!notice.text) { if (notice.resolve) { notice.resolve(undefined); } return null; }
    if (!notice.own) {
      const same = this.list.find((x) => !x.own && x.text === notice.text && x.source === notice.source);
      if (same) { return same; }
    }
    this.list.push(notice);
    // The oldest go first; a call still waiting gets no answer, as a toast that was closed.
    while (this.list.length > MAX) { const old = this.list.shift(); if (old.resolve) { old.resolve(undefined); } }
    this.changed();
    return notice;
  }

  /** A button of an own notice was pressed: the call gets that item. */
  answer(id, index) {
    const n = this.list.find((x) => x.id === id);
    if (!n || !n.own || !Number.isInteger(index) || index < 0 || index >= n.items.length) { return false; }
    this.remove(n, n.items[index]);
    return true;
  }

  /** Closed from the bell: the call gets no answer (undefined), as a closed toast. */
  dismiss(id) {
    const n = this.list.find((x) => x.id === id);
    if (!n) { return false; }
    this.remove(n, undefined);
    return true;
  }

  remove(n, value) {
    this.list.splice(this.list.indexOf(n), 1);
    if (n.resolve) { n.resolve(value); }
    this.changed();
  }
}

/** The title of a message item: a string, or a MessageItem's title. */
const itemTitle = (item) => line(typeof item === 'string' ? item : item && item.title, 40);
/** Whether a show*Message argument is the options ({ modal, detail }) and not an item. */
const isOptions = (v) => !!v && typeof v === 'object' && !('title' in v);

/**
 * Wraps window.showInformationMessage/showWarningMessage/showErrorMessage: while `route()` says so,
 * a message that is not modal goes to `notices` and its promise is answered from the bell. Returns
 * a function that puts the originals back, or null when the window's functions cannot be replaced.
 */
function wrapMessages(win, notices, route) {
  const NAMES = [['showInformationMessage', 'info'], ['showWarningMessage', 'warning'], ['showErrorMessage', 'error']];
  const originals = {};
  try {
    for (const [name, level] of NAMES) {
      const orig = win[name];
      if (typeof orig !== 'function') { continue; }
      originals[name] = orig;
      win[name] = function (message, ...rest) {
        const opts = isOptions(rest[0]) ? rest[0] : null;
        let to = false;
        try { to = !(opts && opts.modal) && route(); } catch { to = false; }
        if (!to) { return orig.call(win, message, ...rest); }
        const items = (opts ? rest.slice(1) : rest).filter((x) => itemTitle(x));
        return new Promise((resolve) => { notices.add({ own: true, level, text: message, detail: opts && opts.detail, source: 'Faustian', items, resolve }); });
      };
      if (win[name] === orig) { return null; }
    }
  } catch { return null; }
  return () => { for (const [name, orig] of Object.entries(originals)) { try { win[name] = orig; } catch { /* kept */ } } };
}

module.exports = { turkish, Notices, routeToBell, toastOf, wrapMessages, itemTitle, LEVELS, TEXT, SOURCE };
