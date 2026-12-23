// The phone's Previews tab: what the computer's preview panel shows for a chat, read only. It runs
// the editor's own preview page (previewview.js) in a frame, as the chat tab runs chat.js, and
// answers what that page asks: the list of the chat's files, a file's content (fetched from the
// window through the hub, which checks the path rules), a diff or a subagent of the chat (from the
// chat's own updates), and a simulator's screen streamed by the hub.
(function () {
  'use strict';

  /**
   * @param {object} o `request(m, timeout)` and `send(m)` to the hub, `W` the phone's words,
   *   `host` the element the frame goes in, `cwd()` the chat's folder, `show()` to bring the tab forward.
   */
  window.FaustianPhonePreviews = function (o) {
    let chat = null;
    let frame = null;
    let ready = false;
    let state = null;
    /** The chat's transcript items, from its updates: diffs and subagents are shown from here. */
    const items = new Map();
    /** Files opened from the chat that the list may not have: shown first. */
    let extra = [];
    /** Pictures and PDFs already fetched, by path: their blob address, so a second look is free. */
    const blobs = new Map();
    let watching = null;
    let shown = null;
    let asked = 0;
    /** The file whose content the page has (or is getting): picking it again redraws nothing. */
    let current = null;

    const post = (msg) => { if (frame && ready) { frame.contentWindow.postMessage(msg, '*'); } };
    const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), o.W[key] || key);
    const nameOf = (p) => String(p).split('/').pop();
    const extOf = (p) => { const n = nameOf(p); const at = n.lastIndexOf('.'); return at > 0 ? n.slice(at).toLowerCase() : ''; };
    const kindOf = (p) => {
      const ext = extOf(p);
      if (/^\.(png|jpe?g|gif|webp|svg|bmp|ico|avif|heic)$/.test(ext)) { return 'image'; }
      if (ext === '.pdf') { return 'pdf'; }
      if (/^\.(xlsx|xlsm|csv|tsv)$/.test(ext)) { return 'table'; }
      if (ext === '.md' || ext === '.markdown') { return 'markdown'; }
      return 'text';
    };

    /** A file's folder as the card shows it: inside the chat's folder, from there. */
    function whereOf(file) {
      const cwd = o.cwd() || '';
      const dir = file.slice(0, file.lastIndexOf('/')) || '/';
      return cwd && (dir === cwd || dir.startsWith(cwd + '/')) ? (cwd.split('/').pop() + dir.slice(cwd.length)) : dir;
    }

    /** A path from the chat, made absolute against its folder the way the computer does. */
    function absolute(p) {
      if (p.startsWith('/') || p.startsWith('~')) { return p; }
      const parts = `${o.cwd() || ''}/${p}`.split('/');
      const out = [];
      for (const part of parts) { if (part === '..') { out.pop(); } else if (part && part !== '.') { out.push(part); } }
      return '/' + out.join('/');
    }

    function ensureFrame() {
      if (frame) { return; }
      frame = document.createElement('iframe');
      frame.className = 'previews';
      frame.srcdoc = '<!DOCTYPE html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><link rel="stylesheet" href="chat/steps.css"><link rel="stylesheet" href="chat/preview.css"><link rel="stylesheet" href="frame.css"><link rel="stylesheet" href="pframe.css"></head><body><div id="head"></div><div id="body"><div id="strip"></div><div id="main"></div></div><script src="pframe.js"></script><script src="chat/md.js"></script><script src="chat/highlight.min.js"></script><script src="chat/steps.js"></script><script type="module" src="chat/previewview.js"></script></body></html>';
      o.host.appendChild(frame);
    }

    /** The cards the page shows: what was opened from the chat first, then the chat's list. */
    function cards() {
      const listed = new Set(state.files.map((f) => f.path));
      return [...extra.filter((f) => !listed.has(f.path)), ...state.files];
    }

    function postState(select) {
      if (!state) { return; }
      if (select) { state.select = select; }
      post({ type: 'state', chat: state.chat, files: cards(), select: state.select, sub: state.sub, sims: state.sims, runs: [], docker: [] });
    }

    /** Asks the computer for the chat's list again. */
    async function refresh(select) {
      const key = chat;
      if (!state) { state = { chat: { title: '', color: '' }, files: [], sims: [], sub: null, select: null }; }
      const r = await o.request({ t: 'previews', chat: key });
      if (key !== chat) { return; }
      if (r.ok && r.data) {
        state.chat = r.data.chat || state.chat;
        state.files = r.data.files || [];
        state.sims = (r.data.sims || []).map((s) => ({ ...s, key: `sim:${s.udid}` }));
      }
      postState(select);
    }

    /** Shows the tab with a card picked: a file, a diff or a subagent opened from the chat. */
    function pick(card, select) {
      if (card) { extra = [card, ...extra.filter((f) => f.path !== card.path)].slice(0, 20); }
      o.show();
      ensureFrame();
      if (!state) { refresh(select); } else { postState(select); }
    }

    function base64Bytes(b64) {
      const bin = atob(b64);
      const out = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) { out[i] = bin.charCodeAt(i); }
      return out;
    }

    const message = (file, text, wait) => post({ type: 'content', file, kind: 'message', text, wait: !!wait });

    /** Fetches a file's content and hands it to the page. */
    async function load(file, line) {
      const token = ++asked;
      current = file;
      const cached = blobs.get(file);
      if (cached) { post({ type: 'content', file, kind: cached.kind, src: cached.src }); return; }
      message(file, o.W.loading, true);
      const r = await o.request({ t: 'file', chat, path: file }, 180000);
      if (token !== asked) { return; }
      if (!r.ok || !r.data) { message(file, o.W.refused[r.code || r.error] || o.W.refused.other); return; }
      const d = r.data;
      if (d.kind === 'tooBig') { message(file, T('tooBig', Math.round(d.limit / 1048576))); return; }
      if (d.kind === 'binary') { message(file, o.W.binary); return; }
      if (d.kind === 'image' || d.kind === 'pdf') {
        const src = URL.createObjectURL(new Blob([base64Bytes(d.data || '')], { type: d.mime || 'application/octet-stream' }));
        blobs.set(file, { kind: d.kind, src });
        // At most a dozen kept; the oldest is let go.
        if (blobs.size > 12) { const [first, b] = blobs.entries().next().value; URL.revokeObjectURL(b.src); blobs.delete(first); }
        // The card gets its picture once the picture is here.
        if (d.kind === 'image') { const f = cards().find((x) => x.path === file); if (f) { f.src = src; } }
        post({ type: 'content', file, kind: d.kind, src });
        return;
      }
      post({ type: 'content', file, kind: d.kind, text: d.text, table: d.table, cut: d.cut, line });
    }

    function stopWatch() { if (watching) { o.request({ t: 'simWatch', device: watching, on: false }); watching = null; } }

    /** What the preview page asks for. */
    async function fromFrame(msg) {
      switch (msg.type) {
        case 'ready': ready = true; postState(); break;
        case 'select': {
          const key = msg.file;
          if (!key) { stopWatch(); current = null; return; }
          if (state) { state.select = key; }
          // The page asks again each time the list is drawn; what it shows is already there.
          if (key === current) { return; }
          if (!/^\/|^~/.test(key)) { current = key; }
          if (!key.startsWith('sim:')) { stopWatch(); }
          if (key.startsWith('sim:')) {
            const sim = (state.sims || []).find((s) => s.key === key);
            if (!sim) { return; }
            post({ type: 'content', file: key, kind: 'sim', name: sim.name, runtime: sim.runtime, platform: sim.platform, touch: sim.touch, run: null });
            if (watching !== sim.udid) { stopWatch(); watching = sim.udid; o.request({ t: 'simWatch', device: sim.udid, on: true }); }
          } else if (key.startsWith('diff:')) {
            const [, id, index] = key.split(':');
            const item = items.get(id);
            const d = item && item.diffs && item.diffs[Number(index)];
            if (d) { post({ type: 'content', file: key, kind: 'diff', name: nameOf(d.path), oldText: d.oldText || '', newText: d.newText || '' }); } else { message(key, o.W.refused.missing); }
          } else if (key.startsWith('sub:')) {
            if (state.sub) { post({ type: 'content', file: key, kind: 'subagent', sub: state.sub }); }
          } else {
            const line = shown && shown.path === key ? shown.line : null;
            shown = null;
            load(key, line);
          }
          break;
        }
        case 'openFile': if (msg.path) { openFile(msg.path, msg.line); } break;
        case 'openDiff': openDiff(msg.item, msg.index); break;
        case 'frameShown': if (watching) { o.send({ t: 'simAck', device: watching }); } break;
        case 'simTap': case 'simSwipe': case 'simHome': {
          if (!watching) { return; }
          const a = Array.isArray(msg.a) ? msg.a.map(Number) : [];
          const input = msg.type === 'simTap' ? { action: 'tap', x: a[0], y: a[1] } : msg.type === 'simSwipe' ? { action: 'swipe', x: a[0], y: a[1], x2: a[2], y2: a[3] } : { action: 'home' };
          const r = await o.request({ t: 'simInput', device: watching, ...input });
          if (!r.ok && r.error) { o.toast(r.error); }
          break;
        }
        default: // open, rendered, save, device menu, runs and Docker are the editor's
      }
    }

    /** A file mention or a tool's file location tapped in the chat. */
    function openFile(p, line) {
      const file = absolute(String(p));
      shown = { path: file, line: Number(line) || null };
      current = null; // opened again from the chat: read again, at its line
      // The page picks it when the state comes, and asks for its content.
      pick({ path: file, name: nameOf(file), ext: extOf(file), where: whereOf(file), kind: kindOf(file) }, file);
    }

    /** A diff's "Show diff" tapped in the chat or in a subagent. */
    function openDiff(itemId, index) {
      const item = items.get(itemId);
      const d = item && item.diffs && item.diffs[Number(index)];
      if (!d) { return; }
      pick({ path: `diff:${itemId}:${Number(index)}`, name: nameOf(d.path), ext: '.diff', where: whereOf(absolute(d.path)), kind: 'diff' }, `diff:${itemId}:${Number(index)}`);
    }

    /** A subagent tapped in the chat: its task, steps and report, kept up to date. */
    function showSub(itemId) {
      const item = items.get(itemId);
      if (!item) { return; }
      if (!state) { state = { chat: { title: '', color: '' }, files: [], sims: [], sub: null, select: null }; }
      state.sub = item;
      pick(null, `sub:${itemId}`);
    }

    return {
      /** A chat was opened: a fresh tab for it. */
      open(key) { this.close(); chat = key; },
      /** The chat was left: the frame, its pictures and any screen it watched go. */
      close() {
        stopWatch();
        if (frame) { frame.remove(); }
        for (const b of blobs.values()) { URL.revokeObjectURL(b.src); }
        blobs.clear(); items.clear();
        frame = null; ready = false; state = null; extra = []; chat = null; shown = null; current = null;
      },
      /** The tab was brought forward: the list is asked again. */
      showTab() { current = null; ensureFrame(); refresh(); },
      /** The chat tab was brought forward: a screen is not streamed to a hidden tab. */
      hideTab() { stopWatch(); },
      /** A round of the chat's changes: its items, and the subagent shown when it changed. */
      update(msg) {
        // A chat's end (`before`) keeps the earlier items already here; a whole chat replaces them.
        if (msg.full && typeof msg.before !== 'number') { items.clear(); }
        for (const item of msg.items || []) {
          items.set(item.id, item);
          if (state && state.sub && state.sub.id === item.id) { state.sub = item; post({ type: 'sub', sub: item }); }
        }
      },
      /** The booted devices, when the computer listed them after the files. */
      sims(m) {
        if (m.chat !== chat || !state) { return; }
        state.sims = (m.list || []).map((s) => ({ ...s, key: `sim:${s.udid}` }));
        postState();
      },
      /** A picture of the screen being watched. */
      frame(m) {
        if (m.device !== watching) { return; }
        if (!ready) { o.send({ t: 'simAck', device: m.device }); return; }
        post({ type: 'frame', device: m.device, src: `data:image/${String(m.jpeg).startsWith('iVBOR') ? 'png' : 'jpeg'};base64,${m.jpeg}` });
      },
      fromFrame, openFile, openDiff, showSub,
      owns: (win) => !!frame && win === frame.contentWindow,
    };
  };
})();
