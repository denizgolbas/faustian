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

  // A round button above the composer that leads to the end of the chat, shown while the chat is
  // scrolled away from it. chat.js follows new output only when the chat is at its end (within
  // 80px, the same measure as here), so further up nothing tells that more has come: the button
  // then carries a mark. An update that brings items is new output; it is seen here before
  // chat.js draws it, so where the chat stood is still known.
  const log = document.getElementById('log');
  const dock = document.getElementById('dock');
  if (log && dock) {
    const jump = document.createElement('button');
    jump.id = 'jump';
    jump.type = 'button';
    jump.hidden = true;
    jump.textContent = '↓';
    jump.setAttribute('aria-label', window.STR.phoneToBottom || '');
    dock.append(jump);
    let fresh = false;
    const away = () => log.scrollHeight - log.scrollTop - log.clientHeight >= 80;
    const show = () => {
      const far = away();
      if (!far) { fresh = false; }
      jump.hidden = !far;
      jump.classList.toggle('fresh', fresh);
    };
    jump.addEventListener('click', () => log.scrollTo({ top: log.scrollHeight, behavior: 'smooth' }));
    log.addEventListener('scroll', show, { passive: true });
    window.addEventListener('message', (e) => {
      const m = e.data;
      if (m && m.type === 'update' && !m.full && Array.isArray(m.items) && m.items.length && away()) { fresh = true; }
    });
    // The chat grows without being scrolled (new items, a step opened), and the log gets shorter
    // (the keyboard, a permission card): the button is looked at again each time.
    new MutationObserver(show).observe(log, { childList: true, subtree: true, attributes: true, attributeFilter: ['class'] });
    if (window.ResizeObserver) { new ResizeObserver(show).observe(log); }
  }
})();
