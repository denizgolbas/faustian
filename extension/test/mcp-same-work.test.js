// Agents on the same work (faustian.mcp.sameWorkFree, on by default), end to end: a real hub, windows
// made of the real window code, stub agents calling the `faustian` tools with their chats' tokens.
// Covers chats in the same folder (no question, no cap), bound to the same work-item project, a
// chain of starts, chats of different folders (still asked, one grouped question per pair or
// starter, Deny kept, Always allow remembered), the setting off (the old questions), and the guard
// against loops (held, one note), also for a whole work group's starts. Run: node test/mcp-same-work.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-samework-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow } = require('./fakes');

const until = async (fn, ms = 5000) => { for (let i = 0; i < ms / 50; i++) { if (fn()) { return true; } await sleep(50); } return !!fn(); };
const userWrites = (win, session) => { session.autoRelays = 0; win.agentLink.userWrote(session); };
const asked = (win, re) => win.questions.filter((q) => re.test(q)).length;
/** The hub takes 30 calls in 10 seconds from one client: a pause before the next batch. */
const breathe = () => sleep(10500);

async function main() {
  for (const dir of ['proj/web', 'shop', 'far/one', 'far/two', 'known', 'old', 'crew/api']) { fs.mkdirSync(path.join(HOME, dir), { recursive: true }); }
  const hub = await startHub();
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing */ } });

  // The default reach (`ask`), so every question that is still asked shows.
  const w1 = await fakeWindow('One', { 'faustian.mcp.agentReach': 'ask' });
  const buttons = [];
  w1.answer = (text, b) => { buttons.push(b); return undefined; };

  // ---- the same folder: no question, no cap
  const recep = w1.openChat('Deli Recep', { cwd: path.join(HOME, 'proj') });
  const temel = w1.openChat('Varyemez Temel', { cwd: path.join(HOME, 'proj', 'web'), brain: async () => 'Temel: done' });
  await settle();
  const a = recep.mcp();
  check('the setting is on by default and goes to the hub', w1.agentLink.settings().sameWorkFree === true);
  const list = await a.call('list_chats');
  const temelRow = list.ok && list.data.chats.find((x) => x.nickname === 'Varyemez Temel');
  check('list_chats: a chat in a folder inside one\'s own may be messaged, marked as the same work', temelRow && temelRow.canMessage === true && temelRow.sameWork === 'folder', temelRow);
  const read = await a.call('read_chat', { chat: 'Temel' });
  check('read_chat of an unlinked chat in the same folder: no question', read.ok && w1.questions.length === 0, [read.text, w1.questions]);
  const sent = await a.call('send_message', { chat: 'Temel', text: 'Build the page', wait: true });
  check('send_message with wait: the reply, no question', sent.ok && sent.data.reply === 'Temel: done' && w1.questions.length === 0, sent.text);
  check('...and the two are not linked behind the user\'s back', !(w1.links.get(recep.id) || new Set()).has(temel.id));
  const waited = await a.call('wait_reply', { messageId: sent.data.messageId });
  check('wait_reply: no question', waited.ok && waited.data.status === 'replied' && w1.questions.length === 0);
  let slowGo = null;
  temel.brain = () => new Promise((r) => { slowGo = () => r('late'); });
  await a.call('send_message', { chat: 'Temel', text: 'Long job' });
  await until(() => temel.state === 'running');
  const stopped = await a.call('stop', { chat: 'Temel' });
  check('stop: no question', stopped.ok && stopped.data.state === 'idle' && w1.questions.length === 0, stopped.text);
  temel.brain = async () => 'ok';
  if (slowGo) { slowGo(); }
  // Past every usual amount at once: 8 hops, 30 messages in the hour, 4 waiting for a reply.
  recep.autoRelays = 8;
  recep.mcpSent = Array.from({ length: 30 }, () => Date.now());
  const holds = [];
  temel.brain = () => new Promise((r) => holds.push(() => r('ok')));
  let free = 0;
  for (let i = 0; i < 8; i++) { if ((await a.call('send_message', { chat: 'Temel', text: `job ${i}` })).ok) { free++; } }
  check('no cap: past the hop counter, the hourly cap and 4 waiting, every message goes without a question', free === 8 && w1.questions.length === 0, [free, w1.questions]);
  check('...and the hop counter is left for agents of other work', recep.autoRelays === 8, recep.autoRelays);
  temel.brain = async () => 'ok';
  while (holds.length) { holds.shift()(); await sleep(30); }
  await until(() => temel.state === 'idle' && !temel.queued.length, 8000);

  // ---- starting agents in its own folder: no question
  await breathe();
  userWrites(w1, recep);
  recep.mcpStarted = 3;
  const child = await a.call('start_agent', { account: 'Work', folder: recep.cwd });
  check('start_agent in its own folder past 3 starts: no question', child.ok && w1.questions.length === 0, [child.text, w1.questions]);
  await settle();
  const kid = [...w1.open.values()].find((s) => s.nickname === child.data.nickname);
  const grand = await kid.mcp().call('start_agent', { account: 'Work', folder: kid.cwd });
  check('an agent started by an agent starts one in its folder without the question', grand.ok && w1.questions.length === 0, [grand.text, w1.questions]);

  // ---- a chain of starts: the starter and its grandchild in another folder are the same work
  w1.projects = [{ path: path.join(HOME, 'known') }];
  w1.answer = (text, b) => { buttons.push(b); return b.find((x) => x === 'Allow'); };
  const far = await kid.mcp().call('start_agent', { account: 'Work', folder: path.join(HOME, 'known') });
  check('a start in another folder (a known project) is still asked, once', far.ok && w1.questions.length === 1 && /wants to start an agent itself/.test(w1.questions[0]), [far.text, w1.questions]);
  check('...offering Always allow', buttons.length && buttons[buttons.length - 1].includes('Always allow'), buttons);
  w1.answer = (text, b) => { buttons.push(b); return undefined; };
  await settle();
  const chain = (await a.call('list_chats')).data.chats.find((x) => x.nickname === far.data.nickname);
  check('the first agent and the one its child started elsewhere: the same work through the chain', chain && chain.canMessage === true && chain.sameWork === 'started', chain);
  const toGrand = await a.call('read_chat', { chat: far.data.nickname });
  check('...read without a question', toGrand.ok && w1.questions.length === 1, toGrand.text);

  // ---- the same work-item project, in different folders
  await breathe();
  const made = await w1.remote.call('project.create', { folder: path.join(HOME, 'shop'), title: 'Shop', goal: 'Sell shoes.' });
  check('a work-item project', made.ok, made.error);
  const items = await w1.remote.call('items.create', { project: made.data.id, items: [{ title: 'Cart' }, { title: 'Search' }] });
  const [cart, search] = items.data.items;
  const hasan = w1.openChat('Uzun Hasan', { cwd: path.join(HOME, 'far', 'one') });
  const hatice = w1.openChat('Hamarat Hatice', { cwd: path.join(HOME, 'far', 'two') });
  hasan.sessionId = 'S-hasan';
  hatice.sessionId = 'S-hatice';
  w1.remote.chatsChanged();
  await w1.remote.call('item.bind', { project: made.data.id, item: cart.id, sessionId: 'S-hasan', nickname: 'Uzun Hasan', role: 'worker' });
  await w1.remote.call('item.bind', { project: made.data.id, item: search.id, sessionId: 'S-hatice', nickname: 'Hamarat Hatice', role: 'worker' });
  await settle();
  const h = hasan.mcp();
  const projRow = (await h.call('list_chats')).data.chats.find((x) => x.nickname === 'Hamarat Hatice');
  check('chats bound to items of the same project: the same work', projRow && projRow.canMessage === true && projRow.sameWork === 'project', projRow);
  const projMsg = await h.call('send_message', { chat: 'Hatice', text: 'Which API?', wait: true });
  check('...message without a question', projMsg.ok && projMsg.data.status === 'replied' && w1.questions.length === 1, [projMsg.text, w1.questions]);

  // ---- different folders, no project: still asked, one grouped question per pair
  const ali = w1.openChat('Çalışkan Ali', { cwd: path.join(HOME, 'far', 'one') });
  const veli = w1.openChat('Sessiz Veli', { cwd: path.join(HOME, 'far', 'two') });
  await settle();
  const c = ali.mcp();
  check('list_chats: another folder is still "ask"', (await c.call('list_chats')).data.chats.find((x) => x.nickname === 'Sessiz Veli').canMessage === 'ask');
  let release = null;
  w1.answer = (text, b) => { buttons.push(b); return new Promise((r) => { release = () => r(undefined); }); };
  const before = asked(w1, /wants to message Sessiz Veli/);
  const burst = [c.call('send_message', { chat: 'Veli', text: 'one' }), c.call('send_message', { chat: 'Veli', text: 'two' }), c.call('read_chat', { chat: 'Veli' }), c.call('stop', { chat: 'Veli' })];
  await until(() => release);
  await sleep(300);
  release();
  const burstDone = await Promise.all(burst);
  check('four calls at once to a chat of another folder: one question', asked(w1, /wants to message Sessiz Veli/) === before + 1 && burstDone.every((r) => !r.ok), [w1.questions, burstDone.map((r) => r.text)]);
  check('...with Always allow among its buttons', buttons[buttons.length - 1].join() === 'Allow,Always allow,Deny', buttons[buttons.length - 1]);
  w1.answer = (text, b) => { buttons.push(b); return undefined; };
  const again = await c.call('send_message', { chat: 'Veli', text: 'three' });
  check('a Deny (or no answer) is kept: the next call is refused without a new question', !again.ok && /did not allow/.test(again.text) && asked(w1, /wants to message Sessiz Veli/) === before + 1, again.text);
  userWrites(w1, ali);
  w1.answer = (text, b) => { buttons.push(b); return b.find((x) => x === 'Allow'); };
  const once = await c.call('send_message', { chat: 'Veli', text: 'four', wait: true });
  check('after the user writes to the chat it is asked again; Allow lets it', once.ok && asked(w1, /wants to message Sessiz Veli/) === before + 2, once.text);
  check('...Allow does not link them', !(w1.links.get(ali.id) || new Set()).has(veli.id));
  await c.call('read_chat', { chat: 'Veli' });
  check('...and lets the pair go on without asking again', asked(w1, /wants to message Sessiz Veli/) === before + 2);
  // Their caps still count, with one grouped question for the chat.
  ali.autoRelays = 8;
  let capRelease = null;
  w1.answer = (text, b) => { buttons.push(b); return new Promise((r) => { capRelease = () => r(b.find((x) => x === 'Always allow')); }); };
  const capsBefore = asked(w1, /Çalışkan Ali has sent/);
  const capBurst = [c.call('send_message', { chat: 'Veli', text: 'five' }), c.call('send_message', { chat: 'Veli', text: 'six' }), c.call('send_message', { chat: 'Veli', text: 'seven' })];
  await until(() => capRelease);
  await sleep(300);
  capRelease();
  const capDone = await Promise.all(capBurst);
  check('past the hop counter with another folder: one question for three messages', asked(w1, /Çalışkan Ali has sent/) === capsBefore + 1 && capDone.every((r) => r.ok), [w1.questions, capDone.map((r) => r.text)]);
  ali.autoRelays = 8;
  w1.answer = (text, b) => { buttons.push(b); return undefined; };
  const afterAlways = await c.call('send_message', { chat: 'Veli', text: 'eight' });
  check('...Always allow frees that pair from the caps', afterAlways.ok && asked(w1, /Çalışkan Ali has sent/) === capsBefore + 1, afterAlways.text);

  // Always allow on the reach question links the pair, which then is the same work.
  await breathe();
  const kemal = w1.openChat('Kurnaz Kemal', { cwd: path.join(HOME, 'old') });
  await settle();
  w1.answer = (text, b) => { buttons.push(b); return b.find((x) => x === 'Always allow'); };
  const always = await c.call('read_chat', { chat: 'Kemal' });
  check('Always allow on reaching a chat links the two', always.ok && (w1.links.get(ali.id) || new Set()).has(kemal.id), always.text);
  await settle();
  check('...and the pair is the same work from then on', (await c.call('list_chats')).data.chats.find((x) => x.nickname === 'Kurnaz Kemal').sameWork === 'linked');

  // Starting agents in another folder: one grouped question for the starter; Always allow keeps the folder.
  userWrites(w1, ali);
  w1.projects = [{ path: path.join(HOME, 'known') }];
  ali.mcpStarted = 3;
  w1.answer = (text, b) => { buttons.push(b); return b.find((x) => x === 'Always allow'); };
  const startsBefore = asked(w1, /Çalışkan Ali has started/);
  const st1 = await c.call('start_agent', { account: 'Work', folder: path.join(HOME, 'known') });
  check('a fourth start in another folder is asked once', st1.ok && asked(w1, /Çalışkan Ali has started/) === startsBefore + 1, st1.text);
  check('...and Always allow keeps that folder', fs.existsSync(path.join(HOME, '.faustian', 'mcp-always.json')) && JSON.parse(fs.readFileSync(path.join(HOME, '.faustian', 'mcp-always.json'), 'utf8')).folders.includes(path.join(HOME, 'known')));
  ali.mcpStarted = 3;
  w1.answer = (text, b) => { buttons.push(b); return undefined; };
  const st2 = await c.call('start_agent', { account: 'Work', folder: path.join(HOME, 'known') });
  check('...so starts there are not asked again', st2.ok && asked(w1, /Çalışkan Ali has started/) === startsBefore + 1, st2.text);
  // The account groups stay the user's rule.
  w1.accounts[0].group = 'İş';
  w1.accounts[1].group = 'Şahsi';
  const otherGroup = await a.call('start_agent', { account: 'acc-codex', folder: recep.cwd });
  check('account groups still hold for agents on the same work', !otherGroup.ok && /group/.test(otherGroup.text), otherGroup.text);
  delete w1.accounts[0].group;
  delete w1.accounts[1].group;

  // ---- the loop guard: 200 an hour, then held, with one note
  await breathe();
  userWrites(w1, recep);
  const max = w1.agentLink.SAME_WORK_HOURLY;
  check('the guard is much higher than the old caps', max >= 200, max);
  recep.mcpSameSent = Array.from({ length: max - 1 }, () => Date.now());
  const last = await a.call('send_message', { chat: 'Temel', text: 'the last one' });
  check(`the ${max}th message in an hour still goes`, last.ok, last.text);
  const notesBefore = asked(w1, /looks like a loop/);
  const loops = [];
  for (let i = 0; i < 5; i++) { loops.push(await a.call('send_message', { chat: 'Temel', text: `loop ${i}` })); }
  check('past it the messages are held', loops.every((r) => !r.ok && /looks like a loop/.test(r.text)), loops.map((r) => r.text));
  check('...with one note for the user, not one per message', asked(w1, /looks like a loop/) === notesBefore + 1, w1.questions.filter((q) => /loop/.test(q)));
  check('...and the chat says why', recep.items.filter((i) => i.kind === 'notice' && /looks like a loop/.test(i.text)).length === 1);
  userWrites(w1, recep);
  check('writing to the chat lets it go on', (await a.call('send_message', { chat: 'Temel', text: 'go on' })).ok);
  recep.mcpSameSent = Array.from({ length: max }, () => Date.now());
  w1.answer = (text, b) => b.find((x) => x === 'Let it go on');
  const held = await a.call('send_message', { chat: 'Temel', text: 'held again' });
  await sleep(100);
  const goOn = await a.call('send_message', { chat: 'Temel', text: 'after the note' });
  check('...and so does the note\'s button', !held.ok && goOn.ok, [held.text, goOn.text]);
  w1.answer = () => undefined;
  recep.mcpSameStarts = Array.from({ length: w1.agentLink.SAME_WORK_STARTS }, () => Date.now());
  const startNotes = asked(w1, /started \d+ agents in the last hour/);
  const s1 = await a.call('start_agent', { account: 'Work', folder: recep.cwd });
  const s2 = await a.call('start_agent', { account: 'Work', folder: recep.cwd });
  check('starts in its own folder are held past the guard too, with one note', !s1.ok && !s2.ok && /looks like a loop/.test(s1.text) && asked(w1, /started \d+ agents in the last hour/) === startNotes + 1, [s1.text, s2.text]);

  // ---- a work group's cap: agents busy at once, and starts an hour across all its chats
  const crew = path.join(HOME, 'crew');
  const api = path.join(crew, 'api');
  w1.answer = () => undefined;
  const leyla = w1.openChat('Lider Leyla', { cwd: crew });
  const lale = w1.openChat('Lider Lale', { cwd: api });
  const busy = [];
  for (let i = 0; i < w1.agentLink.GROUP_RUNNING; i++) { const s = w1.openChat(`Meşgul ${i}`, { cwd: api, brain: () => new Promise(() => {}) }); s.send('work'); busy.push(s); }
  await settle();
  const L = leyla.mcp();
  const runNotes = () => asked(w1, /already busy on the work/);
  const r1 = await L.call('start_agent', { account: 'Work', folder: crew });
  check(`${w1.agentLink.GROUP_RUNNING} agents busy in the folder tree: a start into it is held`, !r1.ok && /already busy on this work/.test(r1.text) && runNotes() === 1, [r1.text, runNotes()]);
  const r2 = await lale.mcp().call('start_agent', { account: 'Work', folder: api });
  check('...also for another chat of the same work, with no second note and no question', !r2.ok && runNotes() === 1 && !w1.questions.some((q) => /Lider/.test(q) && /Allow\?/.test(q)), [r2.text, runNotes()]);
  check('...and the chat says why, once', leyla.items.filter((i) => i.kind === 'notice' && /already busy/.test(i.text)).length === 1);
  for (const s of busy) { s.cancel(); }
  await settle();
  check('when they finish, starts go again', (await L.call('start_agent', { account: 'Work', folder: crew })).ok);
  // Starts an hour: 30 across the group's chats (each under its own guard of 20), then held.
  const maxStarts = w1.agentLink.GROUP_STARTS;
  let made2 = 1;
  for (let i = 1; i < maxStarts / 2; i++) { if ((await L.call('start_agent', { account: 'Work', folder: crew })).ok) { made2++; } }
  const M = lale.mcp();
  for (let i = 0; i < maxStarts / 2; i++) { if ((await M.call('start_agent', { account: 'Work', folder: api })).ok) { made2++; } }
  check(`${maxStarts} starts into one work from two of its chats go`, made2 === maxStarts, made2);
  let goOnLater = null;
  w1.answer = (text, b) => (/runaway chain/.test(text) ? new Promise((r) => { goOnLater = () => r(b.find((x) => x === 'Let it go on')); }) : undefined);
  const chainNotes = () => asked(w1, /runaway chain/);
  await breathe();
  const over1 = await M.call('start_agent', { account: 'Work', folder: api });
  const over2 = await L.call('start_agent', { account: 'Work', folder: crew });
  check('the next start into that work is held, from any of its chats', !over1.ok && !over2.ok && /runaway chain/.test(over1.text) && /runaway chain/.test(over2.text), [over1.text, over2.text]);
  check('...with one note for the group, not one per start', chainNotes() === 1, w1.questions.filter((q) => /runaway/.test(q)));
  check('...offering "Let it go on" (Devam etsin)', typeof goOnLater === 'function');
  goOnLater();
  await sleep(100);
  const afterGoOn = await M.call('start_agent', { account: 'Work', folder: api });
  check('...whose button lets the work start agents again', afterGoOn.ok, afterGoOn.text);
  w1.answer = () => undefined;

  // ---- the setting off: the old questions, for chats in the same folder too
  await breathe();
  const w2 = await fakeWindow('Two', { 'faustian.mcp.agentReach': 'ask', 'faustian.mcp.sameWorkFree': false });
  const oldButtons = [];
  w2.answer = (text, b) => { oldButtons.push(b); return undefined; };
  const deniz = w2.openChat('Dalgın Deniz', { cwd: path.join(HOME, 'proj') });
  w2.openChat('Tembel Tarık', { cwd: path.join(HOME, 'proj') });
  await settle();
  const d = deniz.mcp();
  check('setting off: the hub is told', w2.agentLink.settings().sameWorkFree === false);
  check('setting off: a chat in the same folder is "ask" again', (await d.call('list_chats')).data.chats.find((x) => x.nickname === 'Tembel Tarık').canMessage === 'ask');
  const oldRead = await d.call('read_chat', { chat: 'Tarık' });
  check('...reading it asks, with Allow and Deny only', !oldRead.ok && asked(w2, /wants to message Tembel Tarık/) === 1 && oldButtons[0].join() === 'Allow,Deny', [oldRead.text, oldButtons]);
  await d.call('read_chat', { chat: 'Tarık' });
  check('...and a refusal is asked again at the next call, as before', asked(w2, /wants to message Tembel Tarık/) === 2);
  // A same-folder chat in a window with the setting on still reaches w2's chat only by asking w2.
  const fromOne = await a.call('read_chat', { chat: 'Tarık' });
  check('the target\'s window decides: its setting off, an agent of a window with it on is asked about', !fromOne.ok && asked(w2, /Deli Recep wants to message Tembel Tarık/) === 1, fromOne.text);
  w2.settings['faustian.mcp.agentReach'] = 'all';
  w2.remote.chatsChanged();
  await settle();
  userWrites(w2, deniz);
  deniz.autoRelays = 8;
  const oldHop = await d.call('send_message', { chat: 'Tarık', text: 'hop' });
  check('...and the hop counter asks, as before', !oldHop.ok && /after 8/.test(oldHop.text) && w2.questions.some((q) => /Dalgın Deniz has sent 8 messages/.test(q)), oldHop.text);
  userWrites(w2, deniz);
  deniz.mcpStarted = 3;
  const oldStart = await d.call('start_agent', { account: 'Work', folder: deniz.cwd });
  check('...and so does a fourth start in its own folder', !oldStart.ok && /started 3 agents/.test(oldStart.text), oldStart.text);

  // ---- the home folder is too wide to make chats the same work
  const plat = require('../platform');
  check('the same folder, or one inside the other, is the same work', plat.sameWorkFolder(path.join(HOME, 'proj'), path.join(HOME, 'proj', 'web')) && plat.sameWorkFolder(path.join(HOME, 'proj', 'web'), path.join(HOME, 'proj')));
  check('sibling folders are not', !plat.sameWorkFolder(path.join(HOME, 'far', 'one'), path.join(HOME, 'far', 'two')));
  check('the home folder and the root do not hold everything under them', !plat.sameWorkFolder(HOME, path.join(HOME, 'proj'), HOME) && !plat.sameWorkFolder(path.parse(HOME).root, path.join(HOME, 'proj'), HOME));

  const { passed, failed } = counts();
  console.log(`\nmcp same work: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
