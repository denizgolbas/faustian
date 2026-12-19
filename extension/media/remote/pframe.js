// Runs inside the Previews frame on the phone, before previewview.js: gives it the strings, the
// pdf.js addresses and the `acquireVsCodeApi` it expects in the editor. Its messages go to the page
// around it (previews.js), which asks the computer for what is needed and answers as the editor would.
(function () {
  'use strict';
  const host = window.parent && window.parent.FaustianPhone;
  window.STR = (host && host.strings()) || {};
  // Absolute, as previewview.js imports them from its own address.
  window.PDFJS_URL = new URL('chat/pdf.min.mjs', document.baseURI).href;
  window.PDFJS_WORKER_URL = new URL('chat/pdf.worker.min.mjs', document.baseURI).href;
  window.acquireVsCodeApi = () => ({
    postMessage: (msg) => window.parent.postMessage({ faustianPreview: true, msg }, '*'),
    getState: () => null,
    setState: () => {},
  });
})();
