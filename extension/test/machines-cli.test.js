// The `faustian` CLI across computers: real hubs in scratch homes, the real window code on the
// laptop and the desktop, and a build server with no window at all, paired from its terminal
// (`faustian machine accept`, as over SSH). Pairing both ways from terminals, `faustian machines`,
// handles with the computer's prefix, --machine and FAUSTIAN_MACHINE, `chats --all-machines`,
// grants, exit code 8 while the other computer is offline and --queue into the outbox, rename and
// revoke. Run: node test/machines-cli.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const platform = require('../platform');
const { computer, until, sleep } = require('./machines-fakes');

const CLI = path.join(__dirname, '..', 'cli', 'faustian.js');
const children = [];

function envOf(home, extra = {}) {
  const env = { ...process.env, HOME: home, USERPROFILE: home, NO_COLOR: '1', FAUSTIAN_LAUNCH: '', FAUSTIAN_MACHINES_LOOPBACK: '1', FAUSTIAN_MACHINES_PING_MS: '1000', FAUSTIAN_HUB_IDLE_MS: '600000', ...extra };
  for (const k of ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_MCP_TOKEN', 'FAUSTIAN_MACHINE']) { if (!(k in extra)) { delete env[k]; } }
  return env;
}

/** Starts the CLI on a computer's home and leaves it running; `.done` resolves with code and output. */
function start(home, args, extra) {
  const child = spawn(process.execPath, [CLI, ...args], { env: envOf(home, extra), stdio: ['pipe', 'pipe', 'pipe'] });
  children.push(child);
  const r = { child, out: '', err: '' };
  child.stdout.on('data', (d) => { r.out += d; });
  child.stderr.on('data', (d) => { r.err += d; });
  child.stdin.end();
  r.done = new Promise((resolve) => child.on('close', (code) => resolve({ code, out: r.out, err: r.err })));
  return r;
}
const run = (home, args, extra) => start(home, args, extra).done;
/** The pairing link a terminal printed, once its whole line is there (output comes in pieces). */
const linkIn = (out) => { const m = /(faustian-pair:\S+)\r?\n/.exec(out); return m ? m[1] : ''; };
const jsonLines = (out) => out.split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return {}; } });

async function main() {
  const A = await computer('Laptop');
  const D = await computer('Desktop');
  // The build server: a home and nothing running; its terminal starts the hub.
  const S = { home: fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-mm-server-')) };
  const serverHubPid = () => { try { const m = /hub started[^\n]*"pid":(\d+)/.exec(fs.readFileSync(path.join(S.home, '.faustian', 'remote', 'hub.log'), 'utf8')); return m ? Number(m[1]) : 0; } catch { return 0; } };
  process.on('exit', () => {
    for (const c of children) { try { c.kill(); } catch { /* gone */ } }
    const pid = serverHubPid();
    if (pid) { try { process.kill(pid); } catch { /* gone */ } }
    A.clean(); D.clean();
    // Windows keeps a folder busy for a moment after the process that wrote in it is ended.
    try { fs.rmSync(S.home, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 }); } catch { /* still writing */ }
  });
  process.env.HOME = A.home; process.env.USERPROFILE = A.home;
  const { check, counts, fakeWindow } = require('./fakes');
  const noMethods = { 'faustian.remote.methods': [], 'faustian.remote.lanPort': 1 };
  const wa = await fakeWindow('Laptop', { ...noMethods }, { home: A.home, machines: true });
  const wd = await fakeWindow('Desktop', { ...noMethods }, { home: D.home, machines: true });
  wa.answer = (text, buttons) => buttons.find((b) => /^(mcPairYes|Pair|Allow)$/.test(b)) || buttons[0];

  // ---- a build server without a screen, paired from its terminal
  const accept = start(S.home, ['machine', 'accept', '--name', 'Build Server', '--yes', '--json']);
  await until(() => /"event":"link"[^\n]*\n/.test(accept.out), 10000);
  const linkLine = jsonLines(accept.out).find((x) => x.event === 'link');
  check('machine accept starts the hub on a computer without one and prints a pairing link', !!linkLine && /^faustian-pair:/.test(linkLine.link) && platform.hubUp(platform.hubSocket(S.home)), accept.err);
  const fromLaptop = await wa.machines.request('add', { link: linkLine.link }, 30000);
  const accepted = await accept.done;
  check('...the laptop adds it, both compare the code, and the terminal says it is paired', fromLaptop.ok && accepted.code === 0 && jsonLines(accepted.out).some((x) => x.event === 'end' && x.result === 'paired') && jsonLines(accepted.out).some((x) => x.event === 'pairAsk' && x.answer === true && /^\d{3} ?\d{3}$/.test(x.compare)), [fromLaptop, accepted.code, accepted.err]);
  await until(() => wa.machines.list().some((m) => m.name === 'Build Server' && m.online));
  check('the build server shows in the laptop\'s list of computers (the sidebar\'s), online', wa.machines.list().some((m) => m.name === 'Build Server' && m.online), wa.machines.list());
  await sleep(1500);
  check('...and its hub stays up with no window, while it accepts computers', platform.hubUp(platform.hubSocket(S.home)));

  // ---- a script without --yes is never paired
  const noYes = start(D.home, ['machine', 'accept']);
  await until(() => linkIn(noYes.out), 10000);
  const refusedAdd = await wa.machines.request('add', { link: linkIn(noYes.out) }, 30000);
  const noYesDone = await noYes.done;
  check('machine accept in a script without --yes refuses: exit 5, nothing paired', noYesDone.code === 5 && !refusedAdd.ok && !wa.machines.list().some((m) => m.name === 'Desktop'), [noYesDone.code, noYesDone.err, refusedAdd]);

  // ---- both sides from terminals: accept on the desktop, add on the laptop
  const accept2 = start(D.home, ['machine', 'accept', '--yes']);
  await until(() => linkIn(accept2.out), 10000);
  const added = await run(A.home, ['machine', 'add', linkIn(accept2.out), '--yes']);
  const accept2Done = await accept2.done;
  check('machine add on the laptop and machine accept on the desktop pair them', added.code === 0 && /Paired with Desktop/.test(added.out) && accept2Done.code === 0 && /Paired with Laptop/.test(accept2Done.err), [added, accept2Done.err]);
  check('the desktop\'s window was not asked: its terminal was', ![...wd.questions, ...wd.warnings].some((q) => /connect to this computer|mcPairAsk/.test(q)), wd.warnings);
  const desk = () => wa.machines.list().find((m) => m.name === 'Desktop') || {};

  const listed = await run(A.home, ['machines', '--json']);
  const ms = (jsonLines(listed.out)[0] || {}).machines || [];
  check('faustian machines lists both, online, with what this computer may do there', listed.code === 0 && ms.length === 2 && ms.find((m) => m.name === 'Desktop').online && ms.find((m) => m.name === 'Desktop').canThere === 'steer', listed.out);
  const table = await run(A.home, ['machines']);
  check('...and as a table', /COMPUTER\s+STATE/.test(table.out) && /Build Server\s+online/.test(table.out), table.out);

  // ---- chats of the other computer
  wa.openChat('Deli Recep');
  const temel = wd.openChat('Varyemez Temel', { brain: async (text) => (/six times seven/.test(text) ? 'Varyemez Temel says: 42' : `got: ${text}`) });
  await until(() => (desk().chats || []).some((x) => x.nickname === 'Varyemez Temel'), 10000);
  const all = await run(A.home, ['chats', '--all-machines', '--json']);
  const chats = (jsonLines(all.out)[0] || {}).chats || [];
  check('chats --all-machines: this computer\'s and the desktop\'s, with the computer', chats.some((x) => x.nickname === 'Deli Recep' && !x.machine) && chats.some((x) => x.nickname === 'Varyemez Temel' && x.machine && x.machine.name === 'Desktop'), all.out);
  const allTable = await run(A.home, ['chats', '--all-machines']);
  check('...as a table with a COMPUTER column', /^COMPUTER\s+CHAT/m.test(allTable.out) && /^Desktop\s+Varyemez Temel/m.test(allTable.out) && /^this\s+Deli Recep/m.test(allTable.out), allTable.out);
  const plain = await run(A.home, ['chats', '--json']);
  check('plain chats stays this computer\'s', ((jsonLines(plain.out)[0] || {}).chats || []).every((x) => !x.machine));
  const byFlag = await run(A.home, ['-m', 'Desktop', 'chats', '--json']);
  check('-m Desktop chats: the desktop\'s only', ((jsonLines(byFlag.out)[0] || {}).chats || []).map((x) => x.nickname).join() === 'Varyemez Temel', byFlag.out);
  const byEnv = await run(A.home, ['chats', '--json'], { FAUSTIAN_MACHINE: 'desktop' });
  check('FAUSTIAN_MACHINE=desktop does the same', ((jsonLines(byEnv.out)[0] || {}).chats || []).map((x) => x.nickname).join() === 'Varyemez Temel', byEnv.out);

  const asked = await run(A.home, ['send', 'desktop:Temel', 'What is six times seven?', '--wait', '--timeout', '30']);
  check('faustian send desktop:Temel "…" --wait prints the reply', asked.code === 0 && /42/.test(asked.out), [asked.code, asked.out, asked.err]);
  const shown = await run(A.home, ['show', 'Temel', '--machine', 'Desktop']);
  check('show with --machine reads the desktop\'s chat', shown.code === 0 && /six times seven/.test(shown.out), shown.err);
  const nick = await run(A.home, ['send', 'Temel', 'by nickname', '--wait', '--timeout', '30']);
  check('a nickname only the desktop has reaches it', nick.code === 0 && /got: by nickname/.test(nick.out), [nick.code, nick.err]);
  const nowhere = await run(A.home, ['send', 'Nowhere:Temel', 'x']);
  check('an unknown computer: exit 4', nowhere.code === 4 && /no computer named Nowhere/.test(nowhere.err), [nowhere.code, nowhere.err]);
  const started = await run(A.home, ['start', '--account', 'Work', '--machine', 'Desktop', '--json']);
  check('start --machine Desktop without the start grant is refused: exit 5', started.code === 5, [started.code, started.out]);

  // ---- grants from the desktop's terminal
  const see = await run(D.home, ['machine', 'grants', 'Laptop', '--see', '--json']);
  check('machine grants Laptop --see sets it, on the desktop', see.code === 0 && jsonLines(see.out)[0].here.level === 'see', see.out);
  await until(async () => ((jsonLines((await run(A.home, ['machines', '--json'])).out)[0] || {}).machines || []).some((m) => m.name === 'Desktop' && m.canThere === 'see'));
  const seeOnly = await run(A.home, ['send', 'desktop:Temel', 'not allowed']);
  check('...and the laptop may no longer send: exit 5', seeOnly.code === 5, [seeOnly.code, seeOnly.err]);
  const back = await run(D.home, ['machine', 'grants', 'Laptop', '--steer']);
  check('...back to steer, as text', back.code === 0 && /Laptop may here: steer/.test(back.out), back.out);
  const two = await run(D.home, ['machine', 'grants', 'Laptop', '--see', '--steer']);
  check('two levels at once: exit 2', two.code === 2);
  check('...its agents are off by default, and the text says so', /Laptop may here: steer.*agents: off/.test(back.out), back.out);
  const agentsOn = await run(D.home, ['machine', 'grants', 'Laptop', '--agents', 'on', '--json']);
  const onG = (jsonLines(agentsOn.out)[0] || {}).here || {};
  check('machine grants Laptop --agents on turns its agents on, the level kept', agentsOn.code === 0 && onG.agents === true && onG.level === 'steer', agentsOn.out);
  const agentsOff = await run(D.home, ['machine', 'grants', 'Laptop', '--agents', 'off']);
  check('...--agents off turns them off again', agentsOff.code === 0 && /agents: off/.test(agentsOff.out), agentsOff.out);
  const agentsBad = await run(D.home, ['machine', 'grants', 'Laptop', '--agents', 'maybe']);
  check('...--agents takes on or off: exit 2', agentsBad.code === 2, [agentsBad.code, agentsBad.err]);

  // ---- the desktop offline: exit 8, and --queue waits in the outbox
  const off = await run(D.home, ['machine', 'access', 'off']);
  check('machine access off', off.code === 0 && /off/.test(off.out), off.out);
  await until(() => !desk().online, 10000);
  const offline = await run(A.home, ['send', 'desktop:Temel', 'late']);
  check('sending to an offline computer: exit 8, saying --queue would keep it', offline.code === 8 && /offline/.test(offline.err) && /--queue/.test(offline.err), [offline.code, offline.err]);
  const queued = await run(A.home, ['send', 'desktop:Temel', 'kept for later', '--queue', '--json']);
  check('with --queue it goes to the outbox', queued.code === 0 && jsonLines(queued.out).some((x) => x.event === 'outbox' && x.outbox), [queued.code, queued.out, queued.err]);
  const on = await run(D.home, ['machine', 'access', 'on', '--hours', '1']);
  check('machine access on --hours 1', on.code === 0 && /on until/.test(on.out), on.out);
  await until(() => temel.items.some((i) => i.kind === 'user' && /kept for later/.test(i.text)), 40000);
  await sleep(1500);
  check('...and is delivered once when the desktop is back', temel.items.filter((i) => i.kind === 'user' && /kept for later/.test(i.text)).length === 1 && !temel.items.some((i) => /\blate\b/.test(i.text || '')));

  // ---- rename and revoke
  const renamed = await run(A.home, ['machine', 'rename', 'Build Server', 'Builder']);
  check('machine rename', renamed.code === 0 && wa.machines.list().some((m) => m.name === 'Builder') || /Builder/.test(renamed.out), renamed);
  const badName = await run(A.home, ['machine', 'rename', 'Builder', 'a:b']);
  check('...not to a name with ":"', badName.code !== 0);
  const noConfirm = await run(A.home, ['machine', 'revoke', 'Builder']);
  check('machine revoke in a script needs --yes: exit 5', noConfirm.code === 5, noConfirm.err);
  const revoked = await run(A.home, ['machine', 'revoke', 'Builder', '--yes']);
  await until(() => !wa.machines.list().some((m) => m.name === 'Builder'));
  // The build server hears of it over the link: its list is empty once it has.
  let serverSide = {};
  await until(async () => { serverSide = await run(S.home, ['machines', '--json']); return ((jsonLines(serverSide.out)[0] || {}).machines || []).length === 0; });
  check('machine revoke unpairs on both sides', revoked.code === 0 && ((jsonLines(serverSide.out)[0] || {}).machines || []).length === 0, serverSide.out);

  // ---- logs: no message text
  await sleep(300);
  check('the hubs\' logs carry no message text', ![A.log(), D.log()].some((l) => /six times seven|kept for later/.test(l)));

  const { passed, failed } = counts();
  console.log(`machines cli: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); console.log('FAIL crashed'); process.exit(1); });
