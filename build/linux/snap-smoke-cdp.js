// Checks a running Faustian window over the Chrome DevTools Protocol, for the snap smoke test
// (snap-smoke.sh): the workbench has loaded, the Faustian extension's status bar item is there,
// and a screenshot is saved. No dependencies: Node 22's own fetch and WebSocket.
// Usage: node snap-smoke-cdp.js <debugging port> <screenshot.png> [seconds to wait]
const fs = require('fs');

const [port, shot, wait = '120'] = process.argv.slice(2);
const until = Date.now() + Number(wait) * 1000;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function page() {
  while (Date.now() < until) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const found = list.find((p) => p.type === 'page' && /workbench/.test(p.url));
      if (found) { return found; }
    } catch { /* not listening yet */ }
    await sleep(1000);
  }
  throw new Error('no workbench page on the debugging port');
}

function session(url) {
  const ws = new WebSocket(url);
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id && waiting.has(m.id)) { waiting.get(m.id)(m); waiting.delete(m.id); }
  };
  const ready = new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = () => reject(new Error('cannot connect to the page')); });
  const send = (method, params = {}) => new Promise((resolve) => { const n = ++id; waiting.set(n, resolve); ws.send(JSON.stringify({ id: n, method, params })); });
  const evaluate = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true })).result?.result?.value;
  return { ready, send, evaluate, close: () => ws.close() };
}

(async () => {
  const p = await page();
  const s = session(p.webSocketDebuggerUrl);
  await s.ready;
  let state = null;
  while (Date.now() < until) {
    state = await s.evaluate(`({
      title: document.title,
      workbench: !!document.querySelector('.monaco-workbench'),
      statusbar: [...document.querySelectorAll('.statusbar-item')].map((e) => e.textContent.trim()).filter(Boolean),
    })`);
    if (state && state.workbench && state.statusbar.some((t) => t.includes('New Agent'))) { break; }
    await sleep(1000);
  }
  const shotResult = await s.send('Page.captureScreenshot', { format: 'png' });
  if (shotResult.result && shotResult.result.data) { fs.writeFileSync(shot, Buffer.from(shotResult.result.data, 'base64')); }
  s.close();
  console.log(JSON.stringify(state));
  const ok = state && state.workbench && /Faustian/.test(state.title) && state.statusbar.some((t) => t.includes('New Agent'));
  process.exit(ok ? 0 : 1);
})().catch((err) => { console.error(err.message); process.exit(1); });
