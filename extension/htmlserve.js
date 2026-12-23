// Serves an HTML file's folder on this computer only, so the preview panel can show the page as a
// browser would: its scripts run and the files beside it (styles, pictures, scripts) load. One
// server for all previews, on a port the system picks, bound to 127.0.0.1. Each folder is reached
// through a random word in the address, so a page elsewhere cannot guess it; only files inside the
// folder are given, never one whose name starts with a dot, and nothing is written.
const fs = require('fs');
const http = require('http');
const path = require('path');
const crypto = require('crypto');

const TYPES = {
  '.html': 'text/html; charset=utf-8', '.htm': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.mjs': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8', '.map': 'application/json; charset=utf-8', '.txt': 'text/plain; charset=utf-8', '.xml': 'application/xml; charset=utf-8', '.csv': 'text/csv; charset=utf-8',
  '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.gif': 'image/gif', '.webp': 'image/webp', '.avif': 'image/avif', '.ico': 'image/x-icon',
  '.woff': 'font/woff', '.woff2': 'font/woff2', '.ttf': 'font/ttf', '.otf': 'font/otf', '.mp4': 'video/mp4', '.webm': 'video/webm', '.mp3': 'audio/mpeg', '.wav': 'audio/wav', '.wasm': 'application/wasm', '.pdf': 'application/pdf',
};

/** Whether the preview can show this file as a page. */
const isPage = (file) => /\.html?$/i.test(String(file || ''));

let server = null;
let listening = null;
/** word -> folder (as the system names it, links followed), and back. */
const folders = new Map();
const words = new Map();

const real = (p) => { try { return fs.realpathSync(p); } catch { return null; } };

/** The file a request names, or null: inside its folder, no dot names, a file that exists. */
function fileFor(url) {
  let parts;
  try { parts = decodeURIComponent(new URL(url, 'http://x').pathname).split('/').filter(Boolean); } catch { return null; }
  const folder = folders.get(parts.shift());
  if (!folder || !parts.length || parts.some((p) => p.startsWith('.') || p.includes('\\') || p.includes('\0'))) { return null; }
  const file = real(path.join(folder, ...parts));
  if (!file || (file !== folder && !file.startsWith(folder + path.sep))) { return null; }
  try { return fs.statSync(file).isFile() ? file : null; } catch { return null; }
}

function answer(req, res) {
  // Only what the panel's own frame asks for: a page elsewhere that learned the address still
  // could not read the answer, and nothing here changes anything.
  if (req.method !== 'GET' && req.method !== 'HEAD') { res.writeHead(405).end(); return; }
  const file = fileFor(req.url);
  if (!file) { res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' }).end('Not found'); return; }
  res.writeHead(200, { 'Content-Type': TYPES[path.extname(file).toLowerCase()] || 'application/octet-stream', 'Cache-Control': 'no-store', 'X-Content-Type-Options': 'nosniff', 'Referrer-Policy': 'no-referrer' });
  if (req.method === 'HEAD') { res.end(); return; }
  fs.createReadStream(file).on('error', () => res.destroy()).pipe(res);
}

function start() {
  if (!listening) {
    listening = new Promise((resolve, reject) => {
      server = http.createServer(answer);
      server.on('error', (err) => { listening = null; server = null; reject(err); });
      server.listen(0, '127.0.0.1', () => { server.unref(); resolve(server.address().port); });
    });
  }
  return listening;
}

/**
 * The address the preview shows for an HTML file, or null when it cannot be served.
 * @param {string} file An .html file.
 * @returns {Promise<string|null>}
 */
async function urlFor(file) {
  if (!isPage(file)) { return null; }
  const full = real(file);
  if (!full) { return null; }
  const folder = path.dirname(full);
  let word = words.get(folder);
  if (!word) { word = crypto.randomBytes(16).toString('hex'); words.set(folder, word); folders.set(word, folder); }
  let port;
  try { port = await start(); } catch { return null; }
  // The time it was last written, so a page the agent changed is loaded again.
  let version = 0;
  try { version = Math.round(fs.statSync(full).mtimeMs); } catch { /* as it is */ }
  return `http://127.0.0.1:${port}/${word}/${encodeURIComponent(path.basename(full))}?v=${version}`;
}

function stop() {
  if (server) { try { server.close(); } catch { /* closed */ } }
  server = null; listening = null; folders.clear(); words.clear();
}

module.exports = { isPage, urlFor, stop, fileFor };
