// The `faustian` command: the chats running in Faustian, from a terminal or a script. It is a thin
// front end over Faustian Link (link/client.js and link/ops.js): every command is one or a few Link
// operations, so the CLI, the MCP server and later voice see the same chats under the same rules.
// It runs with the editor's own Node (ELECTRON_RUN_AS_NODE=1, see cli/faustian) or any Node.
//
//   faustian chats            faustian send Recep "run the tests" --wait
//   faustian follow Recep     faustian allow Recep
//
// Text goes to standard output; messages about the command itself to standard error, so
// `faustian send x --wait > reply.txt` keeps only the reply. `--json` prints one JSON document
// (one object per line for follow and --wait), always with "v": 1.
const fs = require('fs');
const os = require('os');
const path = require('path');
const readline = require('readline');
const { spawn } = require('child_process');
const link = require('../link/client');
const ops = require('../link/ops');
const render = require('../link/render');
const modes = require('../link/modes');
const platform = require('../platform');
const machines = require('./machines');
const items = require('./items');
const devices = require('./devices');
const { ROUTABLE } = require('../link/machines');

/** Exit codes, as the plan fixes them for scripts. */
const EXIT = { ok: 0, failed: 1, usage: 2, notRunning: 3, notFound: 4, notAllowed: 5, permission: 6, skipped: 7, offline: 8, timeout: 124 };
const NOT_RUNNING = 'Faustian is not running. Start it, or pass --launch.';

class CliError extends Error {
  /** @param {number} exit @param {string} code a fixed word scripts can test @param {string} message */
  constructor(exit, code, message, data) { super(message); this.exit = exit; this.word = code; this.data = data; }
}
const usageError = (message) => new CliError(EXIT.usage, 'usage', message);
/** The job commands (jobs, job, runs, run) live in jobs/cli.js; they get this file's helpers. */
const jobCommand = (name) => (ctx) => require('../jobs/cli')[name](ctx, { EXIT, CliError, usageError, link, spawn, whereRun, hubStatus, call, table, display, resolveAccount, askYesNo, printItems });

// ---------------------------------------------------------------- the commands

/** `faustian chat` words: the mark (chat.flag) each sets or clears, and what it does (for help). */
const CHAT_MARKS = {
  star: { flag: 'starred', on: true, about: '<chat>  follow it: it stays in Takipte at the top of the chat list' },
  unstar: { flag: 'starred', on: false, about: '<chat>  stop following it' },
  flag: { flag: 'important', on: true, about: '<chat>  flag it important: it comes first in its group' },
  unflag: { flag: 'important', on: false, about: '<chat>  clear the important flag' },
};

/**
 * Every command: the Link operation it maps onto (its description comes from Link's table when the
 * table has it), its arguments and flags. Flag types: bool, string, int, list (repeatable).
 */
const COMMANDS = {
  status: { op: 'hub.status', args: '', pos: [0, 0], run: cmdStatus, local: true },
  chats: { op: 'chats.list', args: '[--waiting] [--tool T] [--folder F] [--window W] [--all-machines]', pos: [0, 0], flags: { waiting: 'bool', tool: 'string', folder: 'string', window: 'string', 'all-machines': 'bool' }, run: cmdChats },
  show: { op: 'chat.read', args: '<chat> [--last N]', pos: [1, 1], about: 'A chat\'s latest items as text: messages, tool calls, edits, open cards.', flags: { last: 'int' }, run: cmdShow },
  follow: { op: 'chat.follow', args: '<chat> [--last N] [--until idle]', pos: [1, 1], about: 'Print a chat, then what it does as it happens, until Ctrl+C (or until it is idle).', flags: { last: 'int', until: 'string' }, run: cmdFollow },
  permissions: { op: 'chat.read', args: '[<chat>]', pos: [0, 1], about: 'The open permission cards, with their options.', run: cmdPermissions },
  accounts: { op: 'accounts.list', args: '', pos: [0, 0], about: 'The agent accounts: id, agent, label, group, whether signed in, plan and how much of each usage limit is used.', run: cmdAccounts },
  usage: { op: 'usage.history', args: '[--account A] [--days 1|7|30]', pos: [0, 0], about: 'Each account\'s usage limits (percent used, when they reset) and what it spent per day: turns, tokens, cost.', flags: { account: 'string', days: 'int' }, run: cmdUsage },
  projects: { op: 'projects.list', args: '', pos: [0, 0], about: 'The known project folders, as the folder picker has them (work-item projects: faustian project list).', run: cmdProjects },
  send: { op: 'chat.send', args: '<chat> <text>|- [--stdin] [--attach FILE] [--queue] [--wait] [--timeout S] [--on-permission fail|ask|wait]', pos: [1, Infinity], about: 'Send a message to a chat; with --wait, print the reply.', flags: { stdin: 'bool', attach: 'list', queue: 'bool', wait: 'bool', timeout: 'int', 'on-permission': 'string' }, run: cmdSend },
  stop: { op: 'chat.stop', args: '<chat>', pos: [1, 1], about: 'Stop the running turn of a chat.', run: cmdStop },
  chat: { op: 'chat.flag', args: `${Object.keys(CHAT_MARKS).join('|')} <chat>`, pos: [2, 2], about: 'Mark a chat: follow it (star: it stays in Takipte at the top of the chat list) or flag it important, or clear the mark.', run: chatMark },
  start: { op: 'agent.start', args: '--account A [--folder F] [--prompt T] [--model M] [--effort E] [--mode M] [--continue SESSION] [--wait] [--timeout S] [--on-permission fail|ask|wait]', pos: [0, 0], about: 'Start an agent with an account in a folder (the current one by default), on a model, effort and mode if given.', flags: { account: 'string', folder: 'string', prompt: 'string', model: 'string', effort: 'string', mode: 'string', continue: 'string', wait: 'bool', timeout: 'int', 'on-permission': 'string' }, run: cmdStart },
  close: { op: 'chat.close', args: '<chat>', pos: [1, 1], about: 'Close a chat, as its tab\'s close button does: the agent ends; faustian start --continue SESSION brings it back.', run: (ctx) => cmdTab(ctx, 'close') },
  reveal: { op: 'chat.reveal', args: '<chat>', pos: [1, 1], about: 'Bring a chat\'s tab forward in its window.', run: (ctx) => cmdTab(ctx, 'reveal') },
  allow: { op: 'permission.answer', args: '<chat> [--card ID] [--always]', pos: [1, 1], about: 'Allow the open permission card (once, or always).', flags: { card: 'string', always: 'bool' }, run: (ctx) => cmdAnswer(ctx, 'allow') },
  reject: { op: 'permission.answer', args: '<chat> [--card ID]', pos: [1, 1], about: 'Reject the open permission card.', flags: { card: 'string' }, run: (ctx) => cmdAnswer(ctx, 'reject') },
  decide: { op: 'permission.answer', args: '<chat> --card ID --option ID', pos: [1, 1], about: 'Answer a permission card with any of its options.', flags: { card: 'string', option: 'string' }, run: (ctx) => cmdAnswer(ctx, 'decide') },
  mode: { op: 'chat.option', args: '<chat> [value] [--yes]', pos: [1, Infinity], about: 'Show or change the chat\'s mode.', run: (ctx) => cmdOption(ctx, 'mode') },
  model: { op: 'chat.option', args: '<chat> [value]', pos: [1, Infinity], about: 'Show or change the chat\'s model.', run: (ctx) => cmdOption(ctx, 'model') },
  effort: { op: 'chat.option', args: '<chat> [value]', pos: [1, Infinity], about: 'Show or change the chat\'s reasoning effort.', run: (ctx) => cmdOption(ctx, 'effort') },
  'auto-approve': { op: 'chat.autoApprove', args: '<chat> on|off [--yes]', pos: [2, 2], about: 'Turn automatic approval on or off.', run: cmdAutoApprove },
  project: { op: 'project.list', args: `${Object.keys(items.PROJECT).join('|')} ...`, about: 'Work-item projects: list them, or make one (project new --title T [--folder F] [--goal G] [--personal]).', flags: items.PROJECT_FLAGS, run: (ctx) => items.cmdProject(ctx, helpers()) },
  items: { op: 'project.overview', args: '[<project>] [--status S] [--item I] [--depth N]', pos: [0, 1], about: 'A work-item project\'s tree: outline numbers, titles, statuses, progress (the project of the current folder by default).', flags: { status: 'string', item: 'string', depth: 'int', project: 'string' }, run: (ctx) => items.cmdItems(ctx, helpers()) },
  item: { op: 'item.get', args: `${Object.keys(items.ITEM).join('|')} <item> ... [--project P]`, about: 'A work item: show it, add items, start or continue its agent, accept, reopen, answer its question, or drop it.', flags: items.ITEM_FLAGS, run: (ctx) => items.cmdItem(ctx, helpers()) },
  devices: { op: 'devices.list', args: '[--platform ios|android] [--booted] [--memory]', pos: [0, 0], about: 'Simulators and emulators: name, platform, runtime, state, and whether Faustian booted them.', flags: { platform: 'string', booted: 'bool', memory: 'bool' }, run: (ctx) => devices.cmdDevices(ctx, helpers()) },
  device: { op: 'device.boot', args: `${Object.keys(devices.SUBCOMMANDS).join('|')} <device> ...`, about: 'A simulator or emulator: boot it, shut it down, list its apps, take a screenshot (--output FILE), or open a link on it.', flags: { output: 'string' }, run: (ctx) => devices.cmdDevice(ctx, helpers()) },
  machines: { op: 'machines.list', args: '', pos: [0, 0], run: (ctx) => machines.cmdMachines(ctx, helpers()), local: true },
  machine: { args: `${Object.keys(machines.SUBCOMMANDS).join('|')} ...`, about: 'Pair other computers and say what they may do here (faustian machine with no more words lists how).', flags: { name: 'string', none: 'bool', see: 'bool', steer: 'bool', start: 'bool', 'any-folder': 'bool', agents: 'string', hours: 'int' }, run: (ctx) => machines.cmdMachine(ctx, helpers()), local: true },
  jobs: { op: 'jobs.list', args: '[--paused] [--needs-you]', pos: [0, 0], flags: { paused: 'bool', 'needs-you': 'bool' }, run: jobCommand('jobs') },
  job: { op: 'jobs.get', args: 'show|run|pause|resume|new|edit|rm <job> [--input T|-] [--wait] [--timeout S]', about: 'A job: show it, run it now (--wait for its outcome), pause or resume it, make one (new --name N --account A --folder F --prompt T [--cron C] [--tz Z], or a definition on standard input), edit its file, or delete it.', flags: { input: 'string', wait: 'bool', timeout: 'int', name: 'string', account: 'string', folder: 'string', prompt: 'string', cron: 'string', at: 'string', tz: 'string' }, run: jobCommand('job') },
  runs: { op: 'jobs.history', args: '[<job>] [--outcome O] [--limit N]', pos: [0, 1], about: 'The runs of every job, or of one, newest first.', flags: { outcome: 'string', limit: 'int' }, run: jobCommand('runs') },
  run: { op: 'runs.get', args: 'show|cancel|wait <run> [--timeout S]', about: 'A run: show its record and last items, cancel it, or wait for its outcome.', flags: { timeout: 'int' }, run: jobCommand('run') },
  open: { args: '[path]', pos: [0, 1], about: 'Start Faustian or bring it forward, on a folder.', run: cmdOpen, local: true },
  completion: { args: 'zsh|bash|fish', pos: [1, 1], about: 'Print a shell completion script.', run: cmdCompletion, local: true },
  help: { args: '[command]', pos: [0, 1], about: 'This help; with a command, its options.', run: cmdHelp, local: true },
};
/** Flags every command takes. */
const GLOBAL = { json: 'bool', launch: 'bool', 'launch-timeout': 'int', help: 'bool', yes: 'bool', color: 'bool', 'no-color': 'bool', machine: 'string' };

/** What each flag does, for `faustian help <command>`; a command's own words win (FLAG_HELP_OF). */
const FLAG_HELP = {
  json: 'print JSON for scripts: one document, or one object per line for follow and --wait',
  launch: 'start Faustian when it is not running (or FAUSTIAN_LAUNCH=1)',
  'launch-timeout': 'seconds to wait for Faustian to start (30)',
  help: 'this help',
  yes: 'confirm without asking (automatic modes, automatic approval, deleting)',
  color: 'colours even when not on a terminal',
  'no-color': 'no colours (or NO_COLOR)',
  machine: 'another computer linked to this one (-m, or FAUSTIAN_MACHINE)',
  waiting: 'only chats waiting for permission',
  tool: 'only chats of this agent (claude, codex, ...)',
  folder: 'a folder, by path or a known project\'s name',
  window: 'only the chats of this window (its id or label)',
  'all-machines': 'the chats of every linked computer too',
  last: 'how many of the latest items (at most 100)',
  until: 'idle: stop once the chat is idle',
  stdin: 'read the message from standard input',
  attach: 'add a file as an @path mention (repeatable)',
  queue: 'wait for the running turn to end instead of joining it',
  wait: 'wait for the reply, or the outcome, and print it',
  timeout: 'seconds to wait before giving up with exit code 124',
  'on-permission': 'when a permission card opens while waiting: fail (exit 6), ask, or wait',
  account: 'an account: its id, label, or tool/label (claude/work)',
  prompt: 'the first message',
  continue: 'an earlier chat\'s session id to continue',
  model: 'the model to start on: a value faustian model <chat> lists for the same tool',
  effort: 'the reasoning effort to start on',
  mode: 'the mode to start in (not one that acts without asking)',
  card: 'a permission card\'s id (faustian permissions)',
  option: 'an option\'s id of the card',
  always: 'allow always, not just once',
  days: '1, 7 or 30 days of spending (7)',
  status: 'only items with this status',
  item: 'an item: its id, outline number (1.2) or a unique start of its title',
  depth: 'levels below the item (10)',
  project: 'a work-item project: its id, title or folder (the current folder\'s by default)',
  platform: 'ios or android',
  booted: 'only booted devices',
  memory: 'also the memory each running device uses',
  output: 'copy the screenshot to this file',
  paused: 'only paused jobs',
  'needs-you': 'only jobs waiting for you',
  outcome: 'only runs with this outcome',
  limit: 'at most this many',
  input: 'text for the job\'s {input}, or - for standard input',
  name: 'a name',
  cron: 'a cron schedule',
  at: 'one time to run',
  tz: 'the schedule\'s time zone',
  title: 'the title',
  goal: 'the goal, in a few lines',
  base: 'the branch items start from (main)',
  personal: 'keep the files in ~/.faustian/projects, not in the repository',
  parent: 'the item to add under (the goal by default)',
  description: 'the description',
  criteria: 'an acceptance criterion (repeatable)',
  size: 'S, M or L',
  draft: 'add as drafts',
  comment: 'a comment (needed to reopen)',
  main: 'start in the main checkout instead of a worktree of its own',
  none: 'nothing', see: 'see the chats', steer: 'see and steer', start: 'see, steer and start agents',
  'any-folder': 'with --start: any folder, not only known projects',
  agents: 'on or off: whether its agents may reach here',
  hours: 'how long',
};
const FLAG_HELP_OF = { job: { name: 'the job\'s name', folder: 'the folder it runs in (here by default)' }, machine: { name: 'this computer\'s name' } };

function about(name) {
  const cmd = COMMANDS[name];
  const op = cmd.op && ops.byName[cmd.op];
  return cmd.about || (op ? op.description : '');
}

// ---------------------------------------------------------------- arguments

/** `argv` as positional arguments and flags, checked against the command's flags. */
function parse(argv, spec) {
  const flags = {};
  const rest = [];
  const all = { ...GLOBAL, ...(spec || {}) };
  for (let n = 0; n < argv.length; n++) {
    const a = argv[n];
    if (a === '--') { rest.push(...argv.slice(n + 1)); break; }
    if (a === '-h') { flags.help = true; continue; }
    if (a === '-m') { if (argv[n + 1] === undefined) { throw usageError('-m needs a computer'); } flags.machine = argv[++n]; continue; }
    if (a === '-o' && all.output) { if (argv[n + 1] === undefined) { throw usageError('-o needs a file'); } flags.output = argv[++n]; continue; }
    // `-` alone is standard input, and text may start with a dash ("- fix it"); a word like -x is an
    // unknown short option (a message that is one goes after --).
    if (/^-[A-Za-z]+$/.test(a)) { throw usageError(`unknown option ${a}${a.length > 2 ? `; did you mean -${a}?` : ''}`); }
    if (!a.startsWith('--')) { rest.push(a); continue; }
    const eq = a.indexOf('=');
    const name = a.slice(2, eq > 0 ? eq : undefined);
    const type = all[name];
    if (!type) { throw usageError(`unknown option --${name}`); }
    if (type === 'bool') {
      if (eq > 0) { throw usageError(`--${name} takes no value`); }
      flags[name] = true;
      continue;
    }
    let value = eq > 0 ? a.slice(eq + 1) : argv[++n];
    if (value === undefined) { throw usageError(`--${name} needs a value`); }
    if (type === 'int') {
      if (!/^\d+$/.test(value)) { throw usageError(`--${name} must be a whole number, not ${value === '' ? 'nothing' : value}`); }
      value = Number(value);
    }
    if (type === 'list') { (flags[name] = flags[name] || []).push(value); } else { flags[name] = value; }
  }
  return { flags, rest };
}

// ---------------------------------------------------------------- output

function makeContext(name, flags, rest) {
  const json = !!flags.json;
  const color = !json && !flags['no-color'] && (flags.color || (process.stdout.isTTY && !process.env.NO_COLOR));
  const c = render.painter(color);
  return {
    name,
    flags,
    rest,
    json,
    color,
    c,
    interactive: !!(process.stdin.isTTY && process.stderr.isTTY),
    // Another computer linked to this Faustian (docs/plans/multi-machine.md); this one when empty.
    machine: flags.machine || process.env.FAUSTIAN_MACHINE || '',
    out: (text) => process.stdout.write(text),
    line: (text = '') => process.stdout.write(text + '\n'),
    note: (text) => process.stderr.write(text + '\n'),
    emit: (doc) => process.stdout.write(JSON.stringify({ v: 1, ...doc }) + '\n'),
    client: null,
  };
}

/** Columns padded to the widest cell; the last column is left as it is. */
function table(rows) {
  if (!rows.length) { return ''; }
  const width = (s) => String(s).replace(/\x1b\[[0-9;]*m/g, '').length;
  const widths = rows[0].map((_, i) => Math.max(...rows.map((r) => width(r[i] || ''))));
  return rows.map((r) => r.map((cell, i) => (i === r.length - 1 ? String(cell || '') : String(cell || '') + ' '.repeat(widths[i] - width(cell || '') + 2))).join('').trimEnd()).join('\n') + '\n';
}

const display = (p) => platform.tildePath(p, os.homedir());
/** A folder with its links resolved (macOS's /tmp is /private/tmp); as it is when it cannot be. */
const real = (p) => { try { return fs.realpathSync(p); } catch { return p; } };
/** Whether a chat's folder is `folder` or inside it, through links too. */
const within = (child, folder) => platform.isInside(child, folder) || platform.isInside(real(child), real(folder));

// ---------------------------------------------------------------- the hub

/** A hub's refusal as the CLI's exit code and word. */
function fromHub(err, op) {
  if (err instanceof CliError) { return err; }
  if (err && err.code === 'NOT_RUNNING') { return new CliError(EXIT.notRunning, 'not-running', NOT_RUNNING); }
  if (err && err.code === 'TIMEOUT') { return new CliError(EXIT.timeout, 'timeout', err.message); }
  if (err && err.code === 'OFFLINE') { return new CliError(EXIT.offline, 'offline', err.message); }
  // Run inside an agent's chat that Faustian no longer has: its token names nobody now.
  if (err && err.code === 'NOT_CONNECTED') { return new CliError(EXIT.notAllowed, 'not-allowed', 'not allowed: this command runs in an agent\'s chat that Faustian no longer knows (FAUSTIAN_CHAT_TOKEN)'); }
  // A window answers in its own language; the command speaks English, and its codes depend on it.
  const msg = english(String((err && err.message) || err));
  if (/^unknown operation|^not built yet/.test(msg)) { return new CliError(EXIT.failed, 'not-available', `not available yet: this Faustian has no ${op} operation`); }
  if (/no Faustian window is open/.test(msg)) { return new CliError(EXIT.notRunning, 'not-running', NOT_RUNNING); }
  if (/^not allowed|needs the \S+ grant|refused|agents cannot|did not allow|not confirmed/i.test(msg)) { return new CliError(EXIT.notAllowed, 'not-allowed', msg); }
  if (/^no computer named|names \d+ computers/.test(msg)) { return new CliError(EXIT.notFound, 'no-machine', msg); }
  if (/names \d+ chats/.test(msg)) { return new CliError(EXIT.notFound, 'ambiguous', msg); }
  if (/names \d+ jobs/.test(msg)) { return new CliError(EXIT.notFound, 'ambiguous', msg); }
  if (/no job named|no such run|no such active run/.test(msg)) { return new CliError(EXIT.notFound, 'no-job', msg); }
  if (/^no project|^no item|names \d+ (items|projects)/.test(msg)) { return new CliError(EXIT.notFound, /names \d+/.test(msg) ? 'ambiguous' : /^no project/.test(msg) ? 'no-project' : 'no-item', msg); }
  if (/^no device|^no (iOS simulator|Android emulator)/.test(msg)) { return new CliError(EXIT.notFound, 'no-device', msg); }
  if (/^This account is gone|^no account/.test(msg)) { return new CliError(EXIT.notFound, 'no-account', msg); }
  if (/^This folder does not exist|^no folder/.test(msg)) { return new CliError(EXIT.notFound, 'no-folder', msg); }
  if (/^too many requests/.test(msg)) { return new CliError(EXIT.failed, 'busy', 'too many requests to Faustian at once; try again in a few seconds'); }
  if (/no chat named|no such|is closed|is gone|does not exist/i.test(msg)) { return new CliError(EXIT.notFound, 'no-chat', msg); }
  return new CliError(EXIT.failed, 'failed', msg);
}

/**
 * A window's message in English: the window speaks the editor's language (i18n.js), the command
 * English. A message that is one of the interface's strings in another language is given back in
 * English, with its names filled in; anything else is left as it is.
 */
let translations = null;
function english(msg) {
  if (!translations) {
    let tables;
    try { tables = require('../i18n').tables(); } catch { return msg; }
    const en = tables.en;
    const escape = (x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    translations = { known: new Set(Object.values(en)), list: [] };
    for (const [code, table] of Object.entries(tables)) {
      if (code === 'en') { continue; }
      for (const [key, text] of Object.entries(table)) {
        if (typeof text !== 'string' || text === en[key] || typeof en[key] !== 'string' || text.length < 8) { continue; }
        // `{0}`, `{1}`… hold names; the English string gets the same ones.
        const holes = [];
        const pattern = text.split(/(\{\d+\})/).map((part) => { const m = /^\{(\d+)\}$/.exec(part); if (m) { holes.push(Number(m[1])); return '(.+?)'; } return escape(part); }).join('');
        translations.list.push({ re: new RegExp(`^${pattern}$`), holes, en: en[key] });
      }
    }
  }
  if (translations.known.has(msg)) { return msg; }
  for (const { re, holes, en } of translations.list) {
    const m = re.exec(msg);
    if (!m) { continue; }
    let out = en;
    holes.forEach((hole, i) => { out = out.split(`{${hole}}`).join(m[i + 1]); });
    return out;
  }
  return msg;
}

/** Calls a Link operation; a refusal becomes a CliError. */
async function call(ctx, op, args = {}, options) {
  // --machine: to another computer, unless a chat key already names one (`<computer>:<window>:<chat>`).
  if (ctx.machine && ROUTABLE.has(op) && args.machine === undefined && args.chat === undefined) { args = { ...args, machine: ctx.machine }; }
  try { return await ctx.client.call(op, args, options); } catch (err) { throw fromHub(err, op); }
}

/** What cli/machines.js uses of this file. */
const helpers = () => ({ call, hubStatus, CliError, EXIT, usageError, table, askYesNo, whereRun, display, resolveAccount, ready, hubOnly: (ctx) => machines.hubOnly(ctx, helpers()), printItems });

/** What the hub says about itself, or null when nobody answers on the socket. */
async function hubStatus(ctx) {
  try { return await ctx.client.call('hub.status', {}, { timeout: 5000 }); } catch (err) {
    if (err.code === 'NOT_RUNNING') { return null; }
    // A hub from before hub.status: it runs, and the windows are found out by asking.
    if (/^unknown operation/.test(err.message)) { return { windows: [{ id: '', label: '', chats: 0 }], phone: false, old: true }; }
    throw fromHub(err, 'hub.status');
  }
}

/**
 * Where this command runs, for the hub: inside an agent's chat (Faustian sets FAUSTIAN_CHAT and
 * the chat's token for its agents), where it may do no more than that agent; otherwise it is the
 * user's own terminal.
 */
function whereRun() {
  const out = {};
  if (process.env.FAUSTIAN_CHAT_TOKEN) { out.token = process.env.FAUSTIAN_CHAT_TOKEN; }
  if (process.env.FAUSTIAN_CHAT) { out.chat = process.env.FAUSTIAN_CHAT; }
  return out;
}

/**
 * Connects, making sure a window is there to answer. When Faustian is not running: starts it with
 * --launch (or FAUSTIAN_LAUNCH=1), asks on a terminal, and otherwise ends with code 3.
 */
async function ready(ctx, folder) {
  ctx.client = link.connect({ name: 'faustian-cli', reconnect: false, timeout: 60000, ...whereRun() });
  const status = await hubStatus(ctx);
  if (status && status.windows.length) { return status; }
  let launch = !!ctx.flags.launch || process.env.FAUSTIAN_LAUNCH === '1';
  if (!launch && ctx.interactive) { launch = await askYesNo('Faustian is not running. Start it? [Y/n] ', true); }
  if (!launch) { throw new CliError(EXIT.notRunning, 'not-running', NOT_RUNNING); }
  return launchAndWait(ctx, folder);
}

/** How Faustian is started: the app by its bundle id on macOS, the launcher elsewhere. */
function launchCommand(folder) {
  const extra = folder ? [folder] : [];
  if (process.env.FAUSTIAN_LAUNCH_COMMAND) {
    if (process.platform === 'win32') { return [process.env.COMSPEC || 'cmd.exe', ['/d', '/s', '/c', `"${[process.env.FAUSTIAN_LAUNCH_COMMAND, ...extra.map((a) => platform.cmdArg(a))].join(' ')}"`], { windowsVerbatimArguments: true }]; }
    return ['/bin/sh', ['-c', `${process.env.FAUSTIAN_LAUNCH_COMMAND} "$@"`, 'sh', ...extra]];
  }
  if (process.platform === 'darwin') { return ['open', ['-b', 'dev.faustian.editor', ...extra]]; }
  if (process.env.FAUSTIAN_EDITOR) { return [process.env.FAUSTIAN_EDITOR, extra]; }
  return null;
}

/**
 * Starts the editor in the background. This CLI runs as the editor's Node; the editor must not.
 * `cmd[2]` carries extra spawn options (on Windows, the cmd.exe line is passed verbatim).
 */
function startEditor(cmd) {
  const env = { ...process.env };
  delete env.ELECTRON_RUN_AS_NODE;
  const child = spawn(cmd[0], cmd[1], { detached: true, stdio: 'ignore', env, ...(cmd[2] || {}) });
  child.on('error', () => {});
  child.unref();
}

async function launchAndWait(ctx, folder) {
  const cmd = launchCommand(folder);
  if (!cmd) { throw new CliError(EXIT.notRunning, 'not-running', 'Faustian is not running, and this command cannot start it here. Start it, then try again.'); }
  ctx.note('Starting Faustian…');
  startEditor(cmd);
  const until = Date.now() + (ctx.flags['launch-timeout'] || 30) * 1000;
  while (Date.now() < until) {
    await new Promise((r) => setTimeout(r, 400));
    const status = await hubStatus(ctx);
    if (status && status.windows.length) { return status; }
  }
  throw new CliError(EXIT.notRunning, 'not-running', 'Faustian did not start in time.');
}

// ---------------------------------------------------------------- names

/**
 * A chat by what a person types: its key (window:chat), its nickname (case-insensitive), the last
 * word of its nickname (as agents address each other), or a unique start of its key or chat id.
 */
function resolveChat(list, handle) {
  const text = String(handle || '').trim();
  const lower = text.toLowerCase();
  if (!text) { throw usageError('which chat? Give its nickname or key'); }
  const tries = [
    (x) => x.key === text,
    (x) => x.nickname.toLowerCase() === lower,
    (x) => x.nickname.split(/\s+/).pop().toLowerCase() === lower,
    (x) => x.key.startsWith(text) || x.key.split(':')[1].startsWith(text),
  ];
  for (const test of tries) {
    const hits = list.filter(test);
    if (hits.length === 1) { return hits[0]; }
    if (hits.length > 1) { throw new CliError(EXIT.notFound, 'ambiguous', `${text} names ${hits.length} chats: ${hits.map((x) => `${x.nickname} (${x.key})`).join(', ')}`); }
  }
  throw new CliError(EXIT.notFound, 'no-chat', `no chat named ${text}`);
}

async function chatArg(ctx) {
  const handle = String(ctx.rest[0] || '').trim();
  // `desktop:Temel`: a chat of another computer (a window id, eight hex digits, is this one's).
  const prefixed = /^([^:]+):(.+)$/.exec(handle);
  if (prefixed && !/^[0-9a-f]{8}$/.test(prefixed[1])) { return theirChat(ctx, prefixed[1], prefixed[2]); }
  if (ctx.machine && !/^(this|local|here)$/i.test(ctx.machine)) { return theirChat(ctx, ctx.machine, handle); }
  const list = await call(ctx, 'chats.list');
  try { return resolveChat(list, handle); } catch (err) {
    // A nickname no chat here has: maybe one other computer has it.
    if (err.word !== 'no-chat') { throw err; }
    const all = await call(ctx, 'chats.list', { machine: '*' }).catch(() => []);
    const there = all.filter((x) => x.machine);
    if (!there.length) { throw err; }
    return resolveChat(there, handle);
  }
}

/** A chat of another computer, by its handle there; its key here is `<computer id>:<their key>`. */
async function theirChat(ctx, computer, handle) {
  let list;
  try { list = await call(ctx, 'chats.list', { machine: computer }); } catch (err) {
    // Offline: with --queue the message waits in the outbox, for the chat its hub last saw.
    if (err.word === 'offline' && ctx.name === 'send') {
      if (ctx.flags.queue) { return { key: `${computer}:${handle}`, nickname: handle, offline: true }; }
      throw new CliError(EXIT.offline, 'offline', `${err.message}; pass --queue to send it when it is back`);
    }
    throw err;
  }
  const bare = list.map((x) => ({ ...x, key: x.key.slice(x.key.indexOf(':') + 1), full: x.key }));
  const hit = resolveChat(bare, handle);
  return { ...hit, key: hit.full };
}

/** An account by id, label, or tool/label (`claude/work`). */
function resolveAccount(list, handle) {
  const lower = String(handle || '').toLowerCase();
  const tool = (a) => String(a.toolName || a.tool || '').toLowerCase();
  const tries = [
    (a) => a.id === handle,
    (a) => String(a.label).toLowerCase() === lower,
    (a) => { const [t, l] = lower.split('/'); return l !== undefined && String(a.label).toLowerCase() === l && (tool(a) === t || tool(a).split(/\s+/)[0] === t || String(a.id).toLowerCase().startsWith(t)); },
  ];
  for (const test of tries) {
    const hits = list.filter(test);
    if (hits.length === 1) { return hits[0]; }
    if (hits.length > 1) { throw new CliError(EXIT.notFound, 'ambiguous', `${handle} names ${hits.length} accounts: ${hits.map((a) => `${a.toolName}/${a.label} (${a.id})`).join(', ')}`); }
  }
  throw new CliError(EXIT.notFound, 'no-account', `no account named ${handle}; see faustian accounts`);
}

/** A folder by path (relative to here), `.`, or a known project's name. */
async function resolveFolder(ctx, given) {
  if (!given) { return process.cwd(); }
  const full = path.resolve(platform.expandHome(given, os.homedir()));
  try { if (fs.statSync(full).isDirectory()) { return full; } } catch { /* not a path: maybe a project's name */ }
  const projects = await call(ctx, 'projects.list');
  const hits = projects.filter((p) => p.name.toLowerCase() === given.toLowerCase());
  if (hits.length === 1) { return hits[0].path; }
  if (hits.length > 1) { throw new CliError(EXIT.notFound, 'ambiguous', `${given} names ${hits.length} projects: ${hits.map((p) => p.display || p.path).join(', ')}`); }
  throw new CliError(EXIT.notFound, 'no-folder', `no folder or project named ${given}`);
}

/** A folder on another computer: a known project's name there, or a path as it is. */
async function theirFolder(ctx, given) {
  if (!given) { return undefined; }
  const projects = await call(ctx, 'projects.list').catch(() => []);
  const hit = projects.filter((p) => String(p.name).toLowerCase() === given.toLowerCase());
  return hit.length === 1 ? hit[0].path : given;
}

// ---------------------------------------------------------------- questions on a terminal

function ask(question) {
  return new Promise((resolve) => {
    const rl = readline.createInterface({ input: process.stdin, output: process.stderr });
    rl.question(question, (answer) => { rl.close(); resolve(answer); });
    rl.on('close', () => resolve(''));
  });
}

async function askYesNo(question, yes) {
  const a = (await ask(question)).trim().toLowerCase();
  return a ? a.startsWith('y') || a.startsWith('e') : yes;
}

/**
 * The confirmation before an agent may act without asking. On a terminal the chat's nickname must
 * be typed; a script must pass --yes (the editor also asks then, when it supports it).
 */
async function confirmAutomatic(ctx, chat, what) {
  if (ctx.interactive && !ctx.flags.yes) {
    ctx.note(`${chat.nickname} ${what}.`);
    const typed = (await ask(`Type the chat's nickname (${chat.nickname}) to confirm: `)).trim();
    if (typed.toLowerCase() !== chat.nickname.toLowerCase()) { throw new CliError(EXIT.notAllowed, 'needs-confirmation', 'Not confirmed; nothing changed.'); }
    return 'typed';
  }
  if (!ctx.flags.yes) { throw new CliError(EXIT.notAllowed, 'needs-confirmation', `${chat.nickname} ${what}. Pass --yes to confirm.`); }
  return 'yes';
}

// ---------------------------------------------------------------- reading

async function cmdStatus(ctx) {
  ctx.client = link.connect({ name: 'faustian-cli', reconnect: false, timeout: 10000, ...whereRun() });
  const status = await hubStatus(ctx);
  if (!status || !status.windows.length) {
    if (ctx.json) { ctx.emit({ running: false }); } else { ctx.line('Faustian is not running.'); }
    return EXIT.notRunning;
  }
  const chats = await call(ctx, 'chats.list');
  const count = (s) => chats.filter((x) => x.state === s).length;
  if (ctx.json) {
    ctx.emit({ running: true, protocol: status.protocol || 0, phone: !!status.phone, windows: status.windows, chats: { total: chats.length, working: count('running'), waiting: count('permission'), idle: count('idle') } });
    return EXIT.ok;
  }
  const { c } = ctx;
  const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
  ctx.line(`Faustian is running: ${plural(status.windows.length, 'window', 'windows')}, ${plural(chats.length, 'chat', 'chats')} (${count('running')} working, ${count('permission')} waiting for permission).`);
  ctx.line(`Phone access is ${status.phone ? c.green('on') : 'off'}.`);
  if (!status.old) { ctx.out(table(status.windows.map((w) => ['  ' + (w.label || w.id), c.dim(plural(w.chats, 'chat', 'chats'))]))); }
  return EXIT.ok;
}

async function cmdChats(ctx) {
  await ready(ctx);
  const { flags, c } = ctx;
  let list = await call(ctx, 'chats.list', flags['all-machines'] ? { machine: '*' } : {});
  if (flags.waiting) { list = list.filter((x) => x.state === 'permission'); }
  if (flags.tool) { const t = flags.tool.toLowerCase(); list = list.filter((x) => String(x.tool).toLowerCase() === t || String(x.toolName).toLowerCase().includes(t)); }
  if (flags.folder) { const f = path.resolve(platform.expandHome(flags.folder, os.homedir())); list = list.filter((x) => within(x.folder, f)); }
  if (flags.window) { const w = flags.window.toLowerCase(); list = list.filter((x) => x.window === flags.window || String(x.windowLabel).toLowerCase() === w); }
  if (ctx.json) { ctx.emit({ chats: list }); return EXIT.ok; }
  if (!list.length) { ctx.note('No open chats.'); return EXIT.ok; }
  // With other computers' chats, a COMPUTER column first (this computer's rows say "this").
  const where = list.some((x) => x.machine) ? (x) => [x.machine ? x.machine.name : 'this'] : () => [];
  ctx.out(table([
    [...where({ machine: { name: 'COMPUTER' } }), 'CHAT', 'AGENT', 'STATE', 'PROJECT', 'TITLE'].map((h) => c.dim(h)),
    // The owner's marks (chatflags.js): ★ followed, ! important.
    ...list.map((x) => [...where(x), c.bold(x.nickname) + (x.starred ? c.yellow(' ★') : '') + (x.important ? c.red(' !') : ''), `${x.toolName}/${x.account}`, render.state(x.state, c) + (x.autoApprove ? c.yellow(' auto') : ''), x.project || (x.machine ? x.folder : display(x.folder)), x.title || '']),
  ]));
  return EXIT.ok;
}

/** A page of items as text, with the agent's nickname on its answers. */
function printItems(ctx, items, nickname) {
  for (const i of items) { ctx.line(render.item(i, { color: ctx.color, nickname })); }
}

async function cmdShow(ctx) {
  await ready(ctx);
  const chat = await chatArg(ctx);
  const page = await call(ctx, 'chat.read', { chat: chat.key, limit: Math.min(ctx.flags.last || 20, 100), maxChars: 4000 });
  if (ctx.json) { ctx.emit({ chat: chat.key, nickname: chat.nickname, state: page.state, total: page.total, nextBefore: page.nextBefore, items: page.items, permission: page.permission || null }); return EXIT.ok; }
  if (page.nextBefore) { ctx.line(ctx.c.dim(`(${page.nextBefore} earlier items; --last N shows more)`)); }
  printItems(ctx, page.items, chat.nickname);
  ctx.line(ctx.c.dim(`[${render.state(page.state)}]`));
  return EXIT.ok;
}

async function cmdAccounts(ctx) {
  await ready(ctx);
  const list = await call(ctx, 'accounts.list');
  if (ctx.json) { ctx.emit({ accounts: list }); return EXIT.ok; }
  if (!list.length) { ctx.note('No accounts yet. Add one in Faustian\'s Accounts panel.'); return EXIT.ok; }
  const { c } = ctx;
  ctx.out(table([['ID', 'AGENT', 'LABEL', 'GROUP', 'SIGNED IN', 'PLAN', 'USAGE'].map((h) => c.dim(h)), ...list.map((a) => [
    a.id, a.toolName, c.bold(a.label), a.group || '', a.signedIn === false ? c.red('no') : 'yes', a.plan || '', limits(a.usage, c),
  ])]));
  return EXIT.ok;
}

/** An account's usage limits in one cell: "5 hours 42% · week 7%". */
function limits(usage, c) {
  return (usage || []).map((u) => { const p = `${Math.round(u.percent)}%`; return `${u.name} ${u.percent >= 90 ? c.red(p) : u.percent >= 70 ? c.yellow(p) : p}`; }).join(' · ');
}

const resets = (at) => {
  if (!at) { return ''; }
  const left = at - Date.now();
  if (left <= 0) { return 'now'; }
  const minutes = Math.max(1, Math.round(left / 60000));
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return h >= 48 ? `in ${Math.round(h / 24)} days` : h ? `in ${h} h${m ? ` ${m} min` : ''}` : `in ${m} min`;
};

/**
 * `faustian usage`: each account's limits (from the windows, which read them) and what it spent per
 * day (from the hub's token log, which needs no window). With Faustian closed, only the spending.
 */
async function cmdUsage(ctx) {
  const days = ctx.flags.days === undefined ? 7 : ctx.flags.days;
  if (![1, 7, 30].includes(days)) { throw usageError('--days takes 1, 7 or 30'); }
  await machines.hubOnly(ctx, helpers());
  let accounts = null;
  try { accounts = await call(ctx, 'accounts.list'); } catch (err) { if (err.word !== 'not-running') { throw err; } }
  let history = await call(ctx, 'usage.history', { days });
  if (ctx.flags.account) {
    const a = resolveAccount(accounts || history.accounts.map((x) => ({ id: x.id, label: x.name, toolName: x.tool })), ctx.flags.account);
    accounts = accounts ? accounts.filter((x) => x.id === a.id) : null;
    const only = (rows) => rows.filter((r) => r.account === a.id);
    history = { ...history, accounts: history.accounts.filter((x) => x.id === a.id), days: history.days.map((d) => ({ ...d, accounts: only(d.accounts) })) };
    const sum = (k) => history.days.reduce((n, d) => n + d.accounts.reduce((m, r) => m + r[k], 0), 0);
    history.total = { cost: Math.round(sum('cost') * 100) / 100, tokens: sum('tokens'), turns: sum('turns') };
  }
  if (ctx.json) { ctx.emit({ days, limits: accounts !== null, accounts: accounts || [], history }); return EXIT.ok; }
  const { c } = ctx;
  if (accounts === null) { ctx.note('Faustian is not open: limits are shown while it runs. Spending:'); }
  else if (accounts.length) {
    ctx.out(table([['ACCOUNT', 'PLAN', 'LIMIT', 'USED', 'RESETS'].map((h) => c.dim(h)), ...accounts.flatMap((a) => {
      const name = `${a.toolName}/${a.label}${a.signedIn === false ? c.red(' (signed out)') : ''}`;
      if (!(a.usage || []).length) { return [[c.bold(name), a.plan || '', c.dim('not reported'), '', '']]; }
      return a.usage.map((u, i) => [i ? '' : c.bold(name), i ? '' : a.plan || '', u.name, limits([{ ...u, name: '' }], c).trim(), resets(u.resetsAt)]);
    })]));
    ctx.line();
  }
  const names = new Map(history.accounts.map((x) => [x.id, x.name]));
  const per = new Map();
  for (const d of history.days) { for (const r of d.accounts) { const t = per.get(r.account) || { turns: 0, tokens: 0, cost: 0 }; t.turns += r.turns; t.tokens += r.tokens; t.cost += r.cost; per.set(r.account, t); } }
  const span = days === 1 ? 'today' : `the last ${days} days`;
  if (!per.size) { ctx.line(`Nothing spent ${span}.`); return EXIT.ok; }
  const money = (v) => (v ? `$${v.toFixed(2)}` : '');
  ctx.line(c.dim(`Spent ${span}:`));
  ctx.out(table([['ACCOUNT', 'TURNS', 'TOKENS', 'COST'].map((h) => c.dim(h)), ...[...per].map(([id, t]) => [names.get(id) || id, String(t.turns), t.tokens.toLocaleString('en-US'), money(t.cost)]), [c.bold('total'), String(history.total.turns), history.total.tokens.toLocaleString('en-US'), money(history.total.cost)]]));
  return EXIT.ok;
}

async function cmdProjects(ctx) {
  await ready(ctx);
  const list = await call(ctx, 'projects.list');
  if (ctx.json) { ctx.emit({ projects: list }); return EXIT.ok; }
  if (!list.length) { ctx.note('No known projects yet: open a folder in Faustian, or start an agent in one.'); return EXIT.ok; }
  ctx.out(table(list.map((p) => [ctx.c.bold(p.name), p.display || display(p.path), p.open ? ctx.c.green('open') : ''])));
  return EXIT.ok;
}

async function cmdPermissions(ctx) {
  await ready(ctx);
  const list = ctx.rest[0] ? null : await call(ctx, 'chats.list');
  const chats = ctx.rest[0] ? [await chatArg(ctx)] : list.filter((x) => x.state === 'permission').sort((a, b) => (a.lastActivity || 0) - (b.lastActivity || 0));
  const cards = [];
  for (const chat of chats) {
    const page = await call(ctx, 'chat.read', { chat: chat.key, limit: 1 });
    if (page.permission) { cards.push({ chat: chat.key, nickname: chat.nickname, ...page.permission }); }
  }
  if (ctx.json) { ctx.emit({ permissions: cards }); return EXIT.ok; }
  if (!cards.length) { ctx.note('No permission card is waiting.'); return EXIT.ok; }
  for (const card of cards) { ctx.line(`${ctx.c.bold(card.nickname + ':')} ${render.item({ kind: 'permission', ...card }, { color: ctx.color })}`); }
  return EXIT.ok;
}

// ---------------------------------------------------------------- following

/** Where an item's text really ends: a cut text says how much was left out. */
function textOf(text) {
  const s = String(text || '');
  const m = /… \[(\d+) more characters\]$/.exec(s);
  return m ? { shown: s.slice(0, m.index), length: m.index + Number(m[1]) } : { shown: s, length: s.length };
}

/**
 * Prints a followed chat: each item once, then only what changed (an answer's new text, a tool's
 * new status, a card's decision). Items are known by their position, so an item a page and an
 * event both carry is printed once.
 */
class Printer {
  /** `from`: the first position shown; what came before it is history nobody asked for. */
  constructor(ctx, chat, from = 0) {
    this.ctx = ctx;
    this.chat = chat;
    this.from = from;
    this.seen = new Map();
    this.open = null; // the item whose text the output ends with, still streaming
    this.state = null;
  }

  /** Ends a streaming answer's line, so what follows starts on its own. */
  close() { if (this.open !== null) { this.ctx.out('\n'); this.open = null; } }

  line(text) { this.close(); this.ctx.line(text); }

  apply(items) {
    const { ctx } = this;
    for (const i of items) {
      if (i.at < this.from) { continue; }
      const prev = this.seen.get(i.at);
      const sig = JSON.stringify(i);
      if (prev && prev.sig === sig) { continue; }
      if (ctx.json) {
        this.seen.set(i.at, { sig });
        ctx.emit({ event: 'item', chat: this.chat.key, item: i });
        if (i.kind === 'permission' && !i.decision && !(prev && prev.card)) { this.seen.get(i.at).card = true; ctx.emit({ event: 'permission', chat: this.chat.key, permission: i }); }
        continue;
      }
      if (i.kind === 'agent' || i.kind === 'thought') {
        // An answer streams: its head and text first, then only the text added since.
        const t = textOf(i.text);
        const paint = (x) => (i.kind === 'thought' ? ctx.c.dim(x) : x);
        if (!prev) {
          this.close();
          ctx.out((i.kind === 'agent' ? `${ctx.c.bold(this.chat.nickname + ':')} ` : ctx.c.dim('(thinking) ')) + paint(t.shown));
          this.open = i.at;
        } else if (t.shown.length > prev.shown) {
          if (this.open !== i.at) { this.close(); ctx.out(ctx.c.dim('… ')); }
          ctx.out(paint(t.shown.slice(prev.shown)));
          this.open = i.at;
        }
        const cut = t.shown.length < t.length;
        if (cut && !(prev && prev.cut)) { this.line(ctx.c.dim(`[${t.length - t.shown.length} more characters]`)); }
        this.seen.set(i.at, { sig, shown: Math.max(t.shown.length, prev ? prev.shown : 0), cut: cut || !!(prev && prev.cut) });
        continue;
      }
      if (!prev || i.kind !== 'user') { this.line(render.item(i, { color: ctx.color, nickname: this.chat.nickname })); }
      this.seen.set(i.at, { sig });
    }
  }

  setState(state) {
    if (!state || state === this.state) { return; }
    this.state = state;
    if (this.ctx.json) { this.ctx.emit({ event: 'state', chat: this.chat.key, state }); } else { this.line(this.ctx.c.dim(`[${render.state(state)}]`)); }
  }

  /** A round of changes: a turn starting is told before its items, one ending after them. */
  round(items, state) {
    const busy = state === 'running' || state === 'permission';
    if (busy) { this.setState(state); }
    this.apply(items);
    if (!busy) { this.setState(state); }
  }

  end() { this.close(); }
}

/** Follows a chat: events for it go to `fn`, those that came before `fn` was set first. */
async function subscribe(ctx, chat) {
  const queue = [];
  let handler = null;
  const listener = (m) => { if (m.chat !== chat.key) { return; } if (handler) { handler(m); } else { queue.push(m); } };
  ctx.client.on('event', listener);
  await call(ctx, 'chat.follow', { chat: chat.key });
  return {
    start(fn) { handler = fn; for (const m of queue.splice(0)) { fn(m); } },
    stop() { ctx.client.off('event', listener); },
  };
}

async function cmdFollow(ctx) {
  if (ctx.flags.until && ctx.flags.until !== 'idle') { throw usageError('--until takes idle'); }
  await ready(ctx);
  const chat = await chatArg(ctx);
  const sub = await subscribe(ctx, chat);
  // Followed first, read second: nothing that happens in between is lost, and what both carry is printed once.
  const page = await call(ctx, 'chat.read', { chat: chat.key, limit: Math.min(ctx.flags.last || 10, 100), maxChars: 20000 });
  const printer = new Printer(ctx, chat, page.items.length ? page.items[0].at : page.total);
  printer.apply(page.items);
  printer.setState(page.state);
  return new Promise((resolve) => {
    let done = false;
    const onDisconnect = () => { if (!ctx.json) { printer.end(); ctx.note('Faustian closed.'); } finish(EXIT.notRunning, 'disconnected'); };
    const finish = (code, reason) => {
      if (done) { return; }
      done = true;
      printer.end();
      if (ctx.json) { ctx.emit({ event: 'end', chat: chat.key, reason }); }
      sub.stop();
      ctx.client.off('disconnect', onDisconnect);
      resolve(code);
    };
    if (ctx.flags.until === 'idle' && page.state === 'idle') { finish(EXIT.ok, 'idle'); return; }
    process.once('SIGINT', () => finish(EXIT.ok, 'interrupted'));
    ctx.client.on('disconnect', onDisconnect);
    sub.start((m) => {
      if (m.event === 'chat.gone') { if (!ctx.json) { printer.end(); ctx.note(`${chat.nickname} was closed.`); } finish(EXIT.ok, 'gone'); return; }
      if (m.event !== 'chat.update') { return; }
      printer.round(m.items || [], m.state);
      if (ctx.flags.until === 'idle' && m.state === 'idle') { finish(EXIT.ok, 'idle'); }
    });
  });
}

// ---------------------------------------------------------------- steering

/** The open permission card of a chat: the one given by --card, or the oldest still open. */
async function openCard(ctx, chat) {
  const page = await call(ctx, 'chat.read', { chat: chat.key, limit: 100, maxChars: 500 });
  const open = page.items.filter((i) => i.kind === 'permission' && !i.decision);
  if (ctx.flags.card) {
    const card = open.find((i) => i.id === ctx.flags.card) || (page.permission && page.permission.id === ctx.flags.card ? page.permission : null);
    if (!card) { throw new CliError(EXIT.notFound, 'no-card', `${chat.nickname} has no open card ${ctx.flags.card}`); }
    return card;
  }
  const card = open[0] || page.permission;
  if (!card) { throw new CliError(EXIT.notFound, 'no-card', `${chat.nickname} has no open permission card`); }
  return card;
}

/** The option of a card for allow (once or always) and reject, by the kinds agents give them. */
function pickOption(card, how, always) {
  const opts = card.options || [];
  const want = how === 'reject' ? ['reject_once', 'reject_always'] : always ? ['allow_always'] : ['allow_once', 'allow_always'];
  for (const kind of want) { const o = opts.find((x) => x.kind === kind); if (o) { return o; } }
  return opts.find((x) => String(x.kind || '').startsWith(how === 'reject' ? 'reject' : 'allow')) || null;
}

async function cmdAnswer(ctx, how) {
  if (how === 'decide' && (!ctx.flags.card || !ctx.flags.option)) { throw usageError('decide needs --card and --option'); }
  await ready(ctx);
  const chat = await chatArg(ctx);
  const card = await openCard(ctx, chat);
  const option = how === 'decide' ? (card.options || []).find((o) => o.id === ctx.flags.option) : pickOption(card, how, ctx.flags.always);
  if (!option) { throw new CliError(EXIT.notFound, 'no-option', how === 'decide' ? `card ${card.id} has no option ${ctx.flags.option}` : `card ${card.id} has no ${how} option; use faustian decide`); }
  const result = await call(ctx, 'permission.answer', { chat: chat.key, item: card.id, option: option.id });
  if (ctx.json) { ctx.emit({ chat: chat.key, card: card.id, option: option.id, result: result === undefined ? null : result }); return EXIT.ok; }
  ctx.line(`${chat.nickname}: ${card.title} · ${option.label}`);
  return EXIT.ok;
}

/** `faustian chat star|unstar|flag|unflag <chat>`: sets or clears a chat's mark (chatflags.js). */
async function chatMark(ctx) {
  const word = String(ctx.rest[0] || '').toLowerCase();
  const mark = Object.prototype.hasOwnProperty.call(CHAT_MARKS, word) ? CHAT_MARKS[word] : null;
  if (!mark) { throw usageError(`chat takes ${Object.keys(CHAT_MARKS).join(', ')}, not ${JSON.stringify(ctx.rest[0])}: faustian chat ${Object.keys(CHAT_MARKS).join('|')} <chat>`); }
  await ready(ctx);
  ctx.rest = ctx.rest.slice(1);
  const chat = await chatArg(ctx);
  const result = await call(ctx, 'chat.flag', { chat: chat.key, flag: mark.flag, on: mark.on });
  if (ctx.json) { ctx.emit({ chat: chat.key, flag: mark.flag, on: mark.on, result: result === undefined ? null : result }); return EXIT.ok; }
  const said = { star: 'Following', unstar: 'No longer following', flag: 'Flagged important:', unflag: 'No longer flagged important:' }[word];
  ctx.line(`${said} ${chat.nickname}.`);
  return EXIT.ok;
}

async function cmdStop(ctx) {
  await ready(ctx);
  const chat = await chatArg(ctx);
  const result = await call(ctx, 'chat.stop', { chat: chat.key });
  if (ctx.json) { ctx.emit({ chat: chat.key, result: result === undefined ? null : result }); return EXIT.ok; }
  ctx.line(`Stopped ${chat.nickname}.`);
  return EXIT.ok;
}

/** `faustian close` and `faustian reveal`: one chat's tab, closed or brought forward. */
async function cmdTab(ctx, what) {
  await ready(ctx);
  const chat = await chatArg(ctx);
  const result = await call(ctx, `chat.${what}`, { chat: chat.key });
  if (ctx.json) { ctx.emit({ chat: chat.key, nickname: chat.nickname, ...(what === 'close' ? { closed: true, sessionId: (result && result.sessionId) || chat.sessionId || '' } : { revealed: true }) }); return EXIT.ok; }
  if (what === 'reveal') { ctx.line(`${chat.nickname} is in front.`); return EXIT.ok; }
  const session = (result && result.sessionId) || '';
  ctx.line(`Closed ${chat.nickname}.${session ? ` Continue it with: faustian start --account ${chat.account ? JSON.stringify(`${chat.tool}/${chat.account}`) : 'A'} --continue ${session}` : ''}`);
  return EXIT.ok;
}

/** The message text: the arguments after the chat, or standard input with `-` or --stdin. */
async function messageText(ctx) {
  const words = ctx.rest.slice(1);
  let text = '';
  if (ctx.flags.stdin || (words.length === 1 && words[0] === '-')) {
    text = await new Promise((resolve) => { let s = ''; process.stdin.setEncoding('utf8'); process.stdin.on('data', (d) => { s += d; }); process.stdin.on('end', () => resolve(s)); });
  } else {
    text = words.join(' ');
  }
  // Files go in as @path mentions, as a file dropped on the chat does.
  for (const file of ctx.flags.attach || []) {
    const full = path.resolve(file);
    if (!fs.existsSync(full)) { throw new CliError(EXIT.notFound, 'no-file', `no such file: ${file}`); }
    text += `${text && !/\s$/.test(text) ? ' ' : ''}@${full}`;
  }
  if (!text.trim()) { throw usageError('what should be sent? Give the text, or - to read it from standard input'); }
  return text;
}

function onPermissionMode(ctx) {
  const mode = ctx.flags['on-permission'] || (ctx.interactive ? 'ask' : 'fail');
  if (!['fail', 'ask', 'wait'].includes(mode)) { throw usageError('--on-permission takes fail, ask or wait'); }
  return mode;
}

async function cmdSend(ctx) {
  const onPermission = ctx.flags.wait ? onPermissionMode(ctx) : null;
  await ready(ctx);
  const chat = await chatArg(ctx);
  const text = await messageText(ctx);
  // Following starts before the message goes, so the turn it starts cannot be missed.
  const watch = ctx.flags.wait && !chat.offline ? await startWatch(ctx, chat) : null;
  // --queue also keeps it in the outbox while another computer (`<computer id>:…`) is offline.
  const remote = /^m[a-z0-9]{10}:/.test(chat.key) || chat.offline;
  const sent = await call(ctx, 'chat.send', { chat: chat.key, text, ...(ctx.flags.queue ? { queue: true, ...(remote ? { outbox: true } : {}) } : {}) });
  const how = (sent && (sent.status || sent.state)) || 'sent';
  if (sent && sent.status === 'outbox') { return outboxWait(ctx, chat, sent, watch); }
  if (!ctx.flags.wait) {
    if (ctx.json) { ctx.emit({ chat: chat.key, ...(sent && typeof sent === 'object' ? sent : {}) }); } else { ctx.note(`Sent to ${chat.nickname} (${how}).`); }
    return EXIT.ok;
  }
  if (ctx.json) { ctx.emit({ event: 'sent', chat: chat.key, ...(sent && typeof sent === 'object' ? sent : {}) }); } else { ctx.note(`Sent to ${chat.nickname} (${how}); waiting for the reply…`); }
  return finishWait(ctx, chat, watch, { messageId: sent && sent.messageId, onPermission });
}

async function cmdStart(ctx) {
  const onPermission = ctx.flags.wait ? onPermissionMode(ctx) : null;
  if (!ctx.flags.account) { throw usageError('start needs --account (see faustian accounts)'); }
  if (ctx.flags.wait && !ctx.flags.prompt) { throw usageError('--wait needs --prompt: a new agent has nothing to answer yet'); }
  const there = ctx.machine && !/^(this|local|here)$/i.test(ctx.machine);
  const folderGiven = !there && ctx.flags.folder && fs.existsSync(path.resolve(ctx.flags.folder)) ? path.resolve(ctx.flags.folder) : undefined;
  await ready(ctx, folderGiven);
  const account = resolveAccount(await call(ctx, 'accounts.list'), ctx.flags.account);
  // On another computer the folder is one of its paths or known projects, never this one's.
  const folder = there ? await theirFolder(ctx, ctx.flags.folder) : await resolveFolder(ctx, ctx.flags.folder);
  const args = { account: account.id, ...(folder ? { folder } : {}) };
  if (ctx.flags.prompt) { args.prompt = ctx.flags.prompt; }
  if (ctx.flags.continue) { args.sessionId = ctx.flags.continue; }
  // Set before the first message goes; a value the tool does not offer is refused with the valid ones.
  for (const k of ['model', 'effort', 'mode']) { if (ctx.flags[k]) { args[k] = ctx.flags[k]; } }
  const started = await call(ctx, 'agent.start', args, { timeout: args.model || args.effort || args.mode ? 210000 : 120000 });
  const key = started.key || (String(started.chat || '').includes(':') ? started.chat : '');
  const chat = { key, nickname: started.nickname || key };
  if (!ctx.flags.wait || !key) {
    if (ctx.json) { ctx.emit({ ...started, key, account: account.id, folder }); } else { ctx.line(`Started ${chat.nickname}${key ? ` (${key})` : ''} with ${account.toolName}/${account.label}${folder ? ` in ${there ? folder : display(folder)}` : ''}${there ? ` on ${ctx.machine}` : ''}.`); }
    return EXIT.ok;
  }
  if (ctx.json) { ctx.emit({ event: 'started', ...started, key, account: account.id, folder }); } else { ctx.note(`Started ${chat.nickname} (${key}); waiting for the reply…`); }
  const watch = await startWatch(ctx, chat, { fromStart: true });
  return finishWait(ctx, chat, watch, { messageId: started.messageId, onPermission });
}

// ---------------------------------------------------------------- waiting for a reply

/** A message kept in the outbox for an offline computer; with --wait, its reply when it comes. */
async function outboxWait(ctx, chat, sent, watch) {
  if (watch) { watch.sub.stop(); }
  if (ctx.json) { ctx.emit({ event: 'outbox', chat: sent.chat || chat.key, messageId: sent.messageId, outbox: sent.outbox, note: sent.note }); } else { ctx.note(sent.note || 'Kept in the outbox until the other computer is back.'); }
  if (!ctx.flags.wait) { return EXIT.ok; }
  const until = ctx.flags.timeout ? Date.now() + ctx.flags.timeout * 1000 : Infinity;
  for (;;) {
    const left = Math.ceil((until - Date.now()) / 1000);
    if (left <= 0) { throw new CliError(EXIT.timeout, 'timeout', `no reply from ${chat.nickname} in ${ctx.flags.timeout} s`, { messageId: sent.messageId }); }
    const r = await call(ctx, 'reply.wait', { messageId: sent.messageId, timeoutSeconds: Math.min(600, left) }, { timeout: (Math.min(600, left) + 30) * 1000 });
    if (r.status === 'pending') { continue; }
    if (r.status !== 'replied') { throw new CliError(EXIT.failed, r.status || 'failed', r.note || `not sent: ${r.status}`); }
    if (ctx.json) { ctx.emit({ event: 'end', chat: sent.chat || chat.key, reply: r.reply, state: r.state }); } else { ctx.line(r.reply); }
    return EXIT.ok;
  }
}

/** Starts following a chat for --wait, and notes where the chat stood. */
async function startWatch(ctx, chat, { fromStart } = {}) {
  const sub = await subscribe(ctx, chat);
  const page = await call(ctx, 'chat.read', { chat: chat.key, limit: 20, maxChars: 20000 });
  return { sub, page, startAt: fromStart ? 0 : page.total };
}

/**
 * Waits for the turn a message started to end, and prints the reply. With a message id the hub
 * says when the reply is there (reply.wait); otherwise the chat's state does: busy, then idle.
 * A permission card on the way is handled as --on-permission says.
 */
function finishWait(ctx, chat, watch, { messageId, onPermission }) {
  const timeoutMs = (ctx.flags.timeout || 0) * 1000;
  const items = new Map(watch.page.items.filter((i) => i.at >= watch.startAt).map((i) => [i.at, i]));
  let state = watch.page.state;
  let busy = ['running', 'permission'].includes(state);
  const asked = new Set();
  const printer = ctx.json ? new Printer(ctx, chat, watch.startAt) : null;

  return new Promise((resolve, reject) => {
    let done = false;
    const onDisconnect = () => finish(new CliError(EXIT.notRunning, 'not-running', 'Faustian closed while waiting.'));
    const finish = (err, result) => {
      if (done) { return; }
      done = true;
      clearTimeout(timer);
      watch.sub.stop();
      ctx.client.off('disconnect', onDisconnect);
      if (err) { reject(err); } else { resolve(result); }
    };
    const timer = timeoutMs ? setTimeout(() => finish(new CliError(EXIT.timeout, 'timeout', `no reply from ${chat.nickname} in ${ctx.flags.timeout} s`, messageId ? { messageId } : undefined)), timeoutMs) : null;

    const replyText = () => [...items.values()].filter((i) => i.kind === 'agent').sort((a, b) => a.at - b.at).map((i) => i.text).join('\n\n');
    const end = (reply, extra) => {
      if (printer) { printer.end(); ctx.emit({ event: 'end', chat: chat.key, state, reply, ...(extra || {}) }); } else { ctx.line(reply); }
      finish(null, EXIT.ok);
    };

    const onCard = async (card) => {
      if (asked.has(card.id)) { return; }
      asked.add(card.id);
      if (onPermission === 'fail') {
        if (printer) { ctx.emit({ event: 'permission', chat: chat.key, permission: card }); }
        else { ctx.note(`${chat.nickname} is waiting for permission:`); ctx.note(render.item(card, { color: false })); ctx.note(`Answer with: faustian allow ${JSON.stringify(chat.nickname)} or faustian reject ${JSON.stringify(chat.nickname)}`); }
        finish(new CliError(EXIT.permission, 'permission', `${chat.nickname} is waiting for permission: ${card.title}`, { card }));
        return;
      }
      if (onPermission === 'wait') { ctx.note(`${chat.nickname} is waiting for permission (${card.title}); answer it in Faustian, on the phone, or with faustian allow.`); return; }
      // ask: on a terminal
      process.stderr.write(render.item(card, { color: false }) + '\n');
      const a = (await ask('Allow once [y], always [a], reject [n], or leave it to someone else [Enter]? ')).trim().toLowerCase();
      const how = a.startsWith('y') ? ['allow', false] : a.startsWith('a') ? ['allow', true] : a.startsWith('n') ? ['reject', false] : null;
      if (!how) { ctx.note('Left open; still waiting.'); return; }
      const option = pickOption(card, how[0], how[1]);
      if (!option) { ctx.note('This card has no such option; answer it in Faustian.'); return; }
      try { await call(ctx, 'permission.answer', { chat: chat.key, item: card.id, option: option.id }); } catch (err) { ctx.note(`Could not answer: ${err.message}`); }
    };

    // Cards are watched wherever they are: one opened before the message counts as much.
    const cards = new Map((watch.page.items || []).filter((i) => i.kind === 'permission').map((i) => [i.id, i]));
    if (watch.page.permission) { cards.set(watch.page.permission.id, watch.page.permission); }
    let looked = false;
    const checkCards = () => {
      if (state !== 'permission') { looked = false; return; }
      const card = [...cards.values()].find((i) => !i.decision);
      if (card) { onCard(card).catch((err) => finish(fromHub(err, 'permission.answer'))); return; }
      // Waiting for permission on a card this page did not show: the chat says which.
      if (looked) { return; }
      looked = true;
      call(ctx, 'chat.read', { chat: chat.key, limit: 1 }).then((p) => { if (p.permission && !done) { cards.set(p.permission.id, p.permission); checkCards(); } }, () => {});
    };

    const onEvent = (m) => {
      if (m.event === 'chat.gone') { finish(new CliError(EXIT.failed, 'gone', `${chat.nickname} was closed before it answered`)); return; }
      if (m.event !== 'chat.update') { return; }
      for (const i of m.items || []) {
        if (i.at >= watch.startAt) { items.set(i.at, i); }
        if (i.kind === 'permission') { cards.set(i.id, i); }
      }
      if (printer) { printer.round(m.items || [], m.state); }
      if (m.state) { state = m.state; }
      if (['running', 'permission'].includes(state)) { busy = true; }
      checkCards();
      if (!useReplyWait && busy && state === 'idle') { end(replyText()); }
      if (!useReplyWait && state === 'failed') { finish(new CliError(EXIT.failed, 'failed', `${chat.nickname} failed`)); }
    };

    let useReplyWait = !!messageId;
    ctx.client.on('disconnect', onDisconnect);
    watch.sub.start(onEvent);
    checkCards();
    // A new agent can be done before following began: its answer is already in the page.
    if (!useReplyWait && state === 'idle' && watch.startAt === 0 && [...items.values()].some((i) => i.kind === 'agent')) { end(replyText()); return; }

    if (useReplyWait) {
      (async () => {
        while (!done) {
          let r;
          try {
            r = await ctx.client.call('reply.wait', { messageId, timeoutSeconds: 30 }, { timeout: 45000 });
          } catch (err) {
            if (/^unknown operation|^not built yet/.test(err.message)) { useReplyWait = false; if (busy && state === 'idle') { end(replyText()); } return; }
            if (err.code === 'TIMEOUT') { continue; }
            finish(fromHub(err, 'reply.wait'));
            return;
          }
          if (r && (r.status === 'pending' || r.pending)) { continue; }
          const reply = r && typeof r.reply === 'string' ? r.reply : r && r.reply && typeof r.reply.text === 'string' ? r.reply.text : replyText();
          end(reply, r && r.state ? { replyState: r.state } : undefined);
          return;
        }
      })();
    }
  });
}

// ---------------------------------------------------------------- options

const OPTION_WORDS = { mode: /mode|approval|permission/i, model: /model/i, effort: /effort|reason|thought/i };

async function cmdOption(ctx, which) {
  await ready(ctx);
  const chat = await chatArg(ctx);
  const option = (chat.options || []).find((o) => o.category === which) || (chat.options || []).find((o) => OPTION_WORDS[which].test(o.id));
  if (!option) { throw new CliError(EXIT.notFound, 'no-option', `${chat.nickname} has no ${which} to choose`); }
  const wanted = ctx.rest.slice(1).join(' ');
  if (!wanted) {
    const current = option.choices.find((x) => x.value === option.current);
    if (ctx.json) { ctx.emit({ chat: chat.key, option: option.id, current: option.current || null, choices: option.choices }); return EXIT.ok; }
    ctx.out(table(option.choices.map((x) => [x.value === option.current ? ctx.c.green('●') : ' ', x.value, ctx.c.dim(x.name !== x.value ? x.name : '')])));
    if (!current && option.current) { ctx.line(`current: ${option.current}`); }
    return EXIT.ok;
  }
  const lower = wanted.toLowerCase();
  const choice = option.choices.find((x) => x.value === wanted) || option.choices.find((x) => x.value.toLowerCase() === lower || String(x.name).toLowerCase() === lower);
  if (!choice) { throw new CliError(EXIT.notFound, 'no-choice', `${wanted} is not a ${which} of ${chat.nickname}: ${option.choices.map((x) => x.value).join(', ')}`); }
  const args = { chat: chat.key, option: option.id, value: choice.value };
  if (modes.isAutomatic(option, choice.value)) { args.confirmed = await confirmAutomatic(ctx, chat, `will act without asking in ${choice.name || choice.value} mode`); }
  const result = await call(ctx, 'chat.option', args);
  if (ctx.json) { ctx.emit({ chat: chat.key, option: option.id, value: choice.value, result: result === undefined ? null : result }); return EXIT.ok; }
  ctx.line(`${chat.nickname}: ${which} is now ${choice.name || choice.value}.`);
  return EXIT.ok;
}

async function cmdAutoApprove(ctx) {
  const word = String(ctx.rest[1] || '').toLowerCase();
  if (!['on', 'off'].includes(word)) { throw usageError('auto-approve takes on or off'); }
  await ready(ctx);
  const chat = await chatArg(ctx);
  const args = { chat: chat.key, on: word === 'on' };
  if (args.on) { args.confirmed = await confirmAutomatic(ctx, chat, 'will run commands without asking'); }
  const result = await call(ctx, 'chat.autoApprove', args);
  if (ctx.json) { ctx.emit({ chat: chat.key, autoApprove: args.on, result: result === undefined ? null : result }); return EXIT.ok; }
  ctx.line(`${chat.nickname}: automatic approval is ${word}.`);
  return EXIT.ok;
}

// ---------------------------------------------------------------- the rest

async function cmdOpen(ctx) {
  const folder = ctx.rest[0] ? path.resolve(ctx.rest[0]) : undefined;
  const cmd = launchCommand(folder);
  if (!cmd) { throw new CliError(EXIT.failed, 'failed', 'Faustian cannot be started from here: run this command through the faustian script that comes with the app.'); }
  startEditor(cmd);
  if (ctx.json) { ctx.emit({ opened: true, folder: folder || null }); }
  return EXIT.ok;
}

/** Names for completion: chats or accounts, from the hub, briefly; nothing when it is not running. */
async function complete(what) {
  const client = link.connect({ name: 'faustian-complete', reconnect: false, timeout: 1500 });
  const timer = setTimeout(() => process.exit(0), 2000);
  try {
    if (what === 'chats') { for (const x of await client.call('chats.list')) { process.stdout.write(x.nickname + '\n'); } }
    if (what === 'accounts') { for (const a of await client.call('accounts.list')) { process.stdout.write(`${a.label}\n`); } }
  } catch { /* not running: nothing to offer */ }
  clearTimeout(timer);
  client.close();
  return EXIT.ok;
}

const CHAT_COMMANDS = Object.keys(COMMANDS).filter((n) => /^<chat>|^\[<chat>\]/.test(COMMANDS[n].args));

function cmdCompletion(ctx) {
  const shell = ctx.rest[0];
  const names = Object.keys(COMMANDS).join(' ');
  const chatCmds = CHAT_COMMANDS.join(' ');
  const scripts = {
    zsh: `#compdef faustian
# Faustian: eval "$(faustian completion zsh)" in ~/.zshrc, after compinit.
_faustian() {
  local -a names
  if (( CURRENT == 2 )); then compadd -- ${names}; _files; return; fi
  case "\${words[CURRENT-1]}" in
    --account) names=("\${(@f)$(faustian __complete accounts 2>/dev/null)}"); compadd -- \${names}; return ;;
    --folder|--attach) _files; return ;;
  esac
  case "\${words[2]}" in
    ${CHAT_COMMANDS.join('|')}) if (( CURRENT == 3 )); then names=("\${(@f)$(faustian __complete chats 2>/dev/null)}"); compadd -- \${names}; fi ;;
    completion) compadd zsh bash fish ;;
    open) _files -/ ;;
  esac
}
compdef _faustian faustian
`,
    bash: `# Faustian: eval "$(faustian completion bash)" in ~/.bashrc.
_faustian() {
  local cur="\${COMP_WORDS[COMP_CWORD]}" prev="\${COMP_WORDS[COMP_CWORD-1]}"
  if [ "$COMP_CWORD" -eq 1 ]; then COMPREPLY=($(compgen -W "${names}" -- "$cur")); return; fi
  case "$prev" in
    --account) COMPREPLY=($(compgen -W "$(faustian __complete accounts 2>/dev/null | tr ' ' '_')" -- "$cur")); return ;;
    --folder|--attach) COMPREPLY=($(compgen -f -- "$cur")); return ;;
  esac
  case "\${COMP_WORDS[1]}" in
    ${CHAT_COMMANDS.join('|')})
      # A chat answers to the last word of its nickname, which needs no quoting.
      if [ "$COMP_CWORD" -eq 2 ]; then COMPREPLY=($(compgen -W "$(faustian __complete chats 2>/dev/null | awk '{print $NF}')" -- "$cur")); fi ;;
    completion) COMPREPLY=($(compgen -W "zsh bash fish" -- "$cur")) ;;
  esac
}
complete -o default -F _faustian faustian
`,
    fish: `# Faustian: faustian completion fish > ~/.config/fish/completions/faustian.fish
complete -c faustian -f
complete -c faustian -n "__fish_use_subcommand" -a "${names}"
complete -c faustian -n "__fish_seen_subcommand_from ${chatCmds}" -a "(faustian __complete chats 2>/dev/null)"
complete -c faustian -n "__fish_seen_subcommand_from completion" -a "zsh bash fish"
complete -c faustian -l account -x -a "(faustian __complete accounts 2>/dev/null)"
complete -c faustian -l folder -r -a "(__fish_complete_directories)"
complete -c faustian -l json -d "JSON output"
`,
  };
  if (!scripts[shell]) { throw usageError('completion takes zsh, bash or fish'); }
  ctx.out(scripts[shell]);
  return EXIT.ok;
}

function version() {
  return require('../appversion').appVersion();
}

/** A command's options for its help: its own flags, then those every command takes. */
function optionsOf(name) {
  const cmd = COMMANDS[name] || {};
  const label = (flag, type) => `--${flag}${type === 'bool' ? '' : type === 'int' ? ' N' : type === 'list' ? ' X...' : ' X'}`;
  const words = (flag) => ((FLAG_HELP_OF[name] || {})[flag]) || FLAG_HELP[flag] || '';
  const own = Object.entries(cmd.flags || {}).map(([flag, type]) => ({ flag: `--${flag}`, type, label: label(flag, type), about: words(flag) }));
  const global = Object.entries(GLOBAL).filter(([flag]) => !(cmd.flags || {})[flag]).map(([flag, type]) => ({ flag: `--${flag}`, type, label: label(flag, type), about: words(flag), global: true }));
  return [...own, ...global];
}

/** Every exit code, for the help and its JSON. */
const EXIT_WORDS = { 0: 'done', 1: 'failed', 2: 'wrong usage', 3: 'Faustian is not running', 4: 'no such chat, account, folder, project, item, job or device (or more than one)', 5: 'not allowed, or not confirmed', 6: 'a permission card is waiting (--wait)', 7: 'the run was skipped', 8: 'the other computer is offline', 124: 'timed out' };

function cmdHelp(ctx) {
  const which = ctx.rest[0] && String(ctx.rest[0]).toLowerCase();
  if (which && !COMMANDS[which]) { throw usageError(`no command named ${ctx.rest[0]}; see faustian --help`); }
  const usage = (n) => `faustian ${n} ${COMMANDS[n].args}`.trimEnd();
  if (ctx.json) {
    const names = which ? [which] : Object.keys(COMMANDS);
    ctx.emit({ version: version(), commands: names.map((n) => ({ name: n, usage: usage(n), about: about(n), ...(COMMANDS[n].op ? { op: COMMANDS[n].op } : {}), options: optionsOf(n).map(({ flag, type, about: a, global }) => ({ flag, type, about: a, ...(global ? { global: true } : {}) })) })), exitCodes: EXIT_WORDS });
    return EXIT.ok;
  }
  if (which) {
    ctx.line(usage(which));
    ctx.line(`  ${about(which)}`);
    const sub = which === 'item' ? items.ITEM : which === 'project' ? items.PROJECT : which === 'device' ? devices.SUBCOMMANDS : which === 'machine' ? machines.SUBCOMMANDS : which === 'chat' ? Object.fromEntries(Object.entries(CHAT_MARKS).map(([k, v]) => [k, v.about])) : null;
    if (sub) {
      // Each subcommand's words, then what it does (the tables keep them apart with two spaces or more).
      const rows = Object.entries(sub).map(([k, v]) => { const [words, what = ''] = String(v).trim().split(/\s{2,}/); return [`faustian ${which} ${k} ${words}`.trimEnd(), what]; });
      const w = Math.max(...rows.map((r) => r[0].length)) + 2;
      ctx.line('');
      for (const [words, what] of rows) { ctx.line(`  ${words.length + 2 > 70 ? `${words}\n  ${' '.repeat(w)}` : words.padEnd(w)}${what}`); }
    }
    const opts = optionsOf(which);
    const own = opts.filter((o) => !o.global);
    const width = Math.max(...opts.map((o) => o.label.length)) + 2;
    const print = (o) => ctx.line(`  ${o.label.padEnd(width)}${o.about}`);
    if (own.length) { ctx.line('\nOptions:'); own.forEach(print); }
    ctx.line('\nFor every command:');
    opts.filter((o) => o.global).forEach(print);
    return EXIT.ok;
  }
  ctx.line('faustian: the chats running in Faustian, from a terminal.\n');
  ctx.line('Usage: faustian <command> [arguments] [--json] [--launch]');
  ctx.line('       faustian [path]   opens Faustian, as before\n');
  for (const n of Object.keys(COMMANDS).filter((x) => x !== 'help')) { ctx.line(`  ${ctx.c.bold(n)} ${COMMANDS[n].args}`.trimEnd()); ctx.line(ctx.c.dim(`      ${about(n)}`)); }
  ctx.line('\nA chat is named by its nickname, the last word of it, or its key; another computer\'s chat by');
  ctx.line('its computer first (desktop:Temel), or with --machine (-m, or FAUSTIAN_MACHINE); a job by its id,');
  ctx.line('its name or a unique start of either; a work item by its id, outline number (1.2) or title.');
  ctx.line(`\nExit codes: ${Object.entries(EXIT_WORDS).map(([k, v]) => `${k} ${v}`).join(', ')}.`);
  ctx.line('`faustian help <command>` lists its options; --json prints one JSON document ("v": 1).');
  return EXIT.ok;
}

// ---------------------------------------------------------------- main

async function main(argv) {
  // The computer may come before the command too: faustian -m desktop chats.
  const lead = /^(-m|--machine)(=.*)?$/.exec(argv[0] || '');
  if (lead) { argv = lead[2] ? [...argv.slice(1), '--machine', lead[2].slice(1)] : [...argv.slice(2), '--machine', argv[1] === undefined ? '' : argv[1]]; }
  let [name, ...args] = argv;
  const json = args.includes('--json');
  if (!name || name === '--help' || name === '-h') { name = 'help'; }
  if (name === '--version' || name === '-v') {
    if (json) { process.stdout.write(JSON.stringify({ v: 1, version: version() }) + '\n'); } else { process.stdout.write(version() + '\n'); }
    return EXIT.ok;
  }
  if (name === '__complete') { return complete(args[0]); }
  // Windows matches command words in any case (faustian.cmd, launch.js); so does the command.
  if (!COMMANDS[name] && COMMANDS[String(name).toLowerCase()]) { name = name.toLowerCase(); }
  const cmd = Object.prototype.hasOwnProperty.call(COMMANDS, name) ? COMMANDS[name] : null;
  let ctx = makeContext(name, { json }, []);
  try {
    if (!cmd) { throw usageError(`unknown command ${name}; see faustian --help`); }
    const { flags, rest } = parse(args, cmd.flags);
    ctx = makeContext(name, flags, rest);
    if (flags.help) { return cmdHelp(makeContext('help', { json: flags.json }, [name])); }
    // Wrong usage is told before connecting: a script learns it (exit 2) whether Faustian runs or not.
    if (cmd.pos) {
      const [min, max] = cmd.pos;
      if (rest.length < min) { throw usageError(`${name} needs ${min === 1 ? 'an argument' : `${min} arguments`}: faustian ${name} ${cmd.args}`); }
      if (rest.length > max) { throw usageError(`${name} takes ${max ? `at most ${max} argument${max > 1 ? 's' : ''}` : 'no arguments'}, not ${rest.slice(max).map((x) => JSON.stringify(x)).join(' ')}; see faustian help ${name}`); }
    }
    return await cmd.run(ctx);
  } catch (err) {
    const e = err instanceof CliError ? err : fromHub(err, cmd && cmd.op);
    if (ctx.json) { ctx.emit({ ok: false, error: { code: e.word, message: e.message, exit: e.exit, ...(e.data || {}) } }); } else { process.stderr.write(`faustian${cmd ? ' ' + name : ''}: ${e.message}\n`); }
    return e.exit;
  } finally {
    if (ctx.client) { ctx.client.close(); }
  }
}

if (require.main === module) {
  main(process.argv.slice(2)).then((code) => {
    // Let what is written reach a pipe before leaving.
    process.stdout.write('', () => process.exit(code));
  }, (err) => { process.stderr.write(`faustian: ${err.stack || err}\n`); process.exit(1); });
}

module.exports = { main, COMMANDS, EXIT, parse, resolveChat, resolveAccount, pickOption, textOf, english, optionsOf };
