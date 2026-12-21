// Runs inside the chat frame on the phone, before chat.js: gives chat.js the strings and the
// `acquireVsCodeApi` it expects in the editor. Its messages go to the page around it, which
// encrypts them and sends them to the computer; updates come back as window messages, as in the editor.
(function () {
  'use strict';
  const host = window.parent && window.parent.FaustianPhone;
  window.STR = (host && host.strings()) || {};
  // chat.js does not put the cursor in the box when a chat opens: that would bring up the keyboard.
  window.FAUSTIAN_PHONE = true;
  window.acquireVsCodeApi = () => ({
    postMessage: (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*'),
    getState: () => null,
    setState: () => {},
  });

  // The composer's bar on a phone: the chips in one row that is swiped sideways, the buttons in a
  // row below (frame.css). chat.js writes the bar anew on every change, with the buttons among the
  // chips, so each time they are moved beside the others, and the row is put back where it was swiped to.
  const bar = document.getElementById('bar');
  if (bar) {
    let at = 0;
    const arrange = () => {
      const left = bar.querySelector('.left');
      const right = bar.querySelector('.right');
      if (!left || !right) { return; }
      const buttons = [...left.children].filter((el) => !el.classList.contains('pill'));
      if (buttons.length) { right.prepend(...buttons); }
      if (!left.dataset.swipe) {
        left.dataset.swipe = '1';
        left.scrollLeft = at;
        left.addEventListener('scroll', () => { at = left.scrollLeft; }, { passive: true });
      }
    };
    new MutationObserver(arrange).observe(bar, { childList: true });
  }
})();
