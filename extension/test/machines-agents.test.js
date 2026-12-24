// Faustian across computers with the real window code: two hubs in scratch homes, a window on each
// made of remote/client.js, mcp-server/window.js and remote/machines-window.js, and stub agents that
// call the `faustian` tools. Agents asking and waiting across computers, the shared hop counter,
// circles of waiting, cards and automatic approval kept from agents, starting an agent on the
// other computer with its first reply coming back, the outbox while it is offline, read-only files
// with the deny list, what crosses about accounts, and the token log's `by`.
// Run: node test/machines-agents.test.js
const fs = require('fs');
const path = require('path');
const { computer, until, sleep } = require('./machines-fakes');

/**
 * After a change to a window's chats: the hub has read them. The window sends its chats 300 ms after
 * a change (remote/client.js chatsChanged); a timer of the same length set after it fires after it,
 * and a round trip on the window's own socket comes back only once the hub read what came before.
 */
async function chatsRead(w) {
  w.remote.chatsChanged();
  await sleep(300);
  await w.machines.request('list');
}

async function main() {
  const A = await computer('Laptop');
  const B = await computer('Desktop');
  process.on('exit', () => { A.clean(); B.clean(); });
  // The fakes' own home is the laptop's; the desktop's window gets its home by `opts.home`.
  process.env.HOME = A.home; process.env.USERPROFILE = A.home;
  const { check, counts, fakeWindow, rawLink } = require('./fakes');
  const link = require('../link/client');
  const noMethods = { 'faustian.remote.methods': [], 'faustian.remote.lanPort': 1 };
  const wa = await fakeWindow('Laptop', { ...noMethods }, { home: A.home, machines: true });
  const wb = await fakeWindow('Desktop', { ...noMethods }, { home: B.home, machines: true });
  const yes = (text, buttons) => buttons.find((b) => /^(mcPairYes|Pair|Allow)$/.test(b)) || buttons[0];
  wa.answer = yes;
  wb.answer = yes;
  const shop = path.join(B.home, 'shop');
  fs.mkdirSync(path.join(shop, 'src'), { recursive: true });
  fs.writeFileSync(path.join(shop, 'notes.md'), '# Notes\nship it\n');
  fs.writeFileSync(path.join(shop, '.env'), 'TOKEN=SECRET-ENV-9911\n');
  fs.mkdirSync(path.join(B.home, '.ssh'), { recursive: true });
  fs.writeFileSync(path.join(B.home, '.ssh', 'id_ed25519'), 'SECRET-KEY-1234\n');
  fs.writeFileSync(path.join(shop, 'big.txt'), 'x'.repeat(3 * 1024 * 1024));
  wb.projects = [{ path: shop }];
  wb.accounts[0].directory = path.join(B.home, '.faustian', 'accounts', 'SECRET-DIR-claude');
  const accept = await wb.machines.request('accept', { owner: 'self' });
  const added = await wa.machines.request('add', { link: accept.data.link }, 30000);
  check('two computers paired through the real windows', added.ok, added);
  await wb.machines.request('grants', { machine: 'Laptop', grants: { level: 'start', accounts: ['*'], folders: 'projects' } });
  await wa.machines.request('grants', { machine: 'Desktop', grants: { level: 'steer' } });
  // Each window hears of the link from its own hub: wait for both lists, not only the laptop's.
  await until(() => wa.machines.list().length === 1 && wa.machines.list()[0].online && wa.machines.list()[0].theirGrants.level === 'start' && wb.machines.list().length === 1, 10000);
  check('the windows hold the list of computers', (wa.machines.list()[0] || {}).name === 'Desktop' && (wb.machines.list()[0] || {}).name === 'Laptop', [wa.machines.list(), wb.machines.list()]);

  // ---- asking and waiting across computers
  const recep = wa.openChat('Deli Recep');
  const temel = wb.openChat('Varyemez Temel', { cwd: shop, brain: async (text) => (/six times seven/.test(text) ? 'Varyemez Temel says: 42' : 'ok') });
  await until(() => (wa.machines.list()[0].chats || []).some((x) => x.nickname === 'Varyemez Temel'));
  const a = recep.mcp();
  const listed = await a.call('list_chats');
  const remoteTemel = listed.ok && listed.data.chats.find((x) => x.nickname === 'Varyemez Temel');
  check('list_chats gives the other computer\'s chats, with the computer and canMessage', remoteTemel && remoteTemel.machine.name === 'Desktop' && remoteTemel.canMessage === 'ask', listed.data);
  // The owner's marks on the other computer's chats (chatflags.js) cross with the list.
  require('../chatflags').set(temel, 'starred', true);
  require('../chatflags').set(temel, 'important', true);
  await chatsRead(wb);
  await until(() => ((wa.machines.list()[0].chats || []).find((x) => x.nickname === 'Varyemez Temel') || {}).important);
  const marked = ((await a.call('list_chats')).data.chats || []).find((x) => x.nickname === 'Varyemez Temel');
  check('list_chats gives the other computer\'s chat with its marks (starred, important)', marked && marked.starred === true && marked.important === true && remoteTemel.starred === false, marked);
  require('../chatflags').set(temel, 'starred', false);
  require('../chatflags').set(temel, 'important', false);
  await chatsRead(wb);
  const machinesTool = await a.call('list_machines');
  check('list_machines', machinesTool.ok && machinesTool.data.items[0].name === 'Desktop' && machinesTool.data.items[0].canThere === 'start', machinesTool);

  // ---- agents across computers: off for every link until the computer reached turns it on (decision 2)
  check('a new link lets no agent across, on either side', wb.machines.list()[0].grants.agents === false && wa.machines.list()[0].grants.agents === false && wa.machines.list()[0].theirGrants.agents === false, wb.machines.list()[0].grants);
  const offMsg = await a.call('send_message', { chat: 'Desktop:Temel', text: 'What is six times seven?', wait: true });
  check('while off, the desktop refuses an agent\'s message, saying where to turn it on, and asks nobody', !offMsg.ok && /Desktop does not let agents of Laptop/.test(offMsg.text) && /What It May Do Here/.test(offMsg.text) && !temel.items.some((i) => i.kind === 'user') && !wb.questions.some((q) => /wants to message/.test(q)), offMsg);
  const offStart = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: shop, prompt: 'Say hi' });
  check('while off, the desktop refuses an agent\'s start too, with the same reason', !offStart.ok && /Desktop does not let agents of Laptop/.test(offStart.text) && [...wb.open.values()].length === 1, offStart);
  const byUser = await wa.machines.request('call', { machine: 'Desktop', callOp: 'chat.send', args: { chat: 'Temel', text: 'typed by the user' } });
  check('...while the user\'s own messages still go (the level is Start)', byUser.ok && temel.items.some((i) => i.kind === 'user' && i.text === 'typed by the user'), byUser);
  const on = await wb.machines.request('grants', { machine: 'Laptop', grants: { agents: true } });
  await until(() => wa.machines.list()[0].theirGrants.agents === true);
  check('turned on for this link on the desktop, apart from the level', on.ok && on.data.agents === true && on.data.level === 'start' && wa.machines.list()[0].theirGrants.agents === true, on);
  // And the laptop lets the desktop's agents in too, for agents asking each other both ways.
  await wa.machines.request('grants', { machine: 'Desktop', grants: { agents: true } });
  await until(() => wb.machines.list()[0].theirGrants.agents === true);
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const asked = await a.call('send_message', { chat: 'Desktop:Temel', text: 'What is six times seven?', wait: true });
  check('an agent asks an agent on the other computer and gets the answer in the same call', asked.ok && asked.data.status === 'replied' && /42/.test(asked.data.reply), asked);
  check('the desktop asked its user first (reach "ask")', wb.questions.some((q) => /Deli Recep \(Laptop\) wants to message Varyemez Temel/.test(q)), wb.questions);
  const label = temel.items.find((i) => i.kind === 'user' && i.label === 'Deli Recep (Laptop) → Varyemez Temel');
  check('the label names the sender\'s computer', !!label && /Message from Deli Recep \(Laptop\)/.test(label.text), temel.items.map((i) => i.label));
  check('the hop counter crossed with the message', recep.autoRelays === 1 && temel.autoRelays === 1, [recep.autoRelays, temel.autoRelays]);
  const asks = wb.questions.length;
  await a.call('send_message', { chat: 'Desktop:Temel', text: 'again', wait: true });
  check('once allowed, not asked again', wb.questions.length === asks);

  // ---- the hop counter, shared across computers
  const pinger = (other) => async (text, self) => { await self.mcp().call('send_message', { chat: other, text: 'ping' }); return 'pinged'; };
  const ping = wa.openChat('Ping Ali', { brain: pinger('Desktop:Pong Veli') });
  const pong = wb.openChat('Pong Veli', { brain: pinger('Laptop:Ping Ali') });
  await until(() => (wa.machines.list()[0].chats || []).some((x) => x.nickname === 'Pong Veli') && (wb.machines.list()[0].chats || []).some((x) => x.nickname === 'Ping Ali'));
  // Nobody answers "Let it continue?" here, which refuses.
  const answers = [wa.answer, wb.answer];
  const reachOnly = (text, buttons) => (/wants to message/.test(text) ? buttons.find((b) => b === 'Allow') : undefined);
  wa.answer = reachOnly; wb.answer = reachOnly;
  ping.send('start bouncing');
  const stoppedNotice = () => [ping, pong].some((x) => x.items.some((i) => i.kind === 'notice' && /after 8 automatic/.test(i.text)));
  // The bouncing ends when a chat says it stopped, however long the machine takes to get there.
  await until(stoppedNotice, 30000);
  const sentLogs = () => [...wa.logs, ...wb.logs].filter((l) => /mcp message sent/.test(l) && /(Ping Ali|Pong Veli)/.test(l)).length;
  const bounced = sentLogs();
  // Stopped means nothing more is sent afterwards.
  await sleep(1500);
  const quiet = sentLogs() === bounced;
  check('two agents on two computers stop: one counter for both', quiet && ping.autoRelays <= 8 && pong.autoRelays <= 8 && bounced >= 8, [bounced, ping.autoRelays, pong.autoRelays]);
  check('...after each window asked its user', [...wa.questions, ...wb.questions].some((q) => /has sent 8 messages to other agents without you\. Let it continue\?/.test(q)));
  [wa.answer, wb.answer] = answers;
  check('...and a chat says it stopped after 8', stoppedNotice());
  for (const s of [ping, pong]) { s.brain = async () => 'resting'; }
  pong.autoRelays = 0; wb.agentLink.userWrote(pong);
  check('writing to either chat lets them go on', (await pong.mcp().call('send_message', { chat: 'Laptop:Ping Ali', text: 'again' })).ok);

  // ---- waiting in a circle across computers
  let circle = null;
  let circleMs = 0;
  const ayse = wa.openChat('Akıllı Ayşe', { brain: async (text, self) => {
    if (!/^start/.test(text)) { return 'fine'; }
    const r = await self.mcp().call('send_message', { chat: 'Desktop:Fatma', text: 'Need your part', wait: true, timeoutSeconds: 20 });
    return `Fatma said: ${r.data && r.data.reply}`;
  } });
  wb.openChat('Fikri Fatma', { brain: async (text, self) => {
    await sleep(700);
    const t0 = Date.now();
    circle = await self.mcp().call('send_message', { chat: 'Laptop:Ayşe', text: 'Which part?', wait: true });
    circleMs = Date.now() - t0;
    return 'my part is done';
  } });
  await until(() => (wa.machines.list()[0].chats || []).some((x) => x.nickname === 'Fikri Fatma') && (wb.machines.list()[0].chats || []).some((x) => x.nickname === 'Akıllı Ayşe'));
  ayse.send('start the work');
  await until(() => ayse.items.some((i) => i.kind === 'agent' && /Fatma said/.test(i.text)), 20000);
  check('A waiting for B while B, in that turn, asks A with wait is refused at once', circle && !circle.ok && /waiting for your reply/.test(circle.text) && circleMs < 1500, [circle && circle.text, circleMs]);
  check('...and A still gets B\'s answer', ayse.items.some((i) => i.kind === 'agent' && /my part is done/.test(i.text)));

  // ---- cards and automatic approval: never from an agent, on either computer
  let answered = null;
  const careful = wb.openChat('Temkinli Tarık', { cwd: shop, brain: async (text, self) => { answered = await self.askPermission('Run rm -rf build', [{ id: 'o1', label: 'Allow', kind: 'allow_once' }, { id: 'o2', label: 'Always', kind: 'allow_always' }]); return `ran with ${answered}`; } });
  await until(() => (wa.machines.list()[0].chats || []).some((x) => x.nickname === 'Temkinli Tarık'));
  careful.send('clean the build');
  await until(() => careful.state === 'permission');
  const item = careful.items.find((i) => i.kind === 'permission').id;
  const byHand = rawLink(recep.chatToken, { socket: A.sock });
  const cardByAgent = await byHand.call('permission.answer', { chat: 'Desktop:Tarık', item, option: 'o1' }).catch((e) => e);
  const autoByAgent = await byHand.call('chat.autoApprove', { chat: 'Desktop:Tarık', on: true }).catch((e) => e);
  byHand.close();
  check('an agent cannot answer a card on the other computer', cardByAgent instanceof Error && /agents cannot/.test(cardByAgent.message), String(cardByAgent.message));
  check('an agent cannot turn on automatic approval there', autoByAgent instanceof Error && !careful.autoApprove, String(autoByAgent.message));
  // B's agent, by hand on B, toward A's chats: the same.
  const fromB = rawLink(temel.chatToken, { socket: B.sock });
  const cardBA = await fromB.call('permission.answer', { chat: 'Laptop:Recep', item: 'x', option: 'y' }).catch((e) => e);
  fromB.close();
  check('...nor from the desktop toward the laptop', cardBA instanceof Error && /agents cannot/.test(cardBA.message));
  // The user, from the laptop's tab: "allow always" is refused there, "allow once" goes.
  const keyTarik = wa.machines.list()[0].chats.find((x) => x.nickname === 'Temkinli Tarık').key;
  const always = await wa.machines.request('post', { key: keyTarik, msg: { type: 'decide', item, option: 'o2' } });
  check('"allow always" from another computer is refused by the target\'s window', !always.ok && /allow once/.test(always.error) && careful.state === 'permission', always);
  const once = await wa.machines.request('post', { key: keyTarik, msg: { type: 'decide', item, option: 'o1' } });
  await until(() => answered === 'o1');
  check('"allow once" from the laptop\'s tab answers the card on the desktop', once.ok && answered === 'o1', once);
  check('...with the laptop\'s name in the desktop window\'s log', wb.logs.some((l) => /computer action/.test(l) && /Laptop/.test(l)));

  // ---- starting an agent on the other computer
  wb.startedBrain = async (text) => (/Say hi/.test(text) ? 'hi from the desktop' : 'ok');
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const started = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: shop, prompt: 'Say hi', wait: true });
  const child = started.ok && [...wb.open.values()].find((s) => s.nickname === started.data.nickname);
  check('an agent starts on the desktop with its account in its project, and the first reply comes back', started.ok && child && child.cwd === shop && started.data.status === 'replied' && /hi from the desktop/.test(started.data.reply) && started.data.machine.name === 'Desktop', started);
  check('...with a notice of who started it, from where, and with which account', child && child.items.some((i) => i.kind === 'notice' && i.text === 'Started by Deli Recep (Laptop) with Claude Code · Work.'), child && child.items.filter((i) => i.kind === 'notice').map((i) => i.text));
  check('...its turns are counted with the laptop\'s name (the token log\'s by)', child && child.remoteBy && child.remoteBy.name === 'Laptop');
  // The model, effort and mode go to the other computer and are set there before the first message.
  wb.startedOptions = [{ id: 'model', category: 'model', current: 'sonnet', choices: [{ value: 'sonnet', name: 'Sonnet' }, { value: 'opus', name: 'Opus' }] }];
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const onModel = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: shop, model: 'opus' });
  const onModelChat = onModel.ok && [...wb.open.values()].find((s) => s.nickname === onModel.data.nickname);
  check('start_agent with a model on the other computer: set there, said back, no warning', onModel.ok && onModelChat && onModelChat.options[0].current === 'opus' && onModel.data.options.model === 'opus' && !onModel.data.warning, onModel);
  // An older Faustian there takes no options and says nothing of them: the caller is warned.
  const answer = wb.agentLink.answer;
  wb.agentLink.answer = async (m) => { const r = await answer(m); if (m.kind === 'startAgent' && r.ok) { delete r.data.options; } return r; };
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const older = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: shop, model: 'opus' });
  wb.agentLink.answer = answer;
  check('...on an older Faustian there: started, with a warning that the model was not applied', older.ok && /older Faustian that did not apply model/.test(older.data.warning || ''), older);
  delete wb.startedOptions;
  // Account groups hold across computers: the laptop's agent says its account's group.
  wa.accounts.find((x) => x.id === recep.account.id).group = 'İş';
  wb.accounts.find((x) => x.label === 'Work').group = 'Şahsi';
  await chatsRead(wa);
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const otherGroup = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: shop });
  check('an account of another group on the other computer: refused', !otherGroup.ok && /is in the group "Şahsi" and your account is in the group "İş"/.test(otherGroup.text), otherGroup.text);
  wb.accounts.find((x) => x.label === 'Work').group = 'iş';
  const sameGroup = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: shop });
  check('...and of the same group: started', sameGroup.ok, sameGroup.text);
  delete wa.accounts.find((x) => x.id === recep.account.id).group;
  delete wb.accounts.find((x) => x.label === 'Work').group;
  await chatsRead(wa);
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const notThere = await a.call('start_agent', { machine: 'Desktop', account: 'Work', folder: B.home });
  check('an agent may start agents there only in a known project', !notThere.ok && /known projects/.test(notThere.text), notThere.text);
  const noAccount = await a.call('start_agent', { machine: 'Desktop', account: 'Nobody', folder: shop });
  check('an account the desktop does not have is refused', !noAccount.ok && /no account named/.test(noAccount.text));
  await chatsRead(wb);
  const grandchild = await child.mcp().call('start_agent', { account: 'Work', folder: shop });
  check('an agent started by another computer\'s agent starts none', !grandchild.ok && /cannot start agents/.test(grandchild.text), grandchild.text);
  // Without waiting: the reply comes back into the starting chat as a new message.
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const before = recep.items.length;
  const fire = await a.call('start_agent', { machine: 'Desktop', account: 'acc-claude', folder: shop, prompt: 'Say hi again' });
  await until(() => recep.items.slice(before).some((i) => i.kind === 'user' && /hi from the desktop|ok/.test(i.text) && / \(Desktop\) → Deli Recep$/.test(i.label || '')), 8000);
  check('started without waiting, the reply comes to the starting chat with the computer in its label', fire.ok && recep.items.slice(before).some((i) => / \(Desktop\) → Deli Recep$/.test(i.label || '')), recep.items.slice(before).map((i) => i.label));
  // From a window (New Agent with "Report back here"): the reply comes to the chosen chat.
  const cli = link.connect({ name: 'test', reconnect: false, socket: A.sock });
  const keyRecep = (await cli.call('chats.list')).find((x) => x.nickname === 'Deli Recep').key;
  const before2 = recep.items.length;
  const fromWindow = await wa.machines.request('call', { machine: 'Desktop', callOp: 'agent.start', args: { account: 'acc-claude', folder: shop, prompt: 'Say hi please', reportTo: keyRecep } });
  await until(() => recep.items.slice(before2).some((i) => /hi from the desktop/.test(i.text || '')), 8000);
  check('New Agent on the desktop with "Report back here": the reply comes to the laptop\'s chat', fromWindow.ok && recep.items.slice(before2).some((i) => /hi from the desktop/.test(i.text || '')), fromWindow);

  // ---- what crosses about accounts: the accounts and their usage need Start (decision 3)
  const steerOnly = await wb.machines.request('call', { machine: 'Laptop', callOp: 'accounts.list', args: {} });
  check('with Steer, the other computer gives no accounts and no usage', !steerOnly.ok && /accounts.list needs start/.test(steerOnly.error || ''), steerOnly);
  const accounts = await cli.call('accounts.list', { machine: 'Desktop' });
  check('accounts of the desktop: label, tool, usage left; never a folder', accounts.length === 2 && accounts[0].usage.length === 1 && accounts[0].canStart && !JSON.stringify(accounts).includes('SECRET-DIR') && !('directory' in accounts[0]), accounts);

  // ---- files, read-only, with the deny list
  temel.items.push({ id: 'k1', kind: 'tool', title: 'Read', toolKind: 'read', status: 'completed', locations: [{ path: path.join(B.home, '.ssh', 'id_ed25519') }], diffs: [] });
  const notes = await cli.call('file.read', { chat: 'Desktop:Temel', path: 'notes.md' });
  check('file.read gives a text file of the chat\'s folder', notes.kind === 'markdown' && /ship it/.test(notes.text), notes);
  const env = await cli.call('file.read', { chat: 'Desktop:Temel', path: '.env' }).catch((e) => e);
  check('.env is refused', env instanceof Error && /denied/.test(env.message), String(env.message));
  const key = await cli.call('file.read', { chat: 'Desktop:Temel', path: path.join(B.home, '.ssh', 'id_ed25519') }).catch((e) => e);
  check('~/.ssh/id_ed25519 is refused even when the chat named it', key instanceof Error && /denied/.test(key.message), String(key.message));
  const outside = await cli.call('file.read', { chat: 'Desktop:Temel', path: path.join(B.home, 'elsewhere.txt') }).catch((e) => e);
  check('a file outside the chat\'s folder is refused', outside instanceof Error, String(outside.message));
  const big = await cli.call('file.read', { chat: 'Desktop:Temel', path: 'big.txt' }).catch((e) => e);
  check('a file over 2 MB is refused', big instanceof Error && /2 MB/.test(big.message), String(big.message));
  const listing = await cli.call('file.list', { chat: 'Desktop:Temel' });
  check('file.list lists the chat\'s folder without secrets', listing.entries.some((e) => e.name === 'notes.md') && listing.entries.some((e) => e.name === 'src' && e.dir) && !listing.entries.some((e) => e.name === '.env'), listing.entries.map((e) => e.name));
  const byAgentFile = await a.call('read_chat', { chat: 'Desktop:Temel' });
  check('agents read other computers\' chats, not their files (no file tool)', byAgentFile.ok && !(await a.tools()).some((n) => /file/.test(n)));
  const agentFile = await rawLink(recep.chatToken, { socket: A.sock }).call('file.read', { chat: 'Desktop:Temel', path: 'notes.md' }).catch((e) => e);
  check('file.read by an agent is refused', agentFile instanceof Error && /agents cannot/.test(agentFile.message), String(agentFile.message));
  check('the desktop logs each file read with its path and size', await until(() => /computer file.*notes\.md.*"bytes":\d+/.test(B.log())));
  const logs = A.log() + B.log() + wa.logs.join('\n') + wb.logs.join('\n');
  check('no log on either side has an account\'s folder, a key, .env content or a message', !/SECRET-DIR|SECRET-KEY|SECRET-ENV|six times seven/.test(logs));

  // ---- the outbox, while the desktop is away
  await wb.machines.request('access', { on: false });
  await until(() => !wa.machines.list()[0].online, 5000);
  check('the desktop is offline for the laptop', !wa.machines.list()[0].online);
  recep.autoRelays = 0; wa.agentLink.userWrote(recep);
  const queued = await a.call('send_message', { chat: 'Desktop:Temel', text: 'while you slept' });
  check('a message to an offline computer waits in the outbox', queued.ok && queued.data.status === 'outbox', queued);
  const cardOffline = await cli.call('permission.answer', { chat: 'Desktop:Tarık', item: 'x', option: 'o1' }).catch((e) => e);
  check('a permission answer typed then is refused: the desktop is offline', cardOffline instanceof Error && /Desktop is offline/.test(cardOffline.message), String(cardOffline.message));
  const keyTemel = wa.machines.list()[0].chats.find((x) => x.nickname === 'Varyemez Temel').key;
  const typed = await wa.machines.request('post', { key: keyTemel, msg: { type: 'send', text: 'typed while away' } });
  const typed2 = await wa.machines.request('post', { key: keyTemel, msg: { type: 'send', text: 'withdrawn one' } });
  const stopOffline = await wa.machines.request('post', { key: keyTemel, msg: { type: 'cancel' } });
  check('typing in the tab while away is kept; stopping is refused', typed.ok && typed.data.outbox && !stopOffline.ok && /offline/.test(stopOffline.error), [typed, stopOffline]);
  await until(() => wa.machines.list()[0].outbox.length === 3);
  check('the outbox is listed for the tab', wa.machines.list()[0].outbox.length === 3);
  const withdrawn = await wa.machines.request('withdraw', { oid: typed2.data.outbox });
  check('a waiting message can be withdrawn', withdrawn.ok);
  const count = (text) => temel.items.filter((i) => i.kind === 'user' && String(i.text || '').includes(text)).length;
  await wb.machines.request('access', { on: true });
  await wa.machines.request('dial', { machine: 'Desktop' });
  await until(() => count('while you slept') && count('typed while away'), 10000);
  await sleep(500);
  check('back again: each waiting message is delivered once', count('while you slept') === 1 && count('typed while away') === 1 && count('withdrawn one') === 0, temel.items.map((i) => String(i.text || '').slice(0, 30)));
  // The same id twice (a message resent across a reconnect) is delivered once.
  const theirTemel = keyTemel.slice(keyTemel.indexOf(':') + 1);
  const twice1 = await wa.machines.request('call', { machine: 'Desktop', callOp: 'chat.send', args: { chat: theirTemel, text: 'once only', oid: 'dup-1' } });
  const twice2 = await wa.machines.request('call', { machine: 'Desktop', callOp: 'chat.send', args: { chat: theirTemel, text: 'once only', oid: 'dup-1' } });
  await until(() => count('once only') > 0);
  check('a message sent twice with the same id is delivered once', twice1.ok && twice2.ok && twice2.data.status === 'duplicate' && count('once only') === 1, [twice1, twice2]);
  // An outbox message older than outboxHours is dropped, with a notice.
  await wa.machines.request('settings', { settings: { outboxHours: 0.0003 } });
  await wb.machines.request('access', { on: false });
  await until(() => !wa.machines.list()[0].online, 5000);
  await wa.machines.request('post', { key: keyTemel, msg: { type: 'send', text: 'too late' } });
  await sleep(1500);
  await wb.machines.request('access', { on: true });
  await wa.machines.request('dial', { machine: 'Desktop' });
  await until(() => wa.machines.list()[0].online, 10000);
  await until(() => wa.warnings.some((w) => /too late/.test(w)));
  check('an outbox message older than outboxHours is dropped, with a notice', count('too late') === 0 && wa.warnings.some((w) => /too late/.test(w)), wa.warnings);

  // ---- remote chat's tab: the update events reach the window part
  const updates = [];
  wa.machines.tab(keyTemel, (m) => updates.push(m));
  await wa.machines.request('follow', { key: keyTemel, on: true });
  temel.append({ kind: 'agent', text: 'a new line' });
  // The fake window sends updates only when asked; here the window code is real and FakeSession does not flush.
  await until(() => updates.some((u) => u.event === 'update'), 3000);
  check('a remote chat\'s tab gets its snapshot through the window part', updates.some((u) => u.event === 'update' && u.msg && u.msg.full), updates.map((u) => u.event));

  cli.close();
  const { passed, failed } = counts();
  console.log(`\nmachines agents: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
