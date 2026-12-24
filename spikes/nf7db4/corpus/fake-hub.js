// CLI-0.3: a deterministic fake Link hub for recording and replaying the v2 CLI. It answers every
// operation the v2 commands use, with fixed data (fixed clocks, fixed ids), so a recorded output can be
// compared byte for byte. A scenario changes it:
//   fail:   { ops?: [name…] (default: every op the command calls except hub.status/chats.list/chat.read),
//             error: 'text', code?: 'OFFLINE' }   those ops answer with a refusal
//   silent: [op…]                                  those ops never answer (timeouts)
//   emptyChats: true                               chats.list is empty
// The v2 modules link/transcript.js (a page of a chat) is reused so `chat.read` pages are the real shape.
'use strict';
const net = require('net');
const path = require('path');

function startFakeHub({ sock, v2, root, scenario = {} }) {
  const { transcript } = require(path.join(v2, 'link', 'transcript'));
  const NOW = Date.UTC(2026, 11, 24, 12, 0, 0);
  const MODE = { id: 'mode', category: 'mode', current: 'default', choices: [{ value: 'default', name: 'Default' }, { value: 'plan', name: 'Plan' }, { value: 'bypassPermissions', name: 'Bypass Permissions' }] };
  const MODEL = { id: 'model', category: 'model', current: 'opus', choices: [{ value: 'opus', name: 'Opus' }, { value: 'sonnet', name: 'Sonnet' }] };
  const EFFORT = { id: 'effort', category: 'effort', current: 'high', choices: [{ value: 'low', name: 'Low' }, { value: 'high', name: 'High' }] };
  const card = (id) => ({ id, kind: 'permission', title: 'Run npm test', detail: 'npm test', options: [{ id: 'o-once', label: 'Allow', kind: 'allow_once' }, { id: 'o-always', label: 'Always', kind: 'allow_always' }, { id: 'o-no', label: 'Reject', kind: 'reject_once' }], decision: null });
  const sessions = {
    'w:c1': { nickname: 'Deli Recep', state: 'idle', items: [{ id: 'u0', kind: 'user', text: 'earlier question' }, { id: 'a0', kind: 'agent', text: 'earlier answer' }, { id: 't0', kind: 'tool', title: 'Read a.js', toolKind: 'read', status: 'completed', locations: [{ path: '/p/proj/a.js' }] }] },
    'w:c2': { nickname: 'Şaşkın Ayşe', state: 'idle', items: [] },
    'w:c3': { nickname: 'Bekleyen Can', state: 'permission', items: [{ id: 'u1', kind: 'user', text: 'run the tests' }, card('p1')] },
    'w:c4': { nickname: 'Kaçak Ayşe', state: 'idle', items: [] },
  };
  for (const [k, st] of Object.entries(scenario.states || {})) { sessions[k].state = st; }
  const projects = [{ id: 'pshop', title: 'Shop', folder: path.join(root, 'shop'), personal: false, items: 3, progress: '1/2 ▰▰▱▱▱', complete: false }, { id: 'psite', title: 'Site', folder: path.join(root, 'site'), personal: false, items: 1, progress: '', complete: false }];
  const tree = { id: 'root', number: '', title: 'Shop', status: 'todo', progress: '1/2', complete: false, children: [{ id: 'a1', number: '1', title: 'Login page', status: 'accepted', complete: true }, { id: 'a2', number: '2', title: 'Cart', status: 'todo', flags: ['risky'], complete: false, children: [{ id: 'a3', number: '2.1', title: 'Totals', status: 'running', complete: false }] }] };
  const device = { id: 'UDID-1', udid: 'UDID-1', name: 'iPhone 17', platform: 'ios', runtime: 'iOS 26.5', state: 'shutdown', bootedByUs: false };
  const job = { id: 'j1', name: 'Nightly tests', enabled: true, paused: false, problems: [], account: 'claude-work', folder: path.join(root, 'shop'), schedule: 'every night at 03:00', autoApprove: false, running: [], needsYou: false, next: NOW + 3600e3, last: { outcome: 'done', reason: '' } };
  const runRec = { run: 'r1', job: 'j1', name: 'Nightly tests', outcome: 'done', reason: '', start: NOW - 7200e3, end: NOW - 7100e3, trigger: 'schedule', account: 'claude-work', turns: 3, tokens: 1200, decisions: [], transcript: { items: [{ at: 0, kind: 'agent', text: 'All green.' }] } };
  const machine = { id: 'mdesktop001', name: 'Desktop', online: true, lastSeen: NOW, canThere: 'steer', canHere: 'see' };
  const grants = { machine: 'Desktop', here: { level: 'see', agents: false }, there: { level: 'steer', agents: true } };
  const accountsList = () => [
    { id: 'claude-work', tool: 'claude', toolName: 'Claude Code', label: 'Work', group: 'work', signedIn: true, plan: 'Max', usage: [{ name: '5 hours', percent: 91, resetsAt: Date.now() + 5.5 * 3600e3 }] },
    { id: 'codex-home', tool: 'codex', toolName: 'Codex', label: 'Home', group: '', signedIn: false, plan: '', usage: [] },
  ];
  const list = () => (scenario.emptyChats ? [] : Object.entries(sessions).map(([key, s]) => ({ key, window: 'w', windowLabel: 'One', nickname: s.nickname, tool: 'claude', toolName: 'Claude Code', account: 'Work', folder: '/p/proj', project: 'proj', title: s.nickname === 'Deli Recep' ? 'about the tests' : '', state: s.state, waitingPermission: s.state === 'permission', autoApprove: false, options: [MODE, MODEL, EFFORT], lastActivity: 0 })));
  const followers = new Map();
  const replies = new Map();
  const calls = [];
  const conns = new Set();

  const event = (key, changed, state) => {
    const s = sessions[key];
    if (state) { s.state = state; }
    for (const it of changed) { const at = s.items.findIndex((x) => x.id === it.id); if (at >= 0) { Object.assign(s.items[at], it); } else { s.items.push(it); } }
    const items = changed.map((it) => require(path.join(v2, 'link', 'transcript')).compact(it, s.items.findIndex((x) => x.id === it.id), 50000));
    for (const c of followers.get(key) || []) { c.write(JSON.stringify({ t: 'event', event: 'chat.update', chat: key, nickname: s.nickname, state: s.state, items }) + '\n'); }
  };

  const server = net.createServer((conn) => {
    conns.add(conn);
    let buf = '';
    conn.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'hello') { conn.write(JSON.stringify({ t: 'welcome', protocol: 3, client: 'x' }) + '\n'); continue; }
        if (m.t !== 'call') { continue; }
        calls.push({ op: m.op, args: m.args });
        if ((scenario.silent || []).includes(m.op)) { continue; }
        const ok = (data) => conn.write(JSON.stringify({ t: 'result', id: m.id, ok: true, data }) + '\n');
        const no = (error, code) => conn.write(JSON.stringify({ t: 'result', id: m.id, ok: false, error, ...(code ? { code } : {}) }) + '\n');
        const a = m.args || {};
        const key = a.chat;
        const f = scenario.fail;
        if (f && (f.ops ? f.ops.includes(m.op) : !['hub.status', 'chats.list', 'chat.read', 'chat.follow', 'accounts.list', 'project.list'].includes(m.op))) { no(f.error, f.code); continue; }
        switch (m.op) {
          case 'hub.status': ok({ protocol: 3, phone: false, windows: [{ id: 'w', label: 'One', chats: Object.keys(sessions).length }] }); break;
          case 'chats.list': ok(list()); break;
          case 'chat.read': if (!sessions[key]) { no('This chat is closed.'); } else { ok({ ...transcript(sessions[key], a), chat: key }); } break;
          case 'chat.follow': (followers.get(key) || followers.set(key, new Set()).get(key)).add(conn); ok({ chat: key, nickname: sessions[key].nickname, state: sessions[key].state });
            // `follow --until idle`: the chat answers a moment later.
            if (key === 'w:c1' && scenario.followScript) { setTimeout(() => event(key, [{ id: 'a9', kind: 'agent', text: 'Working' }], 'running'), 60); setTimeout(() => event(key, [{ id: 'a9', kind: 'agent', text: 'Working on it, done.' }], 'idle'), 160); }
            break;
          case 'chat.send': {
            const messageId = `m${calls.filter((c) => c.op === 'chat.send').length}`;
            ok({ messageId, chat: key, nickname: sessions[key].nickname, status: 'delivered', state: 'running' });
            const s = sessions[key];
            if (key === 'w:c1') {
              setTimeout(() => event(key, [{ id: `u-${messageId}`, kind: 'user', text: a.text }, { id: `a-${messageId}`, kind: 'agent', text: 'Hel' }], 'running'), 60);
              setTimeout(() => event(key, [{ id: `a-${messageId}`, kind: 'agent', text: 'Hello from Recep' }]), 120);
              setTimeout(() => { event(key, [], 'idle'); replies.set(messageId, 'Hello from Recep'); }, 180);
            }
            if (key === 'w:c2') { setTimeout(() => event(key, [{ id: `u-${messageId}`, kind: 'user', text: a.text }, card('p9')], 'permission'), 60); }
            void s;
            break;
          }
          case 'reply.wait': {
            const t0 = Date.now();
            const poll = () => {
              if (replies.has(a.messageId)) { ok({ status: 'done', reply: replies.get(a.messageId), state: 'idle' }); return; }
              if (Date.now() - t0 > Math.min(a.timeoutSeconds * 1000, 3000)) { ok({ status: 'pending', messageId: a.messageId }); return; }
              setTimeout(poll, 20);
            };
            poll();
            break;
          }
          case 'chat.stop': ok({ chat: key, state: 'idle' }); break;
          case 'permission.answer': { const c = sessions[key] && sessions[key].items.find((x) => x.id === a.item); const o = c && c.options.find((x) => x.id === a.option); if (!o) { no('no such option'); } else { c.decision = o.label; ok({ decision: o.label }); } break; }
          case 'accounts.list': ok(accountsList()); break;
          case 'projects.list': ok([{ name: 'proj', path: '/p/proj', display: '/p/proj', open: true }, { name: 'site', path: '/p/site' }]); break;
          case 'usage.history': ok({ span: a.days, days: [{ day: '2026-12-24', accounts: [{ account: 'claude-work', cost: 1.5, tokens: 5000, turns: 3 }, { account: 'codex-home', cost: 0, tokens: 700, turns: 1 }] }], accounts: [{ id: 'claude-work', name: 'Claude Code · Work', tool: 'claude' }, { id: 'codex-home', name: 'Codex · Home', tool: 'codex' }], total: { cost: 1.5, tokens: 5700, turns: 4, chats: 2 } }); break;
          case 'agent.start':
            sessions['w:new'] = { nickname: 'Yeni Veli', state: 'running', items: [{ id: 'u', kind: 'user', text: a.prompt || '' }] };
            ok({ key: 'w:new', nickname: 'Yeni Veli', folder: a.folder, messageId: 'start1' });
            setTimeout(() => { event('w:new', [{ id: 'a', kind: 'agent', text: 'Ready.' }], 'idle'); replies.set('start1', 'Ready.'); }, 120);
            break;
          case 'chat.option': ok({ option: a.option, current: a.value }); break;
          case 'chat.autoApprove': ok({ autoApprove: a.on }); break;
          case 'chat.close': ok({ chat: key, nickname: sessions[key].nickname, sessionId: 'sess-1' }); break;
          case 'chat.reveal': ok({ chat: key, nickname: sessions[key].nickname }); break;
          case 'project.list': ok(projects); break;
          case 'project.overview': if (a.project === 'pshop') { ok({ project: { id: 'pshop', title: 'Shop', folder: projects[0].folder }, tree }); } else { no(`no project ${a.project}`); } break;
          case 'project.create': ok({ id: 'pnew', title: a.title, folder: a.folder, personal: !!a.personal, dir: path.join(a.folder, '.faustian', 'project'), rootId: 'r' }); break;
          case 'item.get': if (a.item === '9') { no('no item 9'); } else { ok({ id: 'a2', number: '2', title: 'Cart', status: 'todo', flags: ['risky'], description: 'The cart page.', criteria: [{ text: 'shows totals', done: false }], children: [{ id: 'a3', number: '2.1', title: 'Totals', status: 'running' }], blocked: [] }); } break;
          case 'items.create': ok({ items: a.items.map((x, i) => ({ id: `n${i}`, title: x.title, number: `3.${i + 1}` })) }); break;
          case 'item.accept': ok({ project: 'pshop', id: 'a2', number: '2', title: 'Cart', status: 'accepted', rev: 3 }); break;
          case 'item.reopen': ok({ project: 'pshop', id: 'a2', number: '2', title: 'Cart', status: 'reopened', rev: 4 }); break;
          case 'item.drop': ok({ project: 'pshop', id: 'a2', number: '2', title: 'Cart', status: 'dropped', rev: 5 }); break;
          case 'item.start': ok({ project: 'pshop', item: 'a2', branch: 'faustian/cart', chat: 'w:c9' }); break;
          case 'item.continue': ok({ project: 'pshop', item: 'a2', chat: 'w:c9' }); break;
          case 'item.answer': ok({ project: 'pshop', item: 'a2', status: 'running' }); break;
          case 'devices.list': ok([device]); break;
          case 'device.boot': ok({ ...device, state: 'booted' }); break;
          case 'device.shutdown': ok({ ...device, state: 'shutdown' }); break;
          case 'device.apps': ok([{ name: 'Maps', bundle: 'com.example.maps' }]); break;
          case 'device.screenshot': ok({ file: path.join(root, 'shot.jpg'), bytes: 4, device }); break;
          case 'device.openUrl': ok({ ...device, state: 'booted' }); break;
          case 'machines.list': ok([machine, { id: 'mlaptop0002', name: 'Laptop', online: false, lastSeen: NOW - 86400e3, canThere: 'none', canHere: 'none' }]); break;
          case 'machine.add': ok(machine); break;
          case 'machine.grants': ok(grants); break;
          case 'machine.setGrants': ok({}); break;
          case 'machine.revoke': ok({}); break;
          case 'machine.rename': ok({ name: a.name }); break;
          case 'machine.access': ok({ on: !!a.on, expiresAt: NOW + 3600e3 }); break;
          case 'jobs.list': ok([job]); break;
          case 'jobs.get': ok({ ...job, file: path.join(root, 'jobs', 'nightly.json'), nextRuns: [NOW + 3600e3], wake: { command: '' }, definition: { name: job.name, prompt: 'npm test' } }); break;
          case 'jobs.run': ok({ run: 'r1', status: 'started' }); break;
          case 'jobs.pause': ok({ job: 'Nightly tests', paused: true }); break;
          case 'jobs.resume': ok({ job: 'Nightly tests', paused: false }); break;
          case 'jobs.create': ok({ job: 'j2', name: a.job.name }); break;
          case 'jobs.delete': ok({ deleted: a.job }); break;
          case 'jobs.history': ok([runRec]); break;
          case 'runs.get': ok(runRec); break;
          case 'runs.cancel': ok({ run: a.run, outcome: 'cancelled' }); break;
          case 'runs.wait': ok({ ...runRec, status: 'done', reply: 'All green.' }); break;
          default: no(`unknown operation: ${m.op}`);
        }
      }
    });
    conn.on('close', () => { conns.delete(conn); for (const s of followers.values()) { s.delete(conn); } });
    conn.on('error', () => {});
  });
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(sock, () => resolve({ calls, close: () => { for (const c of conns) { c.destroy(); } server.close(); } }));
  });
}

module.exports = { startFakeHub };
