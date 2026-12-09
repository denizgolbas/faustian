// PDF viewer: draws every page with pdf.js, lazily as pages scroll into view.
const vscodeApi = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : { postMessage() {} };
const pages = document.getElementById('pages');
const info = document.getElementById('info');
const STR = window.STR || {};
let zoom = 1;

(async () => {
  try {
    const pdfjs = await import(window.PDFJS_URL);
    // A worker cannot be started straight from another origin, so its code is fetched and started
    // from a blob. If that fails pdf.js falls back to running on the page itself.
    try {
      const code = await (await fetch(window.PDFJS_WORKER_URL)).text();
      pdfjs.GlobalWorkerOptions.workerPort = new Worker(URL.createObjectURL(new Blob([code], { type: 'text/javascript' })), { type: 'module' });
    } catch {
      pdfjs.GlobalWorkerOptions.workerSrc = window.PDFJS_WORKER_URL;
    }
    const data = new Uint8Array(await (await fetch(window.PDF_URL)).arrayBuffer());
    const doc = await pdfjs.getDocument({ data }).promise;
    info.textContent = (STR.pdfPages || '{0} pages').replace('{0}', doc.numPages);

    /** Draws one page into its canvas at the current zoom and screen density. */
    const draw = async (canvas) => {
      if (canvas.dataset.zoom === String(zoom)) { return; }
      canvas.dataset.zoom = String(zoom);
      const page = await doc.getPage(Number(canvas.dataset.page));
      const fit = Math.min((pages.clientWidth - 28) / page.getViewport({ scale: 1 }).width, 1.8) * zoom;
      const viewport = page.getViewport({ scale: fit * (window.devicePixelRatio || 1) });
      canvas.width = viewport.width;
      canvas.height = viewport.height;
      canvas.style.width = `${viewport.width / (window.devicePixelRatio || 1)}px`;
      await page.render({ canvasContext: canvas.getContext('2d'), viewport }).promise;
    };

    const seen = new IntersectionObserver((entries) => { for (const e of entries) { if (e.isIntersecting) { draw(e.target); } } }, { root: pages, rootMargin: '600px' });
    const first = await doc.getPage(1);
    const ratio = first.getViewport({ scale: 1 }).height / first.getViewport({ scale: 1 }).width;
    for (let n = 1; n <= doc.numPages; n++) {
      const canvas = document.createElement('canvas');
      canvas.className = 'page';
      canvas.dataset.page = String(n);
      // Reserve the page's space before it is drawn, so scrolling is stable.
      const width = Math.min(pages.clientWidth - 28, 1100);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${width * ratio}px`;
      pages.append(canvas);
      seen.observe(canvas);
    }
    const redraw = () => { for (const c of pages.querySelectorAll('canvas')) { c.style.height = ''; delete c.dataset.zoom; seen.unobserve(c); seen.observe(c); } };
    document.getElementById('zin').onclick = () => { zoom = Math.min(zoom * 1.2, 4); redraw(); };
    document.getElementById('zout').onclick = () => { zoom = Math.max(zoom / 1.2, 0.3); redraw(); };
    await draw(pages.querySelector('canvas'));
    vscodeApi.postMessage({ type: 'rendered', pages: doc.numPages });
  } catch (err) {
    pages.innerHTML = '';
    const note = document.createElement('div');
    note.className = 'note';
    note.textContent = `${STR.pdfFailed || 'The PDF could not be shown.'} ${err && err.message || err}`;
    pages.append(note);
    vscodeApi.postMessage({ type: 'failed', error: String(err && err.message || err) });
  }
})();
