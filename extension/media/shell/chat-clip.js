// The clipboard in a chat's frame of the shell (shell/clip.js is the page's side).
//
// The editor's copy, cut, paste and select all (⌘C ⌘X ⌘V ⌘A on macOS, through its Edit menu, and its
// right-click menu) act on the shell's page, not in this frame: the page passes them on as
// { faustianClip } and they are done here, on the message box when it has the focus, else on the
// chat's text. The text copied goes through the editor (the `copy` message), as the copy buttons'
// does. ⌘C on the chat's text was already chat.js's own; a paste is never done twice, since the
// editor's paste only comes here when the frame did not paste itself.
(function () {
  'use strict';
  const log = document.getElementById('log');
  if (!log) { return; }
  const send = (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*');
  const input = document.getElementById('input');
  const inBox = () => !!input && document.activeElement === input;
  const selected = () => (inBox() ? input.value.slice(input.selectionStart, input.selectionEnd) : String(window.getSelection() || ''));
  /** Puts text in place of the message box's selection, as typing would (undo, the chat's own input handling). */
  const typeIn = (text) => {
    if (document.execCommand(text ? 'insertText' : 'delete', false, text)) { return; }
    input.setRangeText(text, input.selectionStart, input.selectionEnd, 'end');
    input.dispatchEvent(new Event('input', { bubbles: true }));
  };
  window.addEventListener('message', (e) => {
    const c = e.data && typeof e.data === 'object' ? e.data.faustianClip : null;
    if (!c || typeof c !== 'object' || e.source !== window.parent) { return; }
    if (c.op === 'copy' || c.op === 'cut') {
      const text = selected();
      if (!text) { return; }
      send({ type: 'copy', text });
      if (c.op === 'cut' && inBox()) { typeIn(''); }
    } else if (c.op === 'paste') {
      if (!inBox()) { return; }
      const files = Array.isArray(c.files) ? c.files.filter((f) => f instanceof File) : [];
      if (files.length) {
        // A picture or a file: chat.js takes it from a paste, as from the editor's own.
        const data = new DataTransfer();
        for (const f of files) { data.items.add(f); }
        input.dispatchEvent(new ClipboardEvent('paste', { clipboardData: data, bubbles: true, cancelable: true }));
      } else if (typeof c.text === 'string' && c.text) {
        typeIn(c.text);
      }
    } else if (c.op === 'selectAll') {
      if (inBox()) { input.select(); return; }
      const range = document.createRange();
      range.selectNodeContents(log);
      window.getSelection().removeAllRanges();
      window.getSelection().addRange(range);
    }
  });
  // A right click: the editor's menu, which the shell's page opens over this frame.
  document.addEventListener('contextmenu', (e) => {
    if (e.defaultPrevented) { return; }
    e.preventDefault();
    window.parent.postMessage({ faustianClip: { op: 'menu', x: e.clientX, y: e.clientY } }, '*');
  });
})();
