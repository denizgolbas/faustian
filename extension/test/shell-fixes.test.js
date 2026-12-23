// Pano's states' ways on (shell/fixes.js): what each does, and that what the page names is checked.
// Run: node test/shell-fixes.test.js
const { Fixes, AFTER_OPEN_MS } = require('../shell/fixes');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

let now = 1_000_000;
const HOUR = 3600000;
const accounts = [
  { id: 'claude-is', tool: 'claude', label: 'İş', group: 'İş' },
  { id: 'codex-is', tool: 'codex', label: 'İş', group: 'iş ' },
  { id: 'claude-kisisel', tool: 'claude', label: 'Kişisel', group: 'Kişisel' },
  { id: 'gemini', tool: 'gemini', label: 'Default' },
];
const status = {
  'claude-is': { auth: 'expired' },
  'codex-is': { auth: 'ok', windows: [{ percent: 40 }] },
  'claude-kisisel': { auth: 'ok', windows: [{ percent: 100, resetsAt: now + 2 * HOUR }, { percent: 100, resetsAt: now + HOUR }] },
  gemini: { auth: 'ok', windows: [] },
};
const sessions = [
  { id: 's1', state: 'idle', sessionId: 'a1', cwd: '/p', account: { id: 'claude-is' } },
  { id: 's2', state: 'running', sessionId: 'a2', cwd: '/p', account: { id: 'claude-is' } },
  { id: 's3', state: 'failed', sessionId: 'a3', cwd: '/p', account: { id: 'codex-is' } },
  { id: 's4', state: 'failed', sessionId: '', cwd: '/p', account: { id: 'codex-is' } },
];
const did = [];
let answer = 'testleri çalıştır';
let yes = true;
const timers = [];
const fixes = new Fixes({
  accounts: () => accounts, status: (id) => status[id], sessions: () => sessions, name: (a) => `${a.tool} · ${a.label}`,
  handOver: (s, to) => { did.push(['handOver', s.id, to]); return true; },
  resume: (s) => did.push(['resume', s.id]), resumeWithOther: (s) => did.push(['other', s.id]),
  start: (a, cwd, text) => { did.push(['start', a.id, cwd, text]); return true; }, folder: () => '/p',
  ask: async () => answer, confirm: async () => yes,
  retryMachine: (id) => did.push(['retry', id]), machines: () => [{ id: 'm1' }],
  refresh: () => {}, log: () => {}, now: () => now,
  timers: { set: (fn, ms) => { const t = { fn, at: now + ms }; timers.push(t); return t; }, clear: (t) => { const i = timers.indexOf(t); if (i >= 0) { timers.splice(i, 1); } } },
});
const last = () => did[did.length - 1];

(async () => {
  // Session expired: hand the chats to a free account of the same group.
  check('an expired account\'s chats go to a free account of its group, each of them', await fixes.onMessage({ op: 'handOver', from: 'claude-is', to: 'codex-is' }) && did.filter((d) => d[0] === 'handOver').map((d) => d[1]).join() === 's1,s2');
  did.length = 0;
  check('never to another group\'s account', !(await fixes.onMessage({ op: 'handOver', from: 'claude-is', to: 'gemini' })) && !did.length);
  check('never to a full account', !(await fixes.onMessage({ op: 'handOver', from: 'claude-is', to: 'claude-kisisel' })) && !did.length);
  yes = false;
  check('nothing is handed over when the user says no', !(await fixes.onMessage({ op: 'handOver', from: 'claude-is', to: 'codex-is' })) && !did.length);
  yes = true;
  check('an unknown account is refused', !(await fixes.onMessage({ op: 'handOver', from: 'nobody', to: 'codex-is' })));

  // Process ended.
  check('a failed chat with an id is resumed', await fixes.onMessage({ op: 'resume', chat: 's3' }) && last().join() === 'resume,s3');
  check('or continued with another account', await fixes.onMessage({ op: 'resumeOther', chat: 's3' }) && last().join() === 'other,s3');
  check('a chat that is not failed, or never got an id, is not', !(await fixes.onMessage({ op: 'resume', chat: 's1' })) && !(await fixes.onMessage({ op: 'resume', chat: 's4' })));

  // No free account: start when it opens.
  did.length = 0;
  check('a free account cannot be waited for', !(await fixes.onMessage({ op: 'whenOpen', account: 'codex-is' })));
  check('a full account takes a task for when it opens', await fixes.onMessage({ op: 'whenOpen', account: 'claude-kisisel' }) && fixes.later().length === 1);
  const q = fixes.later()[0];
  check('it waits for the last of its full windows', q.at === now + 2 * HOUR && q.text === 'testleri çalıştır' && q.label === 'claude · Kişisel', q);
  check('its timer is set a minute after it opens', timers.length === 1 && timers[0].at === now + 2 * HOUR + AFTER_OPEN_MS);
  // Still full when the time comes (the window moved): it waits again.
  status['claude-kisisel'].windows = [{ percent: 100, resetsAt: now + 3 * HOUR }];
  now += 2 * HOUR + AFTER_OPEN_MS;
  timers.shift().fn();
  check('still full: it waits for the next opening', !did.length && fixes.later().length === 1 && fixes.later()[0].at === 1_000_000 + 3 * HOUR && timers.length === 1);
  status['claude-kisisel'].windows = [{ percent: 3 }];
  timers.shift().fn();
  check('open: the task starts in the folder it was queued for and leaves the queue', last() && last().join() === 'start,claude-kisisel,/p,testleri çalıştır' && !fixes.later().length);
  status['claude-kisisel'].windows = [{ percent: 100, resetsAt: now + HOUR }];
  answer = '';
  check('nothing is queued when no task is typed', !(await fixes.onMessage({ op: 'whenOpen', account: 'claude-kisisel' })) && !fixes.later().length);
  answer = 'özetle';
  await fixes.onMessage({ op: 'whenOpen', account: 'claude-kisisel' });
  check('a queued task can be cancelled', await fixes.onMessage({ op: 'cancelLater', id: fixes.later()[0].id }) && !fixes.later().length && !timers.length);

  // This once from another group, only when the user confirms.
  did.length = 0;
  check('another group\'s free account starts it once the user confirms', await fixes.onMessage({ op: 'otherGroup', account: 'gemini', from: 'claude-kisisel' }) && last().join() === 'start,gemini,/p,özetle');
  did.length = 0;
  yes = false;
  check('not without the user', !(await fixes.onMessage({ op: 'otherGroup', account: 'gemini', from: 'claude-kisisel' })) && !did.length);
  yes = true;
  check('not with an account of the same group', !(await fixes.onMessage({ op: 'otherGroup', account: 'codex-is', from: 'claude-is' })) && !did.length);

  // A computer not seen.
  check('a known computer is tried again', await fixes.onMessage({ op: 'retryMachine', machine: 'm1' }) && last().join() === 'retry,m1');
  check('an unknown one is not', !(await fixes.onMessage({ op: 'retryMachine', machine: 'm2' })));
  check('an unknown op does nothing', !(await fixes.onMessage({ op: 'rm' })) && !(await fixes.onMessage(null)));

  console.log(`\nshell-fixes: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
