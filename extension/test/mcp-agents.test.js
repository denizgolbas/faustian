// Agents talking through the Faustian MCP server, end to end: a real hub, two windows made of the
// real window code, stub agents that call the `faustian` tools through mcp-server/server.js with
// their chats' tokens, and an outside client. Covers asking and waiting (in one window and across
// two), replies longer than the wait, the hop counter shared with `@Name:` lines, circles, caps,
// reach, starting agents, stopping, permission questions, labels, and what is logged.
// Run: node test/mcp-agents.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-agents-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow, mcpClient, rawLink } = require('./fakes');

const SECRET = 'SECRET-TEXT-7731';
const until = async (fn, ms = 5000) => { for (let i = 0; i < ms / 50; i++) { if (fn()) { return true; } await sleep(50); } return !!fn(); };
const labelled = (session, label) => session.items.filter((i) => i.kind === 'user' && i.label === label);
/** The user writes to a chat: its counter and caps start again (chatAction does both). */
const userWrites = (win, session) => { session.autoRelays = 0; win.agentLink.userWrote(session); };

async function main() {
  fs.mkdirSync(path.join(HOME, 'proj'), { recursive: true });
  fs.mkdirSync(path.join(HOME, 'other'), { recursive: true });
  // The hub's clock a little behind the windows', as two processes' clocks can be on Windows.
  // NODE_OPTIONS reads a backslash in quotes as an escape: the path goes with forward slashes, which
  // Node takes on Windows too (D:\a\… would arrive as D:a…).
  const behind = path.join(__dirname, 'fixtures', 'clock-behind.js').replace(/\\/g, '/');
  const hub = await startHub({ NODE_OPTIONS: `${process.env.NODE_OPTIONS || ''} --require "${behind}"`.trim() });
  const extra = [];
  process.on('exit', () => { for (const c of extra) { try { c.child.kill(); } catch { /* gone */ } } try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } });

  // Every chat here opens in the same folder: with faustian.mcp.sameWorkFree off, the questions
  // and caps below are the old ones (agents on the same work: test/mcp-same-work.test.js).
  const w1 = await fakeWindow('One', { 'faustian.mcp.sameWorkFree': false });
  const w2 = await fakeWindow('Two', { 'faustian.mcp.sameWorkFree': false });
  const recep = w1.openChat('Deli Recep');
  const temel = w1.openChat('Varyemez Temel', { brain: async (text) => (/six times seven/.test(text) ? 'Varyemez Temel says: 42' : 'ok') });
  const hasan = w2.openChat('Uzun Hasan', { account: w2.accounts[1], brain: async () => 'Hasan here: tests pass' });
  // Recep may message Temel (Talks With), as the chat menu sets it.
  w1.links.set(recep.id, new Set([temel.id]));
  await settle();
  const a = recep.mcp();

  // ---- asking and waiting, in one window
  const asked = await a.call('send_message', { chat: 'Temel', text: `What is six times seven? ${SECRET}`, wait: true });
  check('send_message with wait returns the reply in the same call', asked.ok && asked.data.status === 'replied' && /42/.test(asked.data.reply), asked);
  const inTemel = labelled(temel, 'Deli Recep → Varyemez Temel');
  check('the message shows in the target with the sender label', inTemel.length === 1 && /Message from Deli Recep \(Claude Code\)/.test(inTemel[0].text));
  check('the hop counter goes with the message', recep.autoRelays === 1 && temel.autoRelays === 1, [recep.autoRelays, temel.autoRelays]);
  check('a reply waited for is not sent to the sender\'s chat as well', labelled(recep, 'Varyemez Temel → Deli Recep').length === 0);

  // ---- across two windows
  const across = await a.call('send_message', { chat: 'Uzun Hasan', text: 'Run the tests', wait: true });
  check('the same across two windows', across.ok && across.data.reply === 'Hasan here: tests pass' && across.data.chat.endsWith(`:${hasan.id}`), across);
  check('the label in the other window', labelled(hasan, 'Deli Recep → Uzun Hasan').length === 1);

  // ---- a reply longer than the wait
  let slowGo = null;
  const slow = w1.openChat('Ağır Abi', { brain: () => new Promise((r) => { slowGo = () => r('slow answer'); }) });
  w1.links.get(recep.id).add(slow.id);
  await settle();
  userWrites(w1, recep);
  const pending = await a.call('send_message', { chat: 'Ağır Abi', text: 'Take your time', wait: true, timeoutSeconds: 1 });
  check('a reply not ready in time: pending with a messageId', pending.ok && pending.data.status === 'pending' && pending.data.messageId, pending);
  const later = a.call('wait_reply', { messageId: pending.data.messageId, timeoutSeconds: 10 });
  await sleep(300);
  slowGo();
  const got = await later;
  check('wait_reply brings the reply', got.ok && got.data.status === 'replied' && got.data.reply === 'slow answer', got);
  const again = await a.call('wait_reply', { messageId: pending.data.messageId });
  check('a reply stays for a later wait_reply', again.ok && again.data.reply === 'slow answer');
  const other = mcpClient({ FAUSTIAN_CHAT_TOKEN: temel.chatToken });
  extra.push(other);
  const notMine = await other.call('wait_reply', { messageId: pending.data.messageId });
  check('another chat cannot wait for someone else\'s message', !notMine.ok && /no such message/.test(notMine.text));
  // Without waiting: the reply comes to the sender's chat as a labelled message.
  const noWait = await a.call('send_message', { chat: 'Ağır Abi', text: 'No need to wait' });
  check('without wait: accepted at once', noWait.ok && ['delivered', 'queued'].includes(noWait.data.status) && noWait.data.messageId);
  await sleep(200);
  slowGo();
  check('without wait, the reply arrives in the sender\'s chat, labelled', await until(() => labelled(recep, 'Ağır Abi → Deli Recep').length === 1));
  check('...with the question and the reply', /You sent this message to Ağır Abi/.test(labelled(recep, 'Ağır Abi → Deli Recep')[0].text) && /slow answer/.test(labelled(recep, 'Ağır Abi → Deli Recep')[0].text));
  await until(() => recep.state === 'idle');

  // ---- stop
  const busy = await a.call('send_message', { chat: 'Ağır Abi', text: 'Long job' });
  await until(() => slow.state === 'running');
  const stopped = await a.call('stop', { chat: 'Ağır Abi' });
  check('stop ends the turn and gives the state after it', stopped.ok && stopped.data.state === 'idle', stopped);
  const afterStop = await a.call('wait_reply', { messageId: busy.data.messageId, timeoutSeconds: 2 });
  check('a stopped turn still answers the waiting message', afterStop.ok && afterStop.data.status === 'replied');

  // ---- one hop counter for @Name: lines and send_message
  userWrites(w1, recep);
  recep.autoRelays = 5; // as if five @Name: relays had gone since the user last wrote
  let sent = 0;
  let hopRefusal = null;
  for (let i = 0; i < 4; i++) { const r = await a.call('send_message', { chat: 'Temel', text: 'hop' }); if (r.ok) { sent++; } else { hopRefusal = r; } }
  check('the counter is shared: 3 more messages after 5 relays, then the user is asked; no answer refuses', sent === 3 && hopRefusal && /did not allow more automatic messages between agents after 8/.test(hopRefusal.text), [sent, hopRefusal && hopRefusal.text]);
  check('...asked in the window, by name and count', w1.questions.includes('Deli Recep has sent 8 messages to other agents without you. Let it continue?'), w1.questions);
  check('the chat says why', recep.items.some((i) => i.kind === 'notice' && /Stopped after 8 automatic messages/.test(i.text)));
  w1.answer = (text, buttons) => buttons.find((b) => b === 'Allow');
  const hopAllowed = await a.call('send_message', { chat: 'Temel', text: 'hop' });
  check('Allow lets it go on, and the count starts again', hopAllowed.ok && recep.autoRelays === 1, [hopAllowed.text, recep.autoRelays]);
  w1.answer = () => undefined;
  recep.autoRelays = 8;
  check('...asked again at the next 8, and refused without an answer', !(await a.call('send_message', { chat: 'Temel', text: 'hop' })).ok);
  userWrites(w1, recep);
  check('writing to the chat lets it go on', (await a.call('send_message', { chat: 'Temel', text: 'hop' })).ok);

  // Two agents told to keep messaging each other stop at 8.
  const pinger = (other) => async (text, self) => { await self.mcp().call('send_message', { chat: other, text: 'ping' }); return 'pinged'; };
  const ping = w1.openChat('Ping Ali', { brain: pinger('Pong Veli') });
  const pong = w1.openChat('Pong Veli', { brain: pinger('Ping Ali') });
  w1.links.set(ping.id, new Set([pong.id]));
  w1.links.set(pong.id, new Set([ping.id]));
  await settle();
  ping.send('start bouncing'); // the user's message starts it
  await sleep(6000);
  const bounced = w1.logs.filter((l) => /mcp message sent/.test(l) && /(Ping Ali|Pong Veli)/.test(l)).length;
  const before = bounced;
  await sleep(1500);
  const quiet = w1.logs.filter((l) => /mcp message sent/.test(l) && /(Ping Ali|Pong Veli)/.test(l)).length === before;
  check('two agents messaging each other stop', quiet && ping.autoRelays <= 8 && pong.autoRelays <= 8 && bounced >= 8, [bounced, ping.autoRelays, pong.autoRelays]);
  check('...and a chat says it stopped after 8', [ping, pong].some((s) => s.items.some((i) => i.kind === 'notice' && /after 8 automatic/.test(i.text))));
  for (const s of [ping, pong]) { s.brain = async () => 'resting'; }
  userWrites(w1, ping);
  check('writing to one lets them go on', (await ping.mcp().call('send_message', { chat: 'Pong Veli', text: 'again' })).ok);

  // ---- waiting in a circle
  let circle = null;
  let circleMs = 0;
  const ayse = w1.openChat('Akıllı Ayşe', { brain: async (text, self) => {
    if (!/^start/.test(text)) { return 'fine'; }
    const r = await self.mcp().call('send_message', { chat: 'Fatma', text: 'Need your part', wait: true, timeoutSeconds: 20 });
    return `Fatma said: ${r.data && r.data.reply}`;
  } });
  const fatma = w1.openChat('Fikri Fatma', { brain: async (text, self) => {
    await sleep(700); // the hub sees both chats running
    const t0 = Date.now();
    circle = await self.mcp().call('send_message', { chat: 'Ayşe', text: 'Which part?', wait: true });
    circleMs = Date.now() - t0;
    return 'my part is done';
  } });
  w1.links.set(ayse.id, new Set([fatma.id]));
  w1.links.set(fatma.id, new Set([ayse.id]));
  await settle();
  ayse.send('start the work');
  await until(() => ayse.items.some((i) => i.kind === 'agent' && /Fatma said/.test(i.text)), 15000);
  check('B asking A with wait while A waits for B is refused at once', circle && !circle.ok && /waiting for your reply/.test(circle.text) && circleMs < 1500, [circle && circle.text, circleMs]);
  check('...and A still gets B\'s answer', ayse.items.some((i) => i.kind === 'agent' && /my part is done/.test(i.text)));

  // ---- caps: at most 4 messages waiting for a reply
  userWrites(w1, recep);
  const holds = [];
  slow.brain = () => new Promise((r) => holds.push(() => r('done')));
  let accepted = 0;
  let capRefusal = null;
  for (let i = 0; i < 5; i++) { const r = await a.call('send_message', { chat: 'Ağır Abi', text: `job ${i}` }); if (r.ok) { accepted++; } else { capRefusal = r; } }
  check('past 4 messages waiting for a reply the user is asked; no answer refuses', accepted === 4 && capRefusal && /4 of your messages are still waiting/.test(capRefusal.text) && w1.questions.includes('Deli Recep has 4 messages still waiting for a reply. Let it send more?'), [accepted, capRefusal && capRefusal.text, w1.questions]);
  w1.answer = (text, buttons) => buttons.find((b) => b === 'Allow');
  const fifth = await a.call('send_message', { chat: 'Ağır Abi', text: 'job 5' });
  w1.answer = () => undefined;
  check('Allow lets a fifth go', fifth.ok, fifth.text);
  slow.brain = async () => 'done';
  while (holds.length) { holds.shift()(); await sleep(50); }
  await until(() => slow.state === 'idle' && !slow.queued.length);
  await until(() => recep.state === 'idle' && !recep.queued.length, 8000);

  // ---- reach: ask, linked, all
  w2.settings['faustian.mcp.agentReach'] = 'ask';
  const hatice = w2.openChat('Hamarat Hatice');
  const deniz = w2.openChat('Dalgın Deniz');
  await settle();
  userWrites(w1, recep);
  const listAsk = await a.call('list_chats');
  check('list_chats says whom an agent may message', listAsk.ok && listAsk.data.chats.find((x) => x.nickname === 'Hamarat Hatice').canMessage === 'ask' && listAsk.data.chats.find((x) => x.nickname === 'Varyemez Temel').canMessage === true);
  w2.answer = (text, buttons) => buttons.find((b) => b === 'Deny');
  const denied = await a.call('read_chat', { chat: 'Hatice' });
  check('an agent reaching an unlinked chat asks in that chat\'s window', w2.questions.some((q) => q === 'Deli Recep wants to message Hamarat Hatice. Allow?') && !w1.questions.some((q) => /wants to message/.test(q)), w2.questions);
  check('Deny refuses the call', !denied.ok && /did not allow/.test(denied.text), denied.text);
  w2.answer = (text, buttons) => buttons.find((b) => b === 'Allow');
  const allowed = await a.call('send_message', { chat: 'Hatice', text: 'hello', wait: true });
  check('Allow lets it through', allowed.ok && allowed.data.status === 'replied', allowed);
  const asks = w2.questions.length;
  await a.call('read_chat', { chat: 'Hatice' });
  check('once allowed, it is not asked again', w2.questions.length === asks);
  // In the same window, Allow links the two chats as the chat menu would.
  w1.settings['faustian.mcp.agentReach'] = 'ask';
  w1.answer = (text, buttons) => buttons.find((b) => b === 'Allow');
  const kemal = w1.openChat('Kurnaz Kemal');
  await settle();
  await a.call('read_chat', { chat: 'Kemal' });
  check('Allow in the same window links them', (w1.links.get(recep.id) || new Set()).has(kemal.id));
  w2.settings['faustian.mcp.agentReach'] = 'linked';
  w2.remote.chatsChanged();
  await settle();
  const before2 = w2.questions.length;
  const linkedOnly = await a.call('send_message', { chat: 'Deniz', text: 'hi' });
  check('reach "linked": refused without asking', !linkedOnly.ok && /linked chats only/.test(linkedOnly.text) && w2.questions.length === before2, linkedOnly.text);
  check('...and list_chats says so', (await a.call('list_chats')).data.chats.find((x) => x.nickname === 'Dalgın Deniz').canMessage === false);
  const own = await a.call('send_message', { chat: 'Deli Recep', text: 'me' });
  check('an agent cannot message its own chat', !own.ok);

  // ---- starting agents
  userWrites(w1, recep);
  w1.projects = [{ path: path.join(HOME, 'other') }];
  const started = await a.call('start_agent', { account: 'acc-codex', folder: recep.cwd, prompt: 'Say hi', wait: true });
  const child = started.ok && [...w1.open.values()].find((s) => s.nickname === started.data.nickname);
  check('start_agent opens a chat in the caller\'s folder and returns its first reply', started.ok && child && child.cwd === recep.cwd && started.data.status === 'replied', started);
  check('...with a notice of who started it and with which account', child && child.items.some((i) => i.kind === 'notice' && i.text === 'Started by Deli Recep with Codex · Home.'));
  check('...the first message labelled', child && labelled(child, `Deli Recep → ${child.nickname}`).length === 1);
  check('...and the two are linked both ways', child && w1.links.get(recep.id).has(child.id) && w1.links.get(child.id).has(recep.id));
  const elsewhere = await a.call('start_agent', { account: 'Home', folder: os.tmpdir() });
  check('not anywhere on disk', !elsewhere.ok && /own folder or a known project/.test(elsewhere.text));
  const inProject = await a.call('start_agent', { account: 'Home', folder: path.join(HOME, 'other') });
  check('in a known project', inProject.ok);
  w1.answer = () => undefined;
  const third = await a.call('start_agent', { account: 'Work', folder: '~/proj' });
  const fourth = await a.call('start_agent', { account: 'Work', folder: '~/proj' });
  check('at a fourth start the user is asked; no answer refuses', third.ok && !fourth.ok && /started 3 agents/.test(fourth.text) && w1.questions.includes('Deli Recep has started 3 agents. Let it start more?'), [third.text, fourth.text, w1.questions]);
  w1.answer = (text, buttons) => buttons.find((b) => b === 'Allow');
  const fourthAllowed = await a.call('start_agent', { account: 'Work', folder: '~/proj' });
  w1.answer = () => undefined;
  check('Allow starts the fourth', fourthAllowed.ok, fourthAllowed.text);
  await settle();
  const grandchild = await child.mcp().call('start_agent', { account: 'Work', folder: recep.cwd });
  check('an agent started by an agent asks the user before it starts one; no answer refuses', !grandchild.ok && /started by another agent/.test(grandchild.text) && w1.questions.some((q) => /was started by another agent and wants to start an agent itself\. Allow\?/.test(q)), [grandchild.text, w1.questions]);
  w1.answer = (text, buttons) => buttons.find((b) => b === 'Allow');
  const grandchildAllowed = await child.mcp().call('start_agent', { account: 'Work', folder: recep.cwd });
  check('...and Allow lets it', grandchildAllowed.ok, grandchildAllowed.text);
  await settle();
  // ---- a phone answers "Allow?": the question goes to the hub, and an answer from there counts
  // The hub takes 30 calls in 10 seconds from one client; the checks above have used most of them.
  await sleep(10500);
  userWrites(w1, recep);
  recep.mcpStarted = 3;
  const toHub = w1.remote.toHub;
  const sentAsks = [];
  w1.remote.toHub = (msg) => { if (msg && (msg.t === 'ask' || msg.t === 'askDone')) { sentAsks.push(msg); if (msg.t === 'ask') { setTimeout(() => w1.agentLink.answered(msg.id, true), 50); } } return toHub(msg); };
  const savedAnswer = w1.answer;
  w1.answer = () => new Promise(() => {}); // nobody at the computer
  const byPhone = await a.call('start_agent', { account: 'Work', folder: '~/proj' });
  w1.answer = savedAnswer;
  w1.remote.toHub = toHub;
  check('the question goes to the hub for the phones, with the buttons\' words', sentAsks.length >= 1 && sentAsks[0].t === 'ask' && /has started 3 agents/.test(sentAsks[0].text) && sentAsks[0].allow === 'Allow' && sentAsks[0].deny === 'Deny', JSON.stringify(sentAsks));
  check('Allow from a phone lets the agent go on with nobody at the computer', byPhone.ok, byPhone.text);
  check('...and the question is then taken off the phones', sentAsks.some((x) => x.t === 'askDone' && x.id === sentAsks[0].id));

  // ---- account groups: an agent starts agents only with accounts of its ownGroup group
  userWrites(w1, recep);
  const workAcc = w1.accounts.find((x) => x.id === 'acc-claude');
  const homeAcc = w1.accounts.find((x) => x.id === 'acc-codex');
  check('the test\'s agent runs on the Work account', recep.account.id === 'acc-claude', recep.account.id);
  workAcc.group = 'İş';
  homeAcc.group = 'Şahsi';
  const listedGroups = await a.call('list_accounts', {});
  check('list_accounts says each account\'s group', listedGroups.ok && listedGroups.data.accounts.find((x) => x.id === 'acc-claude').group === 'İş' && listedGroups.data.accounts.find((x) => x.id === 'acc-codex').group === 'Şahsi', listedGroups.text);
  const startsBefore = w1.open.size;
  const otherGroup = await a.call('start_agent', { account: 'acc-codex', folder: recep.cwd });
  check('an account of another group: the start is refused, naming both groups and what it may use', !otherGroup.ok && /is in the group "Şahsi" and your account is in the group "İş"/.test(otherGroup.text) && /Accounts you may use: Work\./.test(otherGroup.text) && w1.open.size === startsBefore, otherGroup.text);
  check('...and nobody is asked: it is the user\'s rule, not an amount', !w1.questions.some((q) => /Şahsi|group/i.test(q)));
  const ownGroup = await a.call('start_agent', { account: 'Work', folder: recep.cwd });
  check('an account of its ownGroup group starts', ownGroup.ok, ownGroup.text);
  const acrossGroups = await a.call('send_message', { chat: child.nickname, text: 'still there?', wait: true });
  check('agents of different groups still message each other', acrossGroups.ok && acrossGroups.data.status === 'replied', acrossGroups.text);
  homeAcc.group = ' iş ';
  check('a group\'s name is compared without case or outer spaces', (await a.call('start_agent', { account: 'acc-codex', folder: recep.cwd })).ok);
  userWrites(w1, recep);
  delete workAcc.group;
  homeAcc.group = 'Şahsi';
  const fromNone = await a.call('start_agent', { account: 'acc-codex', folder: recep.cwd });
  check('accounts with no group are a group of their own', !fromNone.ok && /your account is in no group/.test(fromNone.text), fromNone.text);
  delete homeAcc.group;
  check('with no groups set, any account starts, as before', (await a.call('start_agent', { account: 'acc-codex', folder: recep.cwd })).ok);
  await settle();
  w1.settings['faustian.mcp.agentsMayStart'] = false;
  userWrites(w1, recep);
  const off = await a.call('start_agent', { account: 'Work', folder: recep.cwd });
  check('faustian.mcp.agentsMayStart off', !off.ok && /agentsMayStart/.test(off.text));

  // ---- permission questions
  let answered = null;
  const careful = w1.openChat('Temkinli Tarık', { brain: async (text, self) => {
    answered = await self.askPermission('Run rm -rf build', [{ id: 'o1', label: 'Allow', kind: 'allow_once' }, { id: 'o2', label: 'Always Allow', kind: 'allow_always' }, { id: 'o3', label: 'Reject', kind: 'reject_once' }]);
    return `ran with ${answered}`;
  } });
  w1.links.get(recep.id).add(careful.id);
  await settle();
  careful.send('clean the build');
  await until(() => careful.state === 'permission');
  const item = careful.items.find((i) => i.kind === 'permission').id;
  const byHand = rawLink(recep.chatToken);
  const handAnswer = await byHand.call('permission.answer', { chat: 'Tarık', item, option: 'o1' }).catch((e) => e);
  check('the hub refuses permission.answer sent by hand with a chat token', handAnswer instanceof Error && /agents cannot/.test(handAnswer.message), String(handAnswer.message));
  byHand.close();
  check('...and the question is still open', careful.state === 'permission' && !careful.items.find((i) => i.id === item).decision);

  // An outside client: default grants first.
  const made = await w1.remote.hubRequest({ t: 'mcpClients', op: 'add', name: 'Claude Desktop' });
  const desktop = mcpClient({ FAUSTIAN_MCP_TOKEN: made.data.token });
  extra.push(desktop);
  check('an outside client without the permissions grant is not offered answer_permission', !(await desktop.tools()).includes('answer_permission'));
  const noGrant = await desktop.call('answer_permission', { chat: 'Tarık', item, option: 'o1' });
  check('...and is refused when it calls it anyway', !noGrant.ok && /permissions grant/.test(noGrant.text));
  await w1.remote.hubRequest({ t: 'mcpClients', op: 'update', client: made.data.id, grants: { permissions: true } });
  const page = await desktop.call('read_chat', { chat: 'Tarık' });
  check('the client reads the open question', page.ok && page.data.permission && page.data.permission.id === item);
  const always = await desktop.call('answer_permission', { chat: 'Tarık', item, option: 'o2' });
  check('"allow always" is never offered to a client', !always.ok && /only "allow once" and "reject"/.test(always.text), always.text);
  const once = await desktop.call('answer_permission', { chat: 'Tarık', item, option: 'o1' });
  check('a client with the permissions grant allows once', once.ok && once.data.kind === 'allow_once' && await until(() => answered === 'o1'), once);

  // Messages from an outside client: its name as given in Faustian, and automatic chats.
  const fromClient = await desktop.call('send_message', { chat: 'Temel', text: 'From the desk', wait: true });
  check('a client\'s message is labelled with the name given in Faustian', fromClient.ok && labelled(temel, 'Claude Desktop (MCP)').length === 1, fromClient);
  const auto = w1.openChat('Hızlı Hüsnü');
  auto.autoApprove = true;
  await settle();
  const toAuto = await desktop.call('send_message', { chat: 'Hüsnü', text: 'do it' });
  check('a client cannot message a chat in automatic approval without autoChats', !toAuto.ok && /autoChats/.test(toAuto.text));
  auto.autoApprove = false;
  auto.options = [{ id: 'mode', category: 'mode', current: 'bypassPermissions', choices: [] }];
  const toMode = await desktop.call('send_message', { chat: 'Hüsnü', text: 'do it' });
  check('...nor one in an automatic mode', !toMode.ok && /autoChats/.test(toMode.text));
  await w1.remote.hubRequest({ t: 'mcpClients', op: 'update', client: made.data.id, grants: { autoChats: true } });
  check('with autoChats it may', (await desktop.call('send_message', { chat: 'Hüsnü', text: 'do it' })).ok);
  const clientStart = await desktop.call('start_agent', { account: 'Work', folder: path.join(HOME, 'proj') });
  check('start_agent needs the start grant', !clientStart.ok && /start grant/.test(clientStart.text));

  // Removing a client cuts it off within a second.
  const listedClients = await w1.remote.hubRequest({ t: 'mcpClients', op: 'list' });
  check('the client list shows it online, without the token or its hash', listedClients.ok && listedClients.data[0].online >= 1 && !JSON.stringify(listedClients.data).includes(made.data.token) && !('hash' in listedClients.data[0]));
  // A call of the client still on its way when it is removed is told so, not "Faustian is not running".
  slow.brain = () => new Promise(() => {});
  const inFlight = rawLink(made.data.token);
  const held = inFlight.call('chat.send', { chat: 'Ağır Abi', text: 'held', wait: true, timeoutSeconds: 20 }).then(() => null, (e) => e);
  await until(() => slow.state === 'running');
  await w1.remote.hubRequest({ t: 'mcpClients', op: 'remove', client: made.data.id });
  const heldError = await held;
  check('a call on its way when its client is removed: "not connected"', heldError && heldError.code === 'NOT_CONNECTED' && /not connected/.test(heldError.message), heldError && `${heldError.code} ${heldError.message}`);
  inFlight.close();
  slow.cancel();
  const t0 = Date.now();
  const cut = await desktop.call('list_chats');
  check('removing a client cuts it off within a second', !cut.ok && /not connected/.test(cut.text) && Date.now() - t0 < 1000, cut.text);

  // ---- a chat closing while someone waits for its reply
  userWrites(w1, recep);
  const waiting = a.call('send_message', { chat: 'Ağır Abi', text: 'never answered', wait: true, timeoutSeconds: 20 });
  await until(() => slow.state === 'running');
  w1.closeChat(slow);
  const closedReply = await waiting;
  check('a chat closed while a message waits: the caller is told', closedReply.ok && closedReply.data.status === 'closed', closedReply);

  // ---- a chat that cannot take the message after all (its agent could not be woken)
  const broken = w1.openChat('Kırık Kemal', { brain: async () => 'never' });
  broken.refuse = 'the chat could not be woken';
  await sleep(400);
  userWrites(w1, recep);
  const failedReply = await a.call('send_message', { chat: 'Kırık Kemal', text: 'hello?', wait: true, timeoutSeconds: 5 });
  check('a message a chat could not take after all (a failed wake): the caller is told why, not left waiting', failedReply.ok && failedReply.data.status === 'failed' && /could not be woken/.test(failedReply.data.note), failedReply);

  // ---- what is logged
  await sleep(300);
  const hubLog = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  const windowLogs = [...w1.logs, ...w2.logs].join('\n');
  check('the window log records calls', /mcp message sent/.test(windowLogs) && /mcp message in/.test(windowLogs) && /mcp agent started/.test(windowLogs));
  check('the hub log records clients connecting and refusals', /mcp client connected/.test(hubLog) && /refused/.test(hubLog));
  check('no message text in any log', !hubLog.includes(SECRET) && !windowLogs.includes(SECRET) && !hubLog.includes('six times seven') && !windowLogs.includes('From the desk'));
  const tokens = [made.data.token, recep.chatToken, temel.chatToken];
  check('no token in any log', tokens.every((x) => !hubLog.includes(x) && !windowLogs.includes(x)));

  const { passed, failed } = counts();
  console.log(`\nmcp agents: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
