// The faustian command's audit (docs/plans/faustian-cli.md): the CLI (cli/faustian.js) run as a
// process, checked for
//   1. its help (every command, every option described, --json), wrong usage told with exit 2
//      before connecting, --version --json, and the dispatch scripts (cli/faustian, faustian.cmd,
//      launch.js) knowing every command and a computer named first (-m);
//   2. the commands over the hub's operations against a fake Link hub: usage, close, reveal, work
//      items (project, items, item), devices, the steering commands' JSON against cli/schema.json,
//      and a window's message in another language given back in English with the right exit code;
//   3. a real hub with windows made of the real window code (fakes.js): close and reveal reach the
//      window as the user's terminal and are refused to an agent, usage.history reads the token
//      log, the terminal's higher rate limit, and `faustian machine` run in an agent's chat refused.
// Run: node test/cli-audit.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn, spawnSync } = require('child_process');

const ROOT = fs.mkdtempSync(path.join(os.tmpdir(), 'fca-'));
const HOME = path.join(ROOT, 'real');
fs.mkdirSync(path.join(HOME, '.faustian', 'remote'), { recursive: true, mode: 0o700 });
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow, rawLink } = require('./fakes');
const { transcript } = require('../link/transcript');

const CLI = path.join(__dirname, '..', 'cli', 'faustian.js');
const schema = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'cli', 'schema.json'), 'utf8'));
const { COMMANDS, english } = require('../cli/faustian.js');
const homeOf = (name) => { const h = path.join(ROOT, name); fs.mkdirSync(path.join(h, '.faustian', 'remote'), { recursive: true, mode: 0o700 }); return h; };
const sockOf = (home) => require('../platform').hubSocket(home);
const children = [];
const show = (r) => JSON.stringify(r);

/** Runs the CLI to its end in a home, as the user's terminal unless `env` says otherwise. */
function run(home, args, { env = {}, input, cwd } = {}) {
  return new Promise((resolve) => {
    const clean = { ...process.env, HOME: home, USERPROFILE: home, NO_COLOR: '1', FAUSTIAN_LAUNCH: '' };
    for (const k of ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_MACHINE']) { delete clean[k]; }
    const child = spawn(process.execPath, [CLI, ...args], { env: { ...clean, ...env }, cwd: cwd || process.cwd(), stdio: ['pipe', 'pipe', 'pipe'] });
    children.push(child);
    let out = ''; let err = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { err += d; });
    child.on('close', (code) => resolve({ code, out, err }));
    if (input !== undefined) { child.stdin.end(input); } else { child.stdin.end(); }
  });
}
const doc = (r) => { try { return JSON.parse(r.out); } catch { return null; } };

/** Whether a document matches an entry of cli/schema.json ('' when it does). */
function matches(d, name) {
  const entry = schema[name];
  if (!entry || !d) { return `no ${name}`; }
  const type = (x) => (Array.isArray(x) ? 'array' : x === null ? 'null' : typeof x);
  if (d.v !== 1) { return `${name}: v is ${d.v}`; }
  for (const [k, t] of Object.entries(entry.fields)) { if (type(d[k]) !== t) { return `${name}.${k} is ${type(d[k])}, not ${t}`; } }
  for (const el of (entry.list ? d[entry.list] : null) || []) {
    for (const [k, t] of Object.entries(entry.items || {})) { if (type(el[k]) !== t) { return `${name}[].${k} is ${type(el[k])}, not ${t}`; } }
  }
  for (const [k, t] of Object.entries(entry.error || {})) { if (type(d.error[k]) !== t) { return `${name}.error.${k} is ${type(d.error[k])}, not ${t}`; } }
  return '';
}

// ---------------------------------------------------------------- 1. help, usage, dispatch

async function helpAndUsage() {
  const home = homeOf('none');
  const names = Object.keys(COMMANDS);

  const help = await run(home, ['--help']);
  check('--help lists every command', help.code === 0 && names.filter((n) => n !== 'help').every((n) => help.out.includes(`  ${n}`)), names.filter((n) => !help.out.includes(`  ${n}`)).join());
  check('--help lists every exit code', ['0 done', '2 wrong usage', '3 Faustian is not running', '6 a permission card', '124 timed out'].every((w) => help.out.includes(w)));
  let bad = [];
  for (const n of names) {
    const r = await run(home, ['help', n]);
    const own = Object.keys(COMMANDS[n].flags || {});
    if (r.code !== 0 || !r.out.startsWith(`faustian ${n}`) || !own.every((f) => r.out.includes(`--${f}`)) || !r.out.includes('--json')) { bad.push(n); }
  }
  check('help <command>: usage, what it does, its options and the common ones, for every command', !bad.length, bad.join());
  const viaFlag = await run(home, ['send', '--help']);
  check('<command> --help is the same help', viaFlag.code === 0 && /^faustian send <chat>/.test(viaFlag.out) && /--on-permission X\s+when a permission card opens/.test(viaFlag.out), viaFlag.out);
  const sub = await run(home, ['help', 'item']);
  check('help of a command with subcommands lists them', sub.code === 0 && ['show', 'add', 'start', 'accept', 'reopen'].every((s) => sub.out.includes(`faustian item ${s} <`)), sub.out);

  const hj = await run(home, ['help', '--json']);
  const hd = doc(hj);
  check('help --json matches the schema, one entry per command', hj.code === 0 && !matches(hd, 'help') && hd.commands.length === names.length, matches(hd, 'help'));
  const undescribed = hd ? hd.commands.flatMap((c) => c.options.filter((o) => !o.about).map((o) => `${c.name} ${o.flag}`)) : ['no document'];
  check('every option of every command is described', !undescribed.length, undescribed.join(', '));
  check('help --json gives the exit codes', hd && hd.exitCodes[3] === 'Faustian is not running' && hd.exitCodes[124] === 'timed out');
  const one = doc(await run(home, ['chats', '--help', '--json']));
  check('<command> --help --json: that command only', one && one.commands.length === 1 && one.commands[0].name === 'chats' && one.commands[0].op === 'chats.list');
  const noCmd = await run(home, ['help', 'nope']);
  check('help of a command that does not exist: exit 2', noCmd.code === 2 && /no command named nope/.test(noCmd.err), show(noCmd));
  const unknown = await run(home, ['nope', '--json']);
  check('an unknown command: exit 2, as JSON with the exit code in it', unknown.code === 2 && !matches(doc(unknown), 'error') && doc(unknown).error.code === 'usage' && doc(unknown).error.exit === 2, unknown.out);

  const ver = await run(home, ['--version', '--json']);
  check('--version --json', ver.code === 0 && !matches(doc(ver), 'version') && /^\d+\.\d+/.test(doc(ver).version), ver.out);

  // Wrong usage is told before connecting: exit 2 whether Faustian runs or not (here it does not).
  bad = [];
  for (const n of names.filter((x) => COMMANDS[x].pos && COMMANDS[x].pos[0] > 0)) {
    const r = await run(home, [n]);
    if (r.code !== 2 || !/needs/.test(r.err)) { bad.push(`${n}:${r.code}`); }
  }
  check('a command missing its arguments: exit 2, not 3, with its usage', !bad.length, bad.join());
  bad = [];
  for (const n of names.filter((x) => COMMANDS[x].pos && COMMANDS[x].pos[1] === 0)) {
    const r = await run(home, [n, 'extra']);
    if (r.code !== 2 || !/takes no arguments/.test(r.err)) { bad.push(`${n}:${r.code}`); }
  }
  check('a command given words it does not take: exit 2', !bad.length, bad.join());
  for (const [args, why] of [[['show', 'x', '-x'], /unknown option -x/], [['show', 'x', '--last', 'abc'], /--last must be a whole number, not abc/], [['decide', 'x', '--card', 'c'], /--card and --option/], [['usage', '--days', '3'], /1, 7 or 30/], [['devices', '--platform', 'windows'], /ios or android/], [['item'], /item takes show, add/], [['item', 'show'], /faustian item show <item>/], [['item', 'reopen', '1'], /--comment/], [['item', 'add'], /item add <title>/], [['project', 'bogus'], /project takes list, new, show/], [['project', 'new'], /--title/], [['device', 'boot'], /device boot <device>/], [['device', 'open-url', 'iPhone'], /open-url <device> <url>/], [['device', 'boot', 'iPhone', '--output', 'x.jpg'], /--output is for device screenshot/], [['items', 'a', '--project', 'b'], /give the project once/]]) {
    const r = await run(home, args);
    check(`wrong usage before connecting: ${args.join(' ')} (exit 2)`, r.code === 2 && why.test(r.err), show(r));
  }
  const upper = await run(home, ['STATUS']);
  check('command words in any case, as Windows routes them', upper.code === 3 && /not running/.test(upper.out), show(upper));

  // The dispatch scripts send every command (and a computer named first) to the CLI.
  const words = names.filter((n) => n !== 'open');
  const script = fs.readFileSync(path.join(__dirname, '..', 'cli', 'faustian'), 'utf8');
  const shWords = ((/^\s*([a-z|-]+)\)\s*# the CLI's commands/m.exec(script) || [])[1] || '').split('|');
  check('cli/faustian dispatches every command, and nothing else', words.every((w) => shWords.includes(w)) && shWords.every((w) => names.includes(w)), shWords.join());
  check('cli/faustian sends -m and --machine to the CLI', /\|-m\|--machine\|--machine=\*\)/.test(script));
  const cmd = fs.readFileSync(path.join(__dirname, '..', 'cli', 'faustian.cmd'), 'utf8');
  const cmdWords = ((/for %%c in \(([^)]*)\) do if \/i/.exec(cmd) || [])[1] || '').split(/\s+/);
  check('faustian.cmd dispatches every command, -m and --machine', [...words, 'open', '-m', '--machine', '--version', '--help'].every((w) => cmdWords.includes(w)), cmdWords.join(' '));
  check('faustian.cmd says so when neither the app nor node is there', /where node >nul 2>nul \|\| goto no_app/.test(cmd));
  const { route } = require('../cli/launch');
  check('the Store launcher: -m, --machine and --machine= go to the CLI', route(['-m', 'desktop', 'chats']).cli && route(['--machine', 'desktop', 'chats']).cli && route(['--machine=desktop', 'chats']).cli && route(['usage']).cli && route(['Items']).cli && route(['.']).editor);
  if (process.platform !== 'win32') {
    // Run from the extension (no app next to it): the CLI with plain Node; -m must not open the editor.
    const sh = (args) => spawnSync('sh', [path.join(__dirname, '..', 'cli', 'faustian'), ...args], { env: { ...process.env, HOME: home, NO_COLOR: '1', FAUSTIAN_CHAT: '', FAUSTIAN_CHAT_TOKEN: '' }, encoding: 'utf8' });
    const m = sh(['-m', 'desktop', 'status']);
    check('cli/faustian -m desktop status runs the CLI', m.status === 3 && /not running/.test(m.stdout), show(m));
    const ver2 = sh(['--version']);
    check('cli/faustian --version runs the CLI', ver2.status === 0 && /^\d+\.\d+/.test(ver2.stdout));
  }

  // A window's message in its language comes back in English (the codes depend on it).
  check('a Turkish window message in English', english('Bu sohbet kapanmış.') === 'This chat is closed.');
  check('…with its names filled in', english('Deli Recep kapalı ya da başlatılamadı; mesaj iletilmedi.') === 'Deli Recep is closed or could not start; the message was not delivered.');
  check('…and anything else left as it is', english('no chat named X') === 'no chat named X');

  for (const sh of ['zsh', 'bash', 'fish']) {
    const r = await run(home, ['completion', sh]);
    check(`completion ${sh} offers the new commands and their chats`, r.code === 0 && ['usage', 'items', 'devices', 'close'].every((w) => r.out.includes(w)) && /reveal/.test(r.out));
  }
}

// ---------------------------------------------------------------- 2. a fake Link hub

function fakeLinkHub(home) {
  const calls = [];
  const conns = new Set();
  const MODE = { id: 'mode', category: 'mode', current: 'default', choices: [{ value: 'default', name: 'Default' }, { value: 'plan', name: 'Plan' }] };
  const sessions = {
    'w:c1': { nickname: 'Deli Recep', state: 'idle', items: [{ id: 'u0', kind: 'user', text: 'hi' }] },
    'w:c2': { nickname: 'Bekleyen Can', state: 'permission', items: [{ id: 'p1', kind: 'permission', title: 'Run npm test', detail: 'npm test', options: [{ id: 'y', label: 'Allow', kind: 'allow_once' }, { id: 'n', label: 'Reject', kind: 'reject_once' }], decision: null }] },
    'w:c3': { nickname: 'Kapanan Ali', state: 'idle', items: [] },
  };
  const list = () => Object.entries(sessions).map(([key, s]) => ({ key, window: 'w', windowLabel: 'One', nickname: s.nickname, tool: 'claude', toolName: 'Claude Code', account: 'Work', folder: '/p', project: 'p', title: '', state: s.state, waitingPermission: s.state === 'permission', autoApprove: false, options: [MODE], lastActivity: 0 }));
  const projects = [{ id: 'pshop', title: 'Shop', folder: path.join(ROOT, 'shop'), personal: false, items: 3, progress: '1/2 ▰▰▱▱▱', complete: false }, { id: 'psite', title: 'Site', folder: path.join(ROOT, 'site'), personal: false, items: 1, progress: '', complete: false }];
  const tree = { id: 'root', number: '', title: 'Shop', status: 'todo', progress: '1/2', complete: false, children: [{ id: 'a1', number: '1', title: 'Login page', status: 'accepted', complete: true }, { id: 'a2', number: '2', title: 'Cart', status: 'todo', flags: ['risky'], complete: false, children: [{ id: 'a3', number: '2.1', title: 'Totals', status: 'running', complete: false }] }] };
  const device = { id: 'UDID-1', udid: 'UDID-1', name: 'iPhone 17', platform: 'ios', runtime: 'iOS 26.5', state: 'shutdown', bootedByUs: false };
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
        const ok = (data) => conn.write(JSON.stringify({ t: 'result', id: m.id, ok: true, data }) + '\n');
        const no = (error) => conn.write(JSON.stringify({ t: 'result', id: m.id, ok: false, error }) + '\n');
        const a = m.args || {};
        switch (m.op) {
          case 'hub.status': ok({ protocol: 3, phone: false, windows: [{ id: 'w', label: 'One', chats: 3 }] }); break;
          case 'chats.list': ok(list()); break;
          // A window in Turkish: its chat closed a moment ago.
          case 'chat.read': if (a.chat === 'w:c3') { no('Bu sohbet kapanmış.'); } else { ok({ ...transcript(sessions[a.chat], a), chat: a.chat }); } break;
          case 'accounts.list': ok([{ id: 'claude-work', tool: 'claude', toolName: 'Claude Code', label: 'Work', group: 'work', signedIn: true, plan: 'Max', usage: [{ name: '5 hours', percent: 91, resetsAt: Date.now() + 3600e3 }] }, { id: 'codex-home', tool: 'codex', toolName: 'Codex', label: 'Home', group: '', signedIn: false, plan: '', usage: [] }]); break;
          case 'projects.list': ok([{ name: 'p', path: '/p' }]); break;
          case 'usage.history': ok({ span: a.days, days: [{ day: '2026-12-24', accounts: [{ account: 'claude-work', cost: 1.5, tokens: 5000, turns: 3 }, { account: 'codex-home', cost: 0, tokens: 700, turns: 1 }] }], accounts: [{ id: 'claude-work', name: 'Claude Code · Work', tool: 'claude' }, { id: 'codex-home', name: 'Codex · Home', tool: 'codex' }], total: { cost: 1.5, tokens: 5700, turns: 4, chats: 2 } }); break;
          case 'chat.send': ok({ messageId: 'm1', chat: a.chat, nickname: sessions[a.chat].nickname, status: 'delivered', state: 'running' }); break;
          case 'chat.stop': ok({ chat: a.chat, state: 'idle' }); break;
          case 'permission.answer': ok({ decision: 'Allow' }); break;
          case 'agent.start': ok({ key: 'w:new', nickname: 'Yeni Veli', folder: a.folder }); break;
          case 'chat.option': ok({ option: a.option, current: a.value }); break;
          case 'chat.autoApprove': ok({ autoApprove: a.on }); break;
          case 'chat.close': delete sessions[a.chat]; ok({ chat: a.chat, nickname: 'Deli Recep', sessionId: 'sess-1' }); break;
          case 'chat.reveal': ok({ chat: a.chat, nickname: 'Deli Recep' }); break;
          case 'project.list': ok(projects); break;
          case 'project.overview': if (a.project === 'pshop') { ok({ project: { id: 'pshop', title: 'Shop', folder: projects[0].folder }, tree }); } else { no(`no project ${a.project}`); } break;
          case 'project.create': ok({ id: 'pnew', title: a.title, folder: a.folder, personal: !!a.personal, dir: path.join(a.folder, '.faustian', 'project'), rootId: 'r' }); break;
          case 'item.get': if (a.item === '9') { no('no item 9'); } else { ok({ id: 'a2', number: '2', title: 'Cart', status: 'todo', flags: ['risky'], description: 'The cart page.', criteria: [{ text: 'shows totals', done: false }], children: [{ id: 'a3', number: '2.1', title: 'Totals', status: 'running' }], blocked: [] }); } break;
          case 'items.create': ok({ items: a.items.map((x, i) => ({ id: `n${i}`, title: x.title, number: `3.${i + 1}` })) }); break;
          case 'item.accept': ok({ project: 'pshop', id: 'a2', number: '2', title: 'Cart', status: 'accepted', rev: 3 }); break;
          case 'item.reopen': ok({ project: 'pshop', id: 'a2', number: '2', title: 'Cart', status: 'reopened', rev: 4 }); break;
          case 'item.start': ok({ project: 'pshop', item: 'a2', branch: 'faustian/cart', chat: 'w:c9' }); break;
          case 'devices.list': ok([device]); break;
          case 'device.boot': ok({ ...device, state: 'booted' }); break;
          case 'device.screenshot': { const file = path.join(ROOT, 'shot.jpg'); fs.writeFileSync(file, 'JPEG'); ok({ file, bytes: 4, device }); break; }
          case 'device.openUrl': ok({ ...device, state: 'booted', answeredPrompt: false }); break;
          default: no(`unknown operation: ${m.op}`);
        }
      }
    });
    conn.on('close', () => conns.delete(conn));
    conn.on('error', () => {});
  });
  return new Promise((resolve) => server.listen(sockOf(home), () => resolve({ calls, close: () => { for (const c of conns) { c.destroy(); } server.close(); } })));
}

async function overTheHub() {
  const home = homeOf('fake');
  const fake = await fakeLinkHub(home);
  const last = (op) => [...fake.calls].reverse().find((x) => x.op === op);

  // Accounts and usage.
  const acc = await run(home, ['accounts']);
  check('accounts: group, signed in, plan and usage limits', acc.code === 0 && /claude-work\s+Claude Code\s+Work\s+work\s+yes\s+Max\s+5 hours 91%/.test(acc.out) && /codex-home\s+Codex\s+Home\s+no/.test(acc.out), acc.out);
  const usage = await run(home, ['usage']);
  check('usage: limits with when they reset, and spending per account with a total', usage.code === 0 && /Claude Code\/Work\s+Max\s+5 hours\s+91%\s+in (1 h|\d+ min)/.test(usage.out) && /Codex\/Home \(signed out\)/.test(usage.out) && /Claude Code · Work\s+3\s+5,000\s+\$1\.50/.test(usage.out) && /total\s+4\s+5,700\s+\$1\.50/.test(usage.out) && last('usage.history').args.days === 7, usage.out);
  const uj = await run(home, ['usage', '--days', '30', '--account', 'claude/work', '--json']);
  const ud = doc(uj);
  check('usage --days 30 --account --json: one account, matching the schema', uj.code === 0 && !matches(ud, 'usage') && ud.accounts.length === 1 && ud.history.total.turns === 3 && last('usage.history').args.days === 30, uj.out);
  const unoacc = await run(home, ['usage', '--account', 'nobody']);
  check('usage --account with no such account: exit 4', unoacc.code === 4, show(unoacc));

  // close and reveal.
  const rev = await run(home, ['reveal', 'Recep', '--json']);
  check('reveal --json: chat.reveal on the chat, matching the schema', rev.code === 0 && !matches(doc(rev), 'reveal') && last('chat.reveal').args.chat === 'w:c1', rev.out);
  const cl = await run(home, ['close', 'Recep']);
  check('close: chat.close, and how to continue it', cl.code === 0 && last('chat.close').args.chat === 'w:c1' && /Closed Deli Recep\. Continue it with: faustian start --account "claude\/Work" --continue sess-1/.test(cl.out), show(cl));
  const cl2 = await run(home, ['close', 'Recep', '--json']);
  check('close of a chat that is gone: exit 4, no-chat', cl2.code === 4 && doc(cl2).error.code === 'no-chat' && doc(cl2).error.exit === 4, cl2.out);

  // A Turkish window's refusal: English, and exit 4 for a closed chat.
  const tr = await run(home, ['show', 'Ali']);
  check('a window answering in Turkish: the message in English, exit 4', tr.code === 4 && /This chat is closed\./.test(tr.err), show(tr));
  check('…as JSON: no-chat', doc(await run(home, ['show', 'Ali', '--json'])).error.code === 'no-chat');

  // The steering commands' JSON (cli/schema.json).
  const shapes = [
    [['send', 'Can', 'hello', '--json'], 'send'],
    [['stop', 'Can', '--json'], 'stop'],
    [['start', '--account', 'claude-work', '--folder', ROOT, '--json'], 'start'],
    [['allow', 'Can', '--json'], 'answer'],
    [['mode', 'Can', '--json'], 'option.show'],
    [['mode', 'Can', 'plan', '--json'], 'option.set'],
    [['auto-approve', 'Can', 'off', '--json'], 'auto-approve'],
  ];
  for (const [args, name] of shapes) {
    const r = await run(home, args);
    check(`${args.slice(0, 2).join(' ')} --json matches the schema (${name})`, r.code === 0 && !matches(doc(r), name), `${matches(doc(r), name)} ${r.out}${r.err}`);
  }

  // Work items: the project of the current folder, or the one named.
  fs.mkdirSync(path.join(ROOT, 'shop', 'src'), { recursive: true });
  fs.mkdirSync(path.join(ROOT, 'elsewhere'), { recursive: true });
  const inShop = { cwd: path.join(ROOT, 'shop', 'src') };
  const pl = await run(home, ['project', 'list']);
  check('project list: title, id, items, progress, folder', pl.code === 0 && /Shop\s+pshop\s+3\s+1\/2/.test(pl.out) && /Site\s+psite/.test(pl.out), pl.out);
  check('project list --json matches the schema', !matches(doc(await run(home, ['project', 'list', '--json'])), 'project.list'));
  const its = await run(home, ['items'], inShop);
  check('items: the tree of the current folder\'s project, indented with numbers and statuses', its.code === 0 && last('project.overview').args.project === 'pshop' && /^1 Login page\s+accepted/m.test(its.out) && /^2 Cart\s+todo.*\[risky\]/m.test(its.out) && /^ {2}2\.1 Totals\s+running/m.test(its.out), its.out);
  const itsj = await run(home, ['items', '--json', '--status', 'running'], inShop);
  const td = doc(itsj);
  check('items --status running --json: only the running item and its ancestors', itsj.code === 0 && !matches(td, 'items') && td.tree.children.length === 1 && td.tree.children[0].children[0].title === 'Totals', itsj.out);
  const which = await run(home, ['items'], { cwd: path.join(ROOT, 'elsewhere') });
  check('items outside any project with several: exit 2, naming them', which.code === 2 && /which project\?.*Shop, Site/.test(which.err), show(which));
  const named = await run(home, ['items', 'shop', '--json'], { cwd: path.join(ROOT, 'elsewhere') });
  check('items <project> by its title, any case', named.code === 0 && last('project.overview').args.project === 'pshop', show(named));
  const noProj = await run(home, ['items', 'nowhere-at-all']);
  check('items with no such project: exit 4', noProj.code === 4 && /no project named nowhere-at-all/.test(noProj.err), show(noProj));
  const ishow = await run(home, ['item', 'show', '2'], inShop);
  check('item show: title, status, description, criteria, children', ishow.code === 0 && last('item.get').args.item === '2' && /2 Cart\s+todo\s+\[risky\]/.test(ishow.out) && /The cart page\./.test(ishow.out) && /· shows totals/.test(ishow.out) && /2\.1 Totals\s+running/.test(ishow.out), ishow.out);
  check('item show --json matches the schema', !matches(doc(await run(home, ['item', 'show', '2', '--json'], inShop)), 'item'));
  const inone = await run(home, ['item', 'show', '9', '--json'], inShop);
  check('item show of no such item: exit 4, no-item', inone.code === 4 && doc(inone).error.code === 'no-item', inone.out);
  const add = await run(home, ['item', 'add', 'Empty', 'cart', '--parent', '2', '--criteria', 'says so', '--criteria', 'has a link', '--size', 'm'], inShop);
  const added = last('items.create').args;
  check('item add: the words are the title, with parent, criteria and size', add.code === 0 && added.parent === '2' && added.items[0].title === 'Empty cart' && added.items[0].criteria.join('|') === 'says so|has a link' && added.items[0].size === 'M' && /Added 3\.1 Empty cart \(n0\)/.test(add.out), show({ add, added }));
  const addj = await run(home, ['item', 'add', '-', '--json', '--draft'], { ...inShop, input: JSON.stringify([{ title: 'A', children: [{ title: 'B' }] }, { title: 'C' }]) });
  check('item add - reads a JSON list on standard input (--json, drafts)', addj.code === 0 && !matches(doc(addj), 'item.add') && last('items.create').args.items.length === 2 && last('items.create').args.draft === true, addj.out);
  const addBad = await run(home, ['item', 'add', '-'], { ...inShop, input: '[{"no": "title"}]' });
  check('item add - with an item without a title: exit 2', addBad.code === 2, show(addBad));
  const acc2 = await run(home, ['item', 'accept', '2', '--json'], inShop);
  check('item accept --json', acc2.code === 0 && !matches(doc(acc2), 'item.status') && doc(acc2).status === 'accepted', acc2.out);
  const reo = await run(home, ['item', 'reopen', '2', '--comment', 'totals are wrong'], inShop);
  check('item reopen --comment', reo.code === 0 && last('item.reopen').args.comment === 'totals are wrong' && /Cart: reopened\./.test(reo.out), show(reo));
  const st = await run(home, ['item', 'start', '2', '--account', 'claude/work', '--json'], inShop);
  check('item start --account: the account by tool/label, the chat it opened', st.code === 0 && last('item.start').args.account === 'claude-work' && doc(st).chat === 'w:c9' && doc(st).branch === 'faustian/cart', st.out);
  fs.mkdirSync(path.join(ROOT, 'newproj'));
  const pn = await run(home, ['project', 'new', '--title', 'New one', '--folder', path.join(ROOT, 'newproj'), '--goal', 'Ship it', '--json']);
  check('project new --json: folder, title and goal', pn.code === 0 && !matches(doc(pn), 'project.new') && last('project.create').args.goal === 'Ship it' && last('project.create').args.folder === path.join(ROOT, 'newproj'), pn.out);

  // Devices.
  const dv = await run(home, ['devices']);
  check('devices: name, platform, runtime, state, id', dv.code === 0 && /iPhone 17\s+ios\s+iOS 26\.5\s+shutdown\s+UDID-1/.test(dv.out), dv.out);
  const dvj = await run(home, ['devices', '--booted', '--platform', 'iOS', '--json']);
  check('devices --booted --platform --json: the filters reach the hub', dvj.code === 0 && !matches(doc(dvj), 'devices') && last('devices.list').args.state === 'booted' && last('devices.list').args.platform === 'ios', dvj.out);
  const boot = await run(home, ['device', 'boot', 'iPhone 17', '--json']);
  check('device boot --json', boot.code === 0 && !matches(doc(boot), 'device') && doc(boot).device.state === 'booted' && last('device.boot').args.device === 'iPhone 17', boot.out);
  const out = path.join(ROOT, 'copy.jpg');
  const shot = await run(home, ['device', 'screenshot', 'iPhone 17', '-o', out, '--json']);
  check('device screenshot -o FILE copies the picture there', shot.code === 0 && !matches(doc(shot), 'device.screenshot') && doc(shot).file === out && fs.readFileSync(out, 'utf8') === 'JPEG', shot.out);
  const url = await run(home, ['device', 'open-url', 'iPhone 17', 'myapp://orders']);
  check('device open-url', url.code === 0 && last('device.openUrl').args.url === 'myapp://orders' && /Opened myapp:\/\/orders on iPhone 17/.test(url.out), show(url));

  fake.close();
}

// ---------------------------------------------------------------- 3. a real hub and real window code

async function realHub() {
  const hub = await startHub();
  children.push(hub);
  const w = await fakeWindow('One');
  const recep = w.openChat('Deli Recep');
  recep.sessionId = 'sess-recep';
  const temel = w.openChat('Uzun Temel');
  await settle();
  const list = doc(await run(HOME, ['chats', '--json']));
  const keyOf = (nick) => (list.chats.find((x) => x.nickname === nick) || {}).key;
  const asAgent = { env: { FAUSTIAN_CHAT: keyOf('Uzun Temel') } };

  const rev = await run(HOME, ['reveal', 'Recep']);
  check('reveal: through the hub to the window, which brings the tab forward', rev.code === 0 && (w.revealed || []).includes(recep.id) && /Deli Recep is in front/.test(rev.out), show(rev));
  const revAgent = await run(HOME, ['reveal', 'Recep'], asAgent);
  check('reveal from an agent\'s chat: refused (exit 5)', revAgent.code === 5 && /agents cannot/.test(revAgent.err), show(revAgent));
  const clAgent = await run(HOME, ['close', 'Recep', '--json'], asAgent);
  check('close from an agent\'s chat: refused (exit 5), the chat stays', clAgent.code === 5 && doc(clAgent).error.code === 'not-allowed' && w.open.has(recep.id), clAgent.out);
  const cl = await run(HOME, ['close', 'Recep', '--json']);
  check('close: the window closes the chat and gives its session id', cl.code === 0 && !matches(doc(cl), 'close') && doc(cl).sessionId === 'sess-recep' && !w.open.has(recep.id), cl.out);
  await settle();
  const after = doc(await run(HOME, ['chats', '--json']));
  check('a closed chat leaves the list', after.chats.length === 1 && after.chats[0].nickname === 'Uzun Temel');
  check('the window logged who closed it', w.logs.some((l) => /terminal close/.test(l)));

  // usage.history: the hub reads the token log itself.
  const now = new Date();
  const month = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}.jsonl`;
  fs.mkdirSync(path.join(HOME, '.faustian', 'usage'), { recursive: true });
  fs.writeFileSync(path.join(HOME, '.faustian', 'usage', month), JSON.stringify({ at: now.toISOString(), account: 'acc-claude', accountName: 'Claude Code · Work', tool: 'claude', chat: 'x', tokens: { total: 900 }, cost: { amount: 0.25, currency: 'USD' } }) + '\n');
  const uj = await run(HOME, ['usage', '--days', '1', '--json']);
  const ud = doc(uj);
  check('usage: limits from the window, spending from the hub\'s token log', uj.code === 0 && !matches(ud, 'usage') && ud.limits === true && ud.accounts.some((a) => a.id === 'acc-claude') && ud.history.total.turns === 1 && ud.history.total.cost === 0.25, uj.out);
  const agentUsage = await run(HOME, ['usage', '--json'], asAgent);
  check('usage from an agent\'s chat (a read): allowed', agentUsage.code === 0, show(agentUsage));

  // The user's terminal may make more calls than an outside client (120 in 10 s, not 30).
  const c = rawLink(undefined, { socket: require('../platform').hubSocket(HOME) });
  let refused = 0;
  await Promise.all(Array.from({ length: 60 }, () => c.call('hub.status').catch(() => { refused++; })));
  check('the terminal makes 60 calls at once without "too many requests"', refused === 0, `${refused} refused`);
  c.close();

  // faustian machine run in an agent's chat: the hub sees the agent, and pairing is the user's.
  const grants = await run(HOME, ['machine', 'grants', 'nobody', '--see'], asAgent);
  check('faustian machine grants from an agent\'s chat: refused (exit 5)', grants.code === 5, show(grants));
  const mine = await run(HOME, ['machine', 'grants', 'nobody', '--see']);
  check('…and from the user\'s terminal it gets as far as the computer (exit 4: none named so)', mine.code === 4, show(mine));

  temel.state = 'idle';
  hub.kill();
}

async function main() {
  process.on('exit', () => {
    for (const ch of children) { try { ch.kill(); } catch { /* gone */ } }
    // The hub may still be writing its log as it goes.
    try { fs.rmSync(ROOT, { recursive: true, force: true, maxRetries: 3 }); } catch { /* left for the system to clean */ }
  });
  await helpAndUsage();
  await overTheHub();
  await realHub();
  const { passed, failed } = counts();
  console.log(`\ncli audit: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
