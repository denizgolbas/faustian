// The user's own terminal and the FAUSTIAN_CHAT guard, end to end: the faustian command (cli/
// faustian.js) run as a process against a real hub and windows made of the real window code (see
// fakes.js). Without a token or a chat the command is the user: send (joining a turn, or queued),
// --wait, stop, allow (also always), reject, start (also continuing a chat), mode and auto-approve
// with their confirmations. Run inside an agent's chat (FAUSTIAN_CHAT or the chat's token in the
// environment) it gets no more than that agent. Also: the MCP server without a token is never
// taken for the user, and the terminal's arguments are not MCP tool arguments.
// Run: node test/link-terminal.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-terminal-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow, mcpClient, rawLink } = require('./fakes');

const CLI = path.join(__dirname, '..', 'cli', 'faustian.js');
const SECRET = 'SECRET-TERMINAL-4410';
const until = async (fn, ms = 5000) => { for (let i = 0; i < ms / 50; i++) { if (fn()) { return true; } await sleep(50); } return !!fn(); };

/** Runs the faustian command to its end, as the user's terminal unless `env` says otherwise. */
function cli(args, env = {}) {
  return new Promise((resolve) => {
    const clean = { ...process.env, HOME, USERPROFILE: HOME, NO_COLOR: '1', FAUSTIAN_LAUNCH: '' };
    delete clean.FAUSTIAN_CHAT;
    delete clean.FAUSTIAN_CHAT_TOKEN;
    const child = spawn(process.execPath, [CLI, ...args], { env: { ...clean, ...env }, stdio: ['pipe', 'pipe', 'pipe'] });
    let out = '';
    let err = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { err += d; });
    child.on('close', (code) => resolve({ code, out, err }));
    child.stdin.end();
  });
}
const show = (r) => JSON.stringify(r);

async function main() {
  fs.mkdirSync(path.join(HOME, 'proj'), { recursive: true });
  fs.mkdirSync(path.join(HOME, 'elsewhere'), { recursive: true });
  const hub = await startHub();
  const extra = [];
  process.on('exit', () => { for (const c of extra) { try { c.close(); } catch { /* gone */ } } try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } });

  const w1 = await fakeWindow('One');
  const recep = w1.openChat('Deli Recep', { brain: async (text) => `Recep: ${text.length} characters` });
  const temel = w1.openChat('Varyemez Temel', { brain: async () => 'Temel here' });
  recep.options = [{ id: 'mode', category: 'mode', current: 'default', choices: [{ value: 'default', name: 'Default' }, { value: 'bypassPermissions', name: 'Bypass Permissions' }] }];
  await settle();

  // ---- the user's terminal
  recep.autoRelays = 5;
  const sent = await cli(['send', 'Recep', `hello ${SECRET}`]);
  check('send from the terminal goes to an idle chat', sent.code === 0 && /Sent to Deli Recep \(delivered\)/.test(sent.err), show(sent));
  const mine = recep.items.filter((i) => i.kind === 'user');
  check('...as the user\'s own message, with no sender label', mine.length === 1 && mine[0].label === null && mine[0].text === `hello ${SECRET}`, mine);
  check('...and it sets the hop counter back, as the user writing does', recep.autoRelays === 0 && typeof recep.mcpUserAt === 'number');
  await until(() => recep.state === 'idle');

  const waited = await cli(['send', 'Temel', 'how are you', '--wait', '--timeout', '20']);
  check('send --wait prints the reply (reply.wait)', waited.code === 0 && /Temel here/.test(waited.out), show(waited));

  // A busy chat: the user's message joins the turn, or waits for it with --queue.
  let release = null;
  temel.brain = () => new Promise((r) => { release = r; });
  temel.canSteer = true;
  temel.send('a long job');
  await until(() => temel.state === 'running');
  await settle();
  const steer = await cli(['send', 'Temel', 'also check the docs', '--json']);
  const steerDoc = JSON.parse(steer.out || '{}');
  check('to a busy chat the message joins the running turn', steer.code === 0 && steerDoc.status === 'steered' && temel.steered.includes('also check the docs'), show(steer));
  const queued = await cli(['send', 'Temel', 'then this', '--queue', '--json']);
  const queuedDoc = JSON.parse(queued.out || '{}');
  check('--queue waits for the turn to end instead', queued.code === 0 && queuedDoc.status === 'queued' && queuedDoc.messageId && temel.queued.some((q) => q.text === 'then this'), show(queued));

  const stopped = await cli(['stop', 'Temel']);
  check('stop from the terminal', stopped.code === 0 && /Stopped Varyemez Temel/.test(stopped.out) && temel.items.some((i) => i.text === 'stopped'), show(stopped));
  if (release) { release('late'); }
  temel.brain = async () => 'Temel here';
  await until(() => temel.state === 'idle');

  // Permission questions: the user may choose any option, "allow always" too.
  let picked = null;
  const careful = w1.openChat('Temkinli Tarık', { brain: async (text, self) => {
    picked = await self.askPermission('Run rm -rf build', [{ id: 'o1', label: 'Allow', kind: 'allow_once' }, { id: 'o2', label: 'Always Allow', kind: 'allow_always' }, { id: 'o3', label: 'Reject', kind: 'reject_once' }]);
    return `ran with ${picked}`;
  } });
  await settle();
  careful.send('clean the build');
  await until(() => careful.state === 'permission');
  await settle();
  const always = await cli(['allow', 'Tarık', '--always']);
  check('allow --always from the terminal (only the user may)', always.code === 0 && picked === 'o2' && /Always Allow/.test(always.out), show(always));
  await until(() => careful.state === 'idle');
  careful.send('again');
  await until(() => careful.state === 'permission');
  await settle();
  const rejected = await cli(['reject', 'Tarık']);
  check('reject from the terminal', rejected.code === 0 && picked === 'o3', show(rejected));
  await until(() => careful.state === 'idle');

  // Starting: any folder, a first message, continuing an earlier chat.
  const started = await cli(['start', '--account', 'acc-codex', '--folder', path.join(HOME, 'elsewhere'), '--prompt', 'look around', '--json']);
  const startDoc = JSON.parse(started.out || '{}');
  const newChat = [...w1.open.values()].find((s) => s.cwd === path.join(HOME, 'elsewhere'));
  check('start from the terminal: any folder, with a first message', started.code === 0 && newChat && startDoc.key && startDoc.key.endsWith(`:${newChat.id}`) && startDoc.messageId, show(started));
  check('...the first message is the user\'s, and the chat says it was started from the terminal', newChat && newChat.items.some((i) => i.kind === 'user' && i.text === 'look around' && !i.label) && newChat.items.some((i) => i.kind === 'notice' && /Started from the terminal with Codex · Home/.test(i.text)), newChat && newChat.items);
  const resumed = await cli(['start', '--account', 'acc-claude', '--folder', path.join(HOME, 'proj'), '--continue', 'sess-123']);
  check('start --continue opens the earlier chat', resumed.code === 0 && [...w1.open.values()].some((s) => s.resumedFrom === 'sess-123'), show(resumed));

  // Modes and automatic approval: a script's --yes is confirmed in the window.
  w1.answer = () => undefined;
  const modeNo = await cli(['mode', 'Recep', 'bypassPermissions', '--yes']);
  check('an automatic mode with --yes: the window asks, and no answer changes nothing', modeNo.code === 5 && /not confirmed/.test(modeNo.err) && recep.options[0].current === 'default' && w1.warnings.some((x) => /Deli Recep to act without asking/.test(x)), show(modeNo));
  w1.answer = (text, buttons) => buttons[0];
  const modeYes = await cli(['mode', 'Recep', 'bypassPermissions', '--yes']);
  check('...Allow in the window sets it', modeYes.code === 0 && recep.options[0].current === 'bypassPermissions', show(modeYes));
  const before = w1.warnings.length;
  const modeBack = await cli(['mode', 'Recep', 'default']);
  check('a mode that asks first needs no confirmation', modeBack.code === 0 && recep.options[0].current === 'default' && w1.warnings.length === before, show(modeBack));
  const autoOn = await cli(['auto-approve', 'Recep', 'on', '--yes']);
  check('auto-approve on --yes, allowed in the window', autoOn.code === 0 && recep.autoApprove === true && w1.warnings.some((x) => /approve every permission question/.test(x)), show(autoOn));
  const autoOff = await cli(['auto-approve', 'Recep', 'off']);
  check('auto-approve off', autoOff.code === 0 && recep.autoApprove === false, show(autoOff));
  w1.answer = () => undefined;
  w1.settings['faustian.cli.unattendedAutoApprove'] = true;
  const unattended = await cli(['auto-approve', 'Recep', 'on', '--yes']);
  check('faustian.cli.unattendedAutoApprove skips the window\'s question', unattended.code === 0 && recep.autoApprove === true, show(unattended));
  w1.settings['faustian.cli.unattendedAutoApprove'] = false;
  await cli(['auto-approve', 'Recep', 'off']);

  // ---- inside an agent's chat: no more than the agent
  const asRecep = { FAUSTIAN_CHAT: recep.id };
  careful.send('once more');
  await until(() => careful.state === 'permission');
  await settle();
  const agentAllow = await cli(['allow', 'Tarık'], asRecep);
  check('FAUSTIAN_CHAT: allow is refused (exit 5)', agentAllow.code === 5 && /agents cannot/.test(agentAllow.err) && careful.state === 'permission', show(agentAllow));
  const agentAuto = await cli(['auto-approve', 'Recep', 'on', '--yes'], asRecep);
  check('FAUSTIAN_CHAT: auto-approve is refused, on its own chat too', agentAuto.code === 5 && recep.autoApprove === false, show(agentAuto));
  const agentMode = await cli(['mode', 'Temel', 'default'], asRecep);
  check('FAUSTIAN_CHAT: options are refused', agentMode.code !== 0, show(agentMode));
  const agentSelf = await cli(['send', 'Recep', 'hi'], asRecep);
  check('FAUSTIAN_CHAT: its own chat cannot be messaged', agentSelf.code !== 0 && /your own chat/.test(agentSelf.err), show(agentSelf));
  await cli(['allow', 'Tarık']);
  await until(() => careful.state === 'idle');
  const relayed = await cli(['send', 'Temel', 'from the shell'], asRecep);
  // The two chats share a folder (the same work): the message counts against the loop guard, not the hop counter.
  check('FAUSTIAN_CHAT: a message goes as the agent\'s, labelled and counted', relayed.code === 0 && temel.items.some((i) => i.label === 'Deli Recep → Varyemez Temel') && (recep.mcpSameSent || []).length === 1 && !recep.autoRelays, show(relayed));
  const farAway = await cli(['start', '--account', 'acc-claude', '--folder', path.join(HOME, 'elsewhere')], asRecep);
  check('FAUSTIAN_CHAT: starting follows the agent\'s rules (own folder or a project)', farAway.code !== 0 && /own folder or a known project/.test(farAway.err), show(farAway));
  const byToken = await cli(['auto-approve', 'Temel', 'off'], { FAUSTIAN_CHAT_TOKEN: recep.chatToken });
  check('the chat\'s token in the environment marks it as that chat as well', byToken.code === 5, show(byToken));
  const stale = await cli(['send', 'Temel', 'hi'], { FAUSTIAN_CHAT_TOKEN: 'stale-token-0000000000000000000' });
  check('a token Faustian no longer knows: refused, not the user', stale.code === 5 && /no longer knows/.test(stale.err), show(stale));
  const gone = w1.openChat('Giden Gül');
  await settle();
  const goneId = gone.id;
  w1.closeChat(gone);
  await settle();
  const fromGone = await cli(['send', 'Temel', 'hi'], { FAUSTIAN_CHAT: goneId });
  check('FAUSTIAN_CHAT of a closed chat: reading only', fromGone.code === 5 && /needs the message grant/.test(fromGone.err), show(fromGone));
  const readGone = await cli(['chats'], { FAUSTIAN_CHAT: goneId });
  check('...which still lists chats', readGone.code === 0 && /Deli Recep/.test(readGone.out), show(readGone));

  // ---- the MCP server is never the user
  const bare = rawLink(undefined, { name: 'faustian-mcp (someone)' });
  const bareCall = await bare.call('chats.list').catch((e) => e);
  check('a faustian-mcp connection without a token is not the user\'s terminal', bareCall instanceof Error && bareCall.code === 'NOT_CONNECTED', String(bareCall && bareCall.message));
  bare.close();
  const agent = recep.mcp();
  extra.push(agent);
  await agent.init();
  const list = (await agent.request('tools/list', {})).result.tools;
  const props = (name) => Object.keys((list.find((x) => x.name === name) || { inputSchema: { properties: {} } }).inputSchema.properties);
  check('the terminal\'s arguments are not MCP tool arguments', !props('send_message').includes('queue') && !props('start_agent').includes('sessionId') && props('send_message').includes('text'), [props('send_message'), props('start_agent')]);
  // set_chat_option is the agents' own (model, effort, mode; never an automatic mode or approval).
  check('chat.option and chat.autoApprove are no MCP tools', !list.some((x) => /auto/i.test(x.name)) && list.filter((x) => /option/i.test(x.name)).map((x) => x.name).join() === 'set_chat_option' && !Object.keys(list.find((x) => x.name === 'set_chat_option').inputSchema.properties).some((k) => /confirm|auto/i.test(k)));
  const sneaky = await agent.call('send_message', { chat: 'Temel', text: 'x', queue: true });
  check('...and one given anyway is dropped, not used', sneaky.ok, sneaky.text);

  // ---- what is logged
  await sleep(300);
  const hubLog = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the hub logs the terminal\'s actions', /"caller":"terminal","op":"chat.send"/.test(hubLog) && /"caller":"terminal","op":"permission.answer"/.test(hubLog) && /chat changed/.test(hubLog), hubLog.split('\n').filter((l) => /terminal/.test(l)).slice(0, 5));
  check('never the message text', !hubLog.includes(SECRET) && !w1.logs.join('\n').includes(SECRET));
  check('never a chat token', !hubLog.includes(recep.chatToken) && !w1.logs.join('\n').includes(recep.chatToken));

  const { passed, failed } = counts();
  console.log(`\nterminal: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
