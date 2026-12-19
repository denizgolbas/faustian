// Runs inside the chat frame on the phone, before chat.js: gives chat.js the strings and the
// `acquireVsCodeApi` it expects in the editor. Its messages go to the page around it, which
// encrypts them and sends them to the computer; updates come back as window messages, as in the editor.
(function () {
  'use strict';
  const host = window.parent && window.parent.FaustianPhone;
  window.STR = (host && host.strings()) || {};
  window.acquireVsCodeApi = () => ({
    postMessage: (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*'),
    getState: () => null,
    setState: () => {},
  });
})();
