// The clipboard in a chat's frame of the shell (shell/clip.js is the page's side).
//
// A chat is a sandboxed frame inside the shell's webview. Keys pressed in it never reach the editor:
// the webview only passes on the keys of its own page, and on macOS a key the frame leaves alone does
// not come back to the Edit menu either, which is where ⌘C ⌘X ⌘V ⌘A ⌘Z ⇧⌘Z are done. So on macOS they
// are done here, on the key (`clipKey` says which; on Windows and Linux the browser does Ctrl+… in the
// frame itself). The paste is the one thing a frame cannot do itself (it has no right to read the
// clipboard): it asks the page, which pastes in its own document, for a key really pressed only, and
// passes the clipboard's text and files back here.
//
// The editor's own copy, cut, paste and select all (its Edit menu clicked, its right-click menu) act
// on the shell's page: the page passes them on as { faustianClip } and they are done here the same
// way. Copied text goes through the editor (the `copy` message), as the copy buttons' does.
(function () {
  'use strict';
  /**
   * The clipboard or editing command a key press asks for, or null.
   * @param {{key?: string, code?: string, metaKey?: boolean, ctrlKey?: boolean, shiftKey?: boolean, altKey?: boolean, isComposing?: boolean}} e
   * @param {boolean} mac ⌘ on macOS, Ctrl elsewhere
   * @returns {'copy'|'cut'|'paste'|'selectAll'|'undo'|'redo'|null}
   */
  function clipKey(e, mac) {
    if (!e || e.isComposing) { return null; }
    const key = String(e.key || '').toLowerCase();
    // The old PC keys, which Windows and Linux keep.
    if (!mac && !e.metaKey && !e.altKey) {
      if (key === 'insert' && e.shiftKey && !e.ctrlKey) { return 'paste'; }
      if (key === 'insert' && e.ctrlKey && !e.shiftKey) { return 'copy'; }
      if (key === 'delete' && e.shiftKey && !e.ctrlKey) { return 'cut'; }
    }
    const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
    if (!mod || e.altKey) { return null; }
    // The letter as typed (a Turkish F keyboard's too); a keyboard without Latin letters gives its place.
    // (Only a key with no Latin letter: Cmd+Ö on a Turkish F keyboard, where X's place is, is no cut.)
    const latin = /\p{Script=Latin}/u.test(key);
    const letter = /^[a-z]$/.test(key) ? key : !latin && /^Key[A-Z]$/.test(String(e.code || '')) ? e.code.slice(3).toLowerCase() : '';
    switch (letter) {
      case 'c': return e.shiftKey ? null : 'copy';
      case 'x': return e.shiftKey ? null : 'cut';
      // ⇧⌘V, paste and match style: the message box only takes plain text anyway.
      case 'v': return 'paste';
      case 'a': return e.shiftKey ? null : 'selectAll';
      case 'z': return e.shiftKey ? 'redo' : 'undo';
      case 'y': return mac || e.shiftKey ? null : 'redo';
      default: return null;
    }
  }
  window.FaustianClipKey = clipKey;

  const log = document.getElementById('log');
  if (!log) { return; }
  const MAC = /Mac|iPhone|iPad/.test(navigator.platform || '');
  const send = (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*');
  const toPage = (clip) => window.parent.postMessage({ faustianClip: clip }, '*');
  const input = document.getElementById('input');
  const inBox = () => !!input && document.activeElement === input;
  const selected = () => (inBox() ? input.value.slice(input.selectionStart, input.selectionEnd) : String(window.getSelection() || ''));
  /** Puts text in place of the message box's selection, as typing would (undo, the chat's own input handling). */
  const typeIn = (text) => {
    if (document.execCommand(text ? 'insertText' : 'delete', false, text)) { return; }
    input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end');
    input.dispatchEvent(new Event('input', { bubbles: true }));
  };

  /**
   * Does one clipboard command. `c` is the page's order for a paste (its text and files); none when
   * the key was pressed here.
   * @returns {boolean} whether it was done here (a key that did it is not left to the browser)
   */
  function run(op, c) {
    if (op === 'copy' || op === 'cut') {
      const text = selected();
      if (!text) { return false; }
      send({ type: 'copy', text });
      if (op === 'cut' && inBox()) { typeIn(''); }
      return true;
    }
    if (op === 'paste') {
      if (!inBox()) { return false; }
      if (!c) { toPage({ op: 'pasteKey' }); return true; }
      const files = Array.isArray(c.files) ? c.files.filter((f) => f instanceof File) : [];
      if (files.length) {
        // A picture or a file: chat.js takes it from a paste, as from the editor's own.
        const data = new DataTransfer();
        for (const f of files) { data.items.add(f); }
        input.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
      } else if (typeof c.text === 'string' && c.text) {
        typeIn(c.text);
      }
      return true;
    }
    if (op === 'selectAll') {
      if (inBox()) { input.select(); return true; }
      const range = document.createRange();
      range.selectNodeContents(log);
      window.getSelection().removeAllRanges();
      window.getSelection().addRange(range);
      return true;
    }
    if (op === 'undo' || op === 'redo') {
      // The message box's own history (what is typed, pasted and cut here is in it).
      if (!inBox()) { return false; }
      document.execCommand(op);
      return true;
    }
    return false;
  }

  // The keys, before chat.js's own (its ⌘C on the chat's text is this same copy). macOS only: on
  // Windows and Linux the browser itself does Ctrl+V, Ctrl+C, Ctrl+Z… in the frame's message box.
  window.addEventListener('keydown', (e) => {
    if (!MAC) { return; }
    const op = clipKey(e, MAC);
    if (!op || e.defaultPrevented) { return; }
    if (run(op, null)) { e.preventDefault(); e.stopPropagation(); }
  }, true);

  window.addEventListener('message', (e) => {
    const c = e.data && typeof e.data === 'object' ? e.data.faustianClip : null;
    if (!c || typeof c !== 'object' || e.source !== window.parent) { return; }
    if (['copy', 'cut', 'paste', 'selectAll'].includes(c.op)) { run(c.op, c.op === 'paste' ? c : null); }
  });
  // The window left and come back: the focus goes back into the message box if it was there (the page
  // gives this frame the focus again, shell/clip.js), unless a click put it somewhere else.
  let boxHad = false;
  let pointed = 0;
  if (input) {
    input.addEventListener('focus', () => { boxHad = true; });
    // Left for something else in this frame: not given back. Left with the frame (the window, the page): given back.
    input.addEventListener('blur', () => { boxHad = !document.hasFocus(); });
  }
  document.addEventListener('pointerdown', () => { pointed = Date.now(); }, true);
  window.addEventListener('focus', (e) => {
    if (e.target !== window) { return; }
    toPage({ op: 'focus' });
    if (!boxHad || !input) { return; }
    setTimeout(() => {
      const a = document.activeElement;
      if ((!a || a === document.body) && Date.now() - pointed > 500) { input.focus({ preventScroll: true }); }
    }, 0);
  });
  // A right click: the editor's menu, which the shell's page opens over this frame.
  document.addEventListener('contextmenu', (e) => {
    if (e.defaultPrevented) { return; }
    e.preventDefault();
    toPage({ op: 'menu', x: e.clientX, y: e.clientY });
  });
})();
