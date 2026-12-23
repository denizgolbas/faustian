// Kod's agent dock (docs/plans/redesign/5-kod.html, the right column): the chat shown, with its agent,
// task and state, and a row of the other chats to switch to. The extension's side is shell/kod.js.
// A chat is the same page Ajanlar shows (media/chat.js), run in a sandboxed frame (scripts only, an
// opaque origin); its messages are passed on only from its own frame and only of known kinds. Built
// with createElement/textContent: no data goes through innerHTML.
(function () {
  'use strict';
  const vscode = acquireVsCodeApi();
  const NONCE = document.currentScript && document.currentScript.nonce;
  const LOGOS = document.body.dataset.logos || '';
  const KINDS = new Set(['ready', 'send', 'cancel', 'decide', 'option', 'unqueue', 'steerQueued', 'autoApprove', 'signin', 'link', 'mcpRefresh', 'handover', 'openFile', 'openDiff', 'showSubagent', 'openLink', 'copy', 'attach', 'dropFile', 'dropFailed']);
  const STATE_TAG = { permission: ['wait', 'BEKLİYOR'], running: ['run', 'ÇALIŞIYOR'], starting: ['run', 'BAŞLIYOR'], idle: ['idle', 'BOŞTA'], sleeping: ['idle', 'UYUYOR'], ended: ['idle', 'BİTTİ'], failed: ['err', 'HATA'] };
  const HEX = /^#[0-9a-f]{6}$/i;
  const MAX_FRAMES = 4;
  const SCRIPT_END = /<\/script/gi;
  const STYLE_END = /<\/style/gi;
  const post = (m) => vscode.postMessage(m);

  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) { e.className = cls; } if (text != null) { e.textContent = String(text); } return e; };
  const initials = (name) => String(name || '').trim().split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0].toLocaleUpperCase('tr')).join('') || '•';
  const avatar = (c, size) => {
    const a = el('div', `av ${size}`, initials(c.name));
    if (HEX.test(c.color || '')) { a.style.setProperty('--c', c.color); }
    if (c.tool && size !== 'xs') { const t = el('span', 'tool'); const img = el('img'); img.src = `${LOGOS}${c.tool}.svg`; img.alt = ''; if (['grok', 'opencode'].includes(c.tool)) { img.className = 'mono'; } t.append(img); a.append(t); }
    return a;
  };

  const root = document.getElementById('root');
  const list = el('div', 'k-chats');
  const head = el('div', 'k-dh');
  const slot = el('div', 'k-slot');
  const empty = el('div', 'k-empty');
  root.append(head, list, slot, empty);

  let state = { chats: [], current: null };
  /** id -> { frame, used } */
  const frames = new Map();
  const asked = new Set();
  // The editor's copy, cut, paste and select all, and its right-click menu, for the chat (shell/clip.js).
  if (window.FaustianClip) { window.FaustianClip(() => [...frames.values()].map((f) => f.frame)); }

  function openFrame(d) {
    if (typeof d.id !== 'string' || !Array.isArray(d.css) || !Array.isArray(d.js)) { return; }
    const was = frames.get(d.id);
    if (was) { was.frame.remove(); }
    const shim = `window.STR = ${JSON.stringify(d.strings || {}).replace(/</g, '\\u003c')};
window.AGENT = ${JSON.stringify(d.agent || {}).replace(/</g, '\\u003c')};
window.acquireVsCodeApi = () => ({ postMessage: (msg) => window.parent.postMessage({ faustianChat: true, msg }, '*'), getState: () => null, setState: () => {} });
(() => { const focus = HTMLTextAreaElement.prototype.focus; let first = true; HTMLTextAreaElement.prototype.focus = function (...a) { if (first) { first = false; return undefined; } return focus.apply(this, a); }; })();
(() => { const log = document.getElementById('log'); let end = true;
  log.addEventListener('scroll', () => { if (log.clientHeight > 0) { end = log.scrollHeight - log.scrollTop - log.clientHeight < 80; } });
  new ResizeObserver(() => { if (end && log.clientHeight > 0) { log.scrollTop = log.scrollHeight; } }).observe(log); })();`;
    // (The chat's page puts the focus in its message box when it loads: beside the code the editor keeps it.)
    // (A chat drawn while the dock had no size would stay at its top: while at its end, it stays there.)
    // The editor's theme variables (--vscode-*, the tokens' colours), as this page has them.
    const vars = (document.documentElement.getAttribute('style') || '').replace(/[<>"&]/g, '');
    const doc = `<!DOCTYPE html><html lang="tr" style="${vars}"><head><meta charset="utf-8"><style>${d.css.map(String).join('\n').replace(STYLE_END, '<\\/style')}</style></head><body class="k-docked">
<div id="log"></div><div id="dock"><div id="queue"></div><div id="composer"><textarea id="input" rows="1"></textarea><div id="bar"></div></div></div><div id="menu" hidden></div>
<script nonce="${NONCE}">${shim}<\/script>${d.js.map((j) => `<script nonce="${NONCE}">${String(j).replace(SCRIPT_END, '<\\/script')}<\/script>`).join('')}</body></html>`;
    const frame = document.createElement('iframe');
    // No allow-same-origin: an opaque origin, with no reach into this page or acquireVsCodeApi.
    frame.setAttribute('sandbox', 'allow-scripts');
    frame.className = 'k-chatframe';
    frame.title = 'Sohbet';
    frame.srcdoc = doc;
    slot.append(frame);
    frames.set(d.id, { frame, used: Date.now() });
    while (frames.size > MAX_FRAMES) {
      const [oldId, old] = [...frames.entries()].filter(([id]) => id !== state.current).sort((x, y) => x[1].used - y[1].used)[0] || [];
      if (!old) { break; }
      old.frame.remove();
      frames.delete(oldId);
      asked.delete(oldId);
    }
    show();
  }

  window.addEventListener('message', (e) => {
    // From a chat's frame: its own frame only, its known kinds only, tagged here with its chat id.
    for (const [id, f] of frames) {
      if (e.source !== f.frame.contentWindow) { continue; }
      const d = e.data;
      if (d && d.faustianChat === true && d.msg && typeof d.msg === 'object' && KINDS.has(d.msg.type)) { post({ op: 'chatMsg', id, msg: d.msg }); }
      return;
    }
    const m = e.data;
    if (!m || typeof m !== 'object') { return; }
    if (m.op === 'state' && Array.isArray(m.chats)) { state = { chats: m.chats, current: typeof m.current === 'string' ? m.current : null }; draw(); return; }
    if (m.op === 'chatOpen') { openFrame(m); return; }
    if (m.op === 'chatMsg' && typeof m.id === 'string') { const f = frames.get(m.id); if (f) { f.frame.contentWindow.postMessage(m.msg, '*'); } }
  });

  /** The current chat's frame shows; the others stay loaded, hidden. */
  function show() {
    for (const [id, f] of frames) { f.frame.classList.toggle('off', id !== state.current); if (id === state.current) { f.used = Date.now(); } }
  }

  function draw() {
    const held = new Set(state.chats.map((c) => c.id));
    for (const [id, f] of frames) { if (!held.has(id)) { f.frame.remove(); frames.delete(id); asked.delete(id); } }
    const c = state.chats.find((x) => x.id === state.current) || null;
    document.body.classList.toggle('none', !c);
    // The chat's agent, its task and its state (5-kod .dh).
    head.replaceChildren();
    if (c) {
      head.append(avatar(c, 'sm'));
      const who = el('div', 'grow');
      who.append(el('div', 'k-name ell', c.name), el('div', 'k-topic ell', c.topic || ' '));
      const [tone, text] = STATE_TAG[c.state] || ['idle', String(c.state || '').toLocaleUpperCase('tr')];
      const open = el('button', 'k-icon', '↗');
      open.type = 'button';
      open.title = 'Ajanlar\'da aç';
      open.addEventListener('click', () => post({ op: 'openAjanlar', id: c.id }));
      head.append(who, el('span', `tag ${tone}`, text), open);
    }
    // The other chats, to switch to; and a new one.
    list.replaceChildren();
    list.classList.toggle('off', state.chats.length < 2);
    for (const x of state.chats) {
      const b = el('button', `k-chat${x.id === state.current ? ' on' : ''}`);
      b.type = 'button';
      b.title = `${x.name}${x.topic ? ` · ${x.topic}` : ''}`;
      const dot = el('span', `dot ${x.state === 'permission' ? 'wait' : ['running', 'starting'].includes(x.state) ? 'run' : 'idle'}`);
      b.append(avatar(x, 'xs'), el('span', 'ell', x.name.split(/\s+/)[0]), dot);
      b.addEventListener('click', () => post({ op: 'pick', id: x.id }));
      list.append(b);
    }
    const add = el('button', 'k-chat add', '+');
    add.type = 'button';
    add.title = 'Yeni ajan';
    add.addEventListener('click', () => post({ op: 'newChat' }));
    list.append(add);
    // No chat: a word and a way to start one.
    empty.replaceChildren();
    if (!c) {
      empty.append(el('div', 'k-empty-t', 'Burada bir ajan yok'), el('div', 'faint', 'Bir ajan başlat; kodun yanında burada çalışır.'));
      const b = el('button', 'btn primary sm', 'Yeni ajan');
      b.type = 'button';
      b.addEventListener('click', () => post({ op: 'newChat' }));
      empty.append(b);
    }
    if (c && !frames.has(c.id) && !asked.has(c.id)) { asked.add(c.id); post({ op: 'frame', id: c.id }); }
    show();
  }

  post({ op: 'ready' });
})();
