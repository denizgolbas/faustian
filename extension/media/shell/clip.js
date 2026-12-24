// The clipboard for the sandboxed frames of a page: the chats (Ajanlar's, Kod's dock) and the
// documents Ajanlar's review shows.
//
// The editor does copy, cut, paste and select all of a webview (its Edit menu, its right-click menu)
// on the webview's own page: this one. A frame is a page of its own, so they did nothing there. Here
// they are passed on to the frame that has the focus, as { faustianClip }, and it does them itself (a
// chat: shell/chat-clip.js); a frame that cannot reach the editor answers a copy with
// { faustianClip: { op: 'copied', text } }. Keys pressed in a frame never reach the editor at all:
// the frame does them on the key, and asks this page for the one it cannot do, the paste
// ({ op: 'pasteKey' }). A frame asks for the editor's right-click menu the same way: it is opened
// from this page, where the editor looks for it.
(function () {
  'use strict';
  /**
   * @param {() => HTMLIFrameElement[]} served this page's frames that take the clipboard's orders
   * @param {(text: string) => void} [copied] puts a frame's copied text on the clipboard
   */
  window.FaustianClip = function relay(served, copied) {
    /** The served frame with the focus, or null (the focus is in this page itself). */
    const focused = () => { const a = document.activeElement; return a && a.tagName === 'IFRAME' && served().includes(a) ? a : null; };
    const tell = (frame, clip) => frame.contentWindow.postMessage({ faustianClip: clip }, '*');

    for (const op of ['copy', 'cut', 'paste']) {
      document.addEventListener(op, (e) => {
        const frame = focused();
        if (!frame) { return; }
        // Nothing of this page is copied over the chat's; the chat says what is.
        e.preventDefault();
        const clip = { op };
        if (op === 'paste' && e.clipboardData) {
          clip.text = e.clipboardData.getData('text/plain');
          // A pasted picture or file: the chat keeps it as it keeps a dropped one.
          clip.files = Array.from(e.clipboardData.files || []);
        }
        tell(frame, clip);
      });
    }
    // Select all starts on this page's body: in the chat it selects the chat's text, not this page's.
    document.addEventListener('selectstart', (e) => {
      const frame = focused();
      if (!frame || (e.target !== document.body && e.target !== document.documentElement)) { return; }
      e.preventDefault();
      tell(frame, { op: 'selectAll' });
    });
    // The window left and come back (another app, another window): the editor gives this page the focus
    // again, but not the frame that had it, so the next key would go nowhere. It goes back to that frame
    // (which puts it back in its message box), unless a click put it somewhere else.
    let left = null;
    let pointed = 0;
    // The frame the focus went into: it keeps it while the window is away, however often it comes back.
    window.addEventListener('blur', (e) => { if (e.target === window) { left = focused() || left; } });
    // Something of this page itself took the focus: no frame is to get it back.
    document.addEventListener('focusin', (e) => {
      const t = e.target;
      if (t && t.tagName === 'IFRAME' && served().includes(t)) { left = t; } else if (t && t !== document.body && t !== document.documentElement) { left = null; }
    });
    document.addEventListener('pointerdown', () => { pointed = Date.now(); }, true);
    window.addEventListener('focus', (e) => {
      if (e.target !== window) { return; }
      const frame = left;
      if (!frame) { return; }
      setTimeout(() => {
        const a = document.activeElement;
        const lost = !a || a === document.body || a === document.documentElement;
        if (lost && Date.now() - pointed > 500 && frame.isConnected && served().includes(frame) && frame.getClientRects().length) { frame.focus(); }
      }, 0);
    });
    window.addEventListener('message', (e) => {
      const d = e.data;
      const c = d && typeof d === 'object' ? d.faustianClip : null;
      if (!c || typeof c !== 'object') { return; }
      const frame = served().find((f) => f.contentWindow === e.source);
      if (!frame) { return; }
      // A frame took the focus (a click in it): it is the one to get it back.
      if (c.op === 'focus') { left = frame; return; }
      if (c.op === 'copied') { if (copied && typeof c.text === 'string' && c.text) { copied(c.text); } return; }
      // ⌘V (Ctrl+V) pressed in a frame, which may not read the clipboard: pasted here, in this page,
      // whose paste (above) hands the clipboard's text and files to the frame with the focus.
      if (c.op === 'pasteKey') { if (focused() === frame) { document.execCommand('paste'); } return; }
      // A right click in a frame: the editor's menu (cut, copy, paste) opens where it was, over the frame.
      if (c.op !== 'menu') { return; }
      const x = Number(c.x);
      const y = Number(c.y);
      if (!Number.isFinite(x) || !Number.isFinite(y)) { return; }
      const r = frame.getBoundingClientRect();
      frame.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true, clientX: r.left + x, clientY: r.top + y }));
    });
  };
})();
