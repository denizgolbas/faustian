// Test helpers for Faustian across computers: two (or three) real hubs on this computer, each in a
// scratch home with its own socket, linked over 127.0.0.1 (FAUSTIAN_MACHINES_LOOPBACK), with
// windows that speak the window protocol by hand and answer what the hub asks with stub data.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');
const platform = require('../platform');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 5000) => { for (let i = 0; i < ms / 50; i++) { if (await fn()) { return true; } await sleep(50); } return !!(await fn()); };

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra).slice(0, 400))); };
const counts = () => ({ passed, failed });

/** A computer: a scratch home and its hub. */
async function computer(name, extraEnv = {}) {
  const home = fs.mkdtempSync(path.join(os.tmpdir(), `faustian-mm-${name.toLowerCase()}-`));
  const sock = platform.hubSocket(home);
  const env = { ...process.env, HOME: home, USERPROFILE: home, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '600000', FAUSTIAN_MACHINES_LOOPBACK: '1', FAUSTIAN_MACHINES_PING_MS: '1000', ...extraEnv };
  delete env.FAUSTIAN_CHAT_TOKEN; delete env.FAUSTIAN_CHAT; delete env.FAUSTIAN_MCP_TOKEN; delete env.FAUSTIAN_MACHINE;
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env, stdio: 'inherit' });
  // Up when its socket answers, however long a busy machine takes to start Node.
  await until(() => platform.hubUp(sock), 20000);
  const c = { name, home, sock, hub, env, log: () => { try { return fs.readFileSync(path.join(home, '.faustian', 'remote', 'hub.log'), 'utf8'); } catch { return ''; } } };
  c.stop = () => { try { hub.kill(); } catch { /* gone */ } };
  // Windows keeps a folder busy for a moment after the process that wrote in it is ended.
  c.clean = () => { c.stop(); try { fs.rmSync(home, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 }); } catch { /* still writing */ } };
  return c;
}

/**
 * A window on a computer's hub, by hand: registers `chats`, answers requests with `handlers[kind]`
 * (or stub answers), records everything, and answers pairing questions with `pairAnswer`.
 */
function window(comp, label, chats = []) {
  return new Promise((resolve) => {
    const s = net.connect(comp.sock);
    const w = { s, label, comp, id: null, requests: [], events: [], replies: new Map(), next: 1, chats, handlers: {}, pairAnswer: true, asked: [] };
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    w.setChats = (list) => { w.chats = list; w.send({ t: 'chats', list }); };
    w.machine = (op, extra = {}, ms = 20000) => new Promise((res) => {
      const id = `w${w.next++}`;
      const timer = setTimeout(() => { w.replies.delete(id); res({ ok: false, error: 'no reply' }); }, ms);
      w.replies.set(id, (m) => { clearTimeout(timer); res(m); });
      w.send({ t: 'machine', id, op, ...extra });
    });
    w.update = (chat, msg) => w.send({ t: 'update', chat, msg });
    w.last = (event) => [...w.events].reverse().find((e) => e.event === event);
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'machineReply') { const done = w.replies.get(m.id); if (done) { w.replies.delete(m.id); done(m); } }
        if (m.t === 'machineEvent') {
          w.events.push(m);
          if (m.event === 'pairAsk') {
            w.asked.push(m);
            const ok = typeof w.pairAnswer === 'function' ? w.pairAnswer(m) : w.pairAnswer;
            if (ok !== null) { setTimeout(() => w.machine('pairAnswer', { ask: m.id, ok }), 20); }
          }
        }
        if (m.t === 'request') {
          w.requests.push(m);
          Promise.resolve(w.handlers[m.kind] ? w.handlers[m.kind](m) : stub(w, m)).then((reply) => w.send({ t: 'reply', id: m.id, ...(reply || { ok: false, error: 'no' }) }));
        }
      }
    });
    s.on('error', () => {});
    s.on('connect', () => {
      w.send({ t: 'hello', role: 'window', label });
      // No connection methods: the hubs reach each other on loopback only.
      w.send({ t: 'config', config: { methods: [], lanPort: 1 } });
      w.send({ t: 'chats', list: chats });
    });
  });
}

/** What a window answers when the test gives no handler. */
function stub(w, m) {
  const chat = w.chats.find((x) => x.id === m.chat);
  switch (m.kind) {
    case 'full': return chat ? { ok: true, data: { type: 'update', full: true, meta: { nickname: chat.nickname, state: chat.state }, order: (chat.items || []).map((i) => i.id), items: chat.items || [] } } : { ok: false, error: 'This chat is closed.' };
    case 'transcript': return { ok: true, data: { state: 'idle', items: (chat && chat.items || []).map((i, at) => ({ at, kind: i.kind, text: i.text })), nextBefore: null } };
    case 'accounts': return { ok: true, data: [{ id: 'acc-work', toolName: 'Claude Code', label: 'Work', color: '#d97757' }, { id: 'acc-home', toolName: 'Codex', label: 'Home', color: '#10a37f' }] };
    case 'projects': return { ok: true, data: [{ name: 'shop', path: path.join(w.comp.home, 'shop'), display: '~/shop' }] };
    case 'post': case 'stop': case 'upload': return { ok: true, data: {} };
    case 'message': return { ok: true, data: { status: 'delivered', state: 'running' } };
    case 'decide': return m.from && m.from.kind === 'client' ? { ok: true, data: { decision: 'Allow', kind: 'allow_once' } } : { ok: false, error: 'no' };
    case 'startAgent': return { ok: true, data: { chat: 'new1', nickname: 'Yeni Ajan', account: 'Claude Code · Work', folder: m.folder } };
    case 'reach': return { ok: true, data: {} };
    case 'machineMark': return { ok: true };
    default: return { ok: false, error: 'unknown request' };
  }
}

const chat = (id, nickname, extra = {}) => ({ id, nickname, tool: 'claude', toolName: 'Claude Code', accountLabel: 'Work', color: '#d97757', cwd: '/p/shop', project: 'shop', title: nickname, state: 'idle', autoApprove: false, options: [], ...extra });

/** Pairs `caller` (A) with `target` (B) through their windows; resolves with both sides' answers. */
async function pair(callerWin, targetWin, { edit } = {}) {
  const accepted = await targetWin.machine('accept', { owner: 'self' });
  if (!accepted.ok) { return { accepted }; }
  const link = edit ? edit(accepted.data.link) : accepted.data.link;
  const added = await callerWin.machine('add', { link }, 30000);
  return { accepted, added, link };
}

module.exports = { sleep, until, check, counts, computer, window, chat, pair };
