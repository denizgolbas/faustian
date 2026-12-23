// `faustian machines` and `faustian machine ...`: Faustian across computers from a terminal
// (docs/plans/multi-machine.md, "The CLI"). Pairing works on a computer without a screen, such as a
// build server reached over SSH: `faustian machine accept` there prints the pairing link and asks
// "Allow Laptop? [y/N]" when the laptop answers; `faustian machine add <link>` pairs from here.
// Every command is one Link operation of link/machines.js, answered by the hub's remote/peers.js.
const path = require('path');
const { spawn } = require('child_process');
const link = require('../link/client');

const SUBCOMMANDS = {
  accept: '[--name N] [--yes]   prints a pairing link for another computer of yours, then asks to allow it',
  add: '<link> [--yes]          pairs with the computer of a pairing link',
  grants: '<computer> [--none|--see|--steer|--start [--any-folder]] [--agents on|off]   shows or sets what it may do here',
  revoke: '<computer> [--yes]   unpairs a computer, on both sides',
  rename: '<computer> <name>    renames a computer, here only',
  access: 'on|off [--hours H]   lets other computers in, or not',
};

/**
 * The hub, without needing a window: a computer without a screen has none. When no hub runs,
 * one is started (it stays while computer access is on).
 */
async function hubOnly(ctx, h) {
  // Run inside an agent's chat (FAUSTIAN_CHAT, its token), the command gets no more than the agent:
  // pairing and grants are the user's own (`agents: false`), so an agent's `faustian machine` is refused.
  const connect = () => link.connect({ name: 'faustian-cli', reconnect: false, timeout: 60000, ...(h.whereRun ? h.whereRun() : {}) });
  ctx.client = connect();
  if (await h.hubStatus(ctx)) { return; }
  ctx.client.close();
  const env = { ...process.env, ELECTRON_RUN_AS_NODE: '1' };
  for (const k of ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_MCP_TOKEN']) { delete env[k]; }
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env, detached: true, stdio: 'ignore', windowsHide: true });
  child.on('error', () => {});
  child.unref();
  ctx.note('Started Faustian\'s hub.');
  for (let i = 0; i < 40; i++) {
    await new Promise((r) => setTimeout(r, 150));
    ctx.client = connect();
    if (await h.hubStatus(ctx)) { return; }
    ctx.client.close();
  }
  throw new h.CliError(h.EXIT.notRunning, 'not-running', 'Faustian\'s hub did not start.');
}

const when = (ms) => (ms ? new Date(ms).toLocaleString() : 'never');

async function cmdMachines(ctx, h) {
  await hubOnly(ctx, h);
  const list = await h.call(ctx, 'machines.list');
  if (ctx.json) { ctx.emit({ machines: list }); return h.EXIT.ok; }
  if (!list.length) { ctx.note('No other computer is linked. Pair one with faustian machine accept (there) and faustian machine add <link> (here).'); return h.EXIT.ok; }
  const { c } = ctx;
  ctx.out(h.table([
    ['COMPUTER', 'STATE', 'LAST SEEN', 'THIS ONE MAY THERE', 'IT MAY HERE'].map((x) => c.dim(x)),
    ...list.map((m) => [c.bold(m.name), m.online ? c.green('online') : 'offline', m.online ? 'now' : when(m.lastSeen), m.canThere, m.canHere]),
  ]));
  return h.EXIT.ok;
}

/**
 * Answers the hub's pairing questions put to this terminal: both computers show the same six
 * digits; on a terminal the user types y, a script passes --yes.
 */
function answerPairing(ctx, h, onAsk) {
  const listener = async (m) => {
    if (m.event !== 'machine.pairAsk') { return; }
    if (onAsk) { onAsk(m); }
    const who = m.side === 'target' ? `Allow ${m.name} to connect to this computer?` : `Pair with ${m.name}?`;
    if (!ctx.json) { ctx.note(`${m.name} shows ${m.compare}. Go on only if the other computer shows ${m.compare} too.`); }
    let ok = !!ctx.flags.yes;
    if (!ok && ctx.interactive) { ok = await h.askYesNo(`${who} [y/N] `, false); }
    if (ctx.json) { ctx.emit({ event: 'pairAsk', name: m.name, compare: m.compare, answer: ok }); }
    await h.call(ctx, 'machine.answer', { ask: m.ask, ok }).catch(() => {});
  };
  ctx.client.on('event', listener);
  return () => ctx.client.off('event', listener);
}

async function accept(ctx, h) {
  await hubOnly(ctx, h);
  const started = await h.call(ctx, 'machine.accept', { ...(ctx.flags.name ? { name: ctx.flags.name } : {}) });
  if (!/^faustian-pair:[^#]+#/.test(started.link)) { throw new h.CliError(h.EXIT.failed, 'no-address', 'this computer has no address another computer can reach yet; check its network, or set a tunnel in Faustian\'s phone access settings'); }
  if (ctx.json) { ctx.emit({ event: 'link', link: started.link, expires: started.expires, name: started.name }); } else {
    ctx.note(`On the other computer, run Faustian: Add A Computer and paste this link, or there: faustian machine add '<link>'. It works once, for ${Math.round((started.expires - Date.now()) / 60000)} minutes.`);
    ctx.line(started.link);
  }
  return new Promise((resolve) => {
    let done = false;
    const finish = (code, word, message) => {
      if (done) { return; }
      done = true;
      clearTimeout(timer);
      stop();
      ctx.client.off('event', onEvent);
      if (ctx.json) { ctx.emit({ event: 'end', result: word, ...(message ? { message } : {}) }); } else if (message) { ctx.note(message); }
      resolve(code);
    };
    const stop = answerPairing(ctx, h);
    const onEvent = (m) => {
      if (m.event === 'machine.paired') { finish(h.EXIT.ok, 'paired', `Paired with ${m.name}. It may see and steer this computer's chats; change that with faustian machine grants ${JSON.stringify(m.name)}.`); }
      if (m.event === 'machine.pairRefused') { finish(h.EXIT.notAllowed, 'refused', m.by === 'here' ? 'Not paired: not allowed here.' : 'Not paired: the other computer did not allow it.'); }
    };
    ctx.client.on('event', onEvent);
    ctx.client.on('disconnect', () => finish(h.EXIT.notRunning, 'disconnected', 'Faustian\'s hub closed.'));
    // The link lasts five minutes; a question then has two more to be answered.
    const timer = setTimeout(() => finish(h.EXIT.timeout, 'expired', 'The pairing link expired without a computer.'), Math.max(1000, started.expires - Date.now()) + 125000);
    process.once('SIGINT', () => finish(h.EXIT.ok, 'interrupted'));
  });
}

async function add(ctx, h) {
  const text = ctx.rest[1];
  if (!text) { throw h.usageError('machine add needs the pairing link the other computer shows'); }
  await hubOnly(ctx, h);
  const stop = answerPairing(ctx, h);
  try {
    if (!ctx.json) { ctx.note('Pairing with the other computer…'); }
    const m = await h.call(ctx, 'machine.add', { link: text }, { timeout: 200000 });
    if (ctx.json) { ctx.emit({ machine: m }); } else { ctx.line(`Paired with ${m.name}.`); }
    return h.EXIT.ok;
  } finally { stop(); }
}

const LEVEL_FLAGS = ['none', 'see', 'steer', 'start'];

async function grants(ctx, h) {
  const computer = ctx.rest[1];
  if (!computer) { throw h.usageError('which computer? See faustian machines'); }
  const given = LEVEL_FLAGS.filter((x) => ctx.flags[x]);
  if (given.length > 1) { throw h.usageError(`give one of ${LEVEL_FLAGS.map((x) => `--${x}`).join(', ')}`); }
  const agents = ctx.flags.agents === undefined ? undefined : { on: true, yes: true, off: false, no: false }[String(ctx.flags.agents).toLowerCase()];
  if (ctx.flags.agents !== undefined && agents === undefined) { throw h.usageError('--agents takes on or off'); }
  await hubOnly(ctx, h);
  if (given.length || agents !== undefined) { await h.call(ctx, 'machine.setGrants', { computer, ...(given.length ? { level: given[0] } : {}), ...(ctx.flags['any-folder'] ? { anyFolder: true } : {}), ...(agents !== undefined ? { agents } : {}) }); }
  const g = await h.call(ctx, 'machine.grants', { computer });
  if (ctx.json) { ctx.emit(g); return h.EXIT.ok; }
  const what = (x) => `${x.level}${x.level === 'start' ? ` (accounts: ${(x.accounts || []).join(', ') || 'none'}; folders: ${Array.isArray(x.folders) ? x.folders.join(', ') || 'none' : x.folders})` : ''}; agents: ${x.agents ? 'on' : 'off'}`;
  ctx.line(`${g.machine} may here: ${what(g.here)}`);
  ctx.line(`This computer may on ${g.machine}: ${what(g.there)}`);
  return h.EXIT.ok;
}

async function revoke(ctx, h) {
  const computer = ctx.rest[1];
  if (!computer) { throw h.usageError('which computer? See faustian machines'); }
  await hubOnly(ctx, h);
  if (!ctx.flags.yes) {
    if (!ctx.interactive) { throw new h.CliError(h.EXIT.notAllowed, 'needs-confirmation', `Unpairing ${computer} needs --yes.`); }
    if (!(await h.askYesNo(`Unpair ${computer}? Neither computer will reach the other until they are paired again. [y/N] `, false))) { throw new h.CliError(h.EXIT.notAllowed, 'needs-confirmation', 'Not confirmed; nothing changed.'); }
  }
  await h.call(ctx, 'machine.revoke', { computer });
  if (ctx.json) { ctx.emit({ revoked: computer }); } else { ctx.line(`Unpaired ${computer}.`); }
  return h.EXIT.ok;
}

async function rename(ctx, h) {
  const [, computer, name] = ctx.rest;
  if (!computer || !name) { throw h.usageError('machine rename <computer> <new name>'); }
  await hubOnly(ctx, h);
  const r = await h.call(ctx, 'machine.rename', { computer, name });
  if (ctx.json) { ctx.emit(r); } else { ctx.line(`${computer} is now ${r.name}.`); }
  return h.EXIT.ok;
}

async function access(ctx, h) {
  const word = String(ctx.rest[1] || '').toLowerCase();
  if (!['on', 'off'].includes(word)) { throw h.usageError('machine access takes on or off'); }
  await hubOnly(ctx, h);
  const a = await h.call(ctx, 'machine.access', { on: word === 'on', ...(ctx.flags.hours ? { hours: ctx.flags.hours } : {}) });
  if (ctx.json) { ctx.emit({ access: a }); return h.EXIT.ok; }
  ctx.line(a && a.on ? `Computer access is on until ${when(a.expiresAt)}.` : 'Computer access is off.');
  return h.EXIT.ok;
}

async function cmdMachine(ctx, h) {
  const sub = ctx.rest[0];
  const run = { accept, add, grants, revoke, rename, access }[sub];
  if (!run) { throw h.usageError(`machine takes ${Object.keys(SUBCOMMANDS).join(', ')}:\n${Object.entries(SUBCOMMANDS).map(([n, a]) => `  faustian machine ${n} ${a}`).join('\n')}`); }
  return run(ctx, h);
}

module.exports = { cmdMachines, cmdMachine, SUBCOMMANDS, hubOnly };
