// A work item's chat closes by itself when its agent has finished the item's work
// (faustian.projects.closeFinishedChats): a real hub in a scratch home, a window made of the real
// window code (remote/client.js, workitems/window.js), and real chats (session.js) whose agent is
// the stub agent, scripted with $STUB_AGENT_SCENARIOS. Covers: the chat closes once its last turn
// has ended, never mid-turn or while it waits for the user, not with the setting off, never the
// user's own chats; the item shows it and Sohbeti aç resumes the same conversation, which a review
// can send back to work. Run: node test/workitems-close.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-wiclose-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow } = require('./fakes');
const { AgentSession } = require('../session');

const until = async (fn, ms = 8000) => { for (let i = 0; i < ms / 25; i++) { if (fn()) { return true; } await sleep(25); } return !!fn(); };
const readLog = (file) => { try { return fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)); } catch { return []; } };

// What each item's agent does, as a person would write the scene. Each first works a moment, as an
// agent does: the window binds the chat to its item when the agent gives its chat id. An item's
// scene is found by its own title in quotes (its prompt names the finished siblings too).
const SCENES = path.join(HOME, 'scenarios.json');
const AGENT_LOG = path.join(HOME, 'agent.log');
fs.writeFileSync(SCENES, JSON.stringify({
  '"Giriş sayfası" of the project': [{ SLEEP: 400 }, 'REPLY: Giriş sayfası hazır, testler geçiyor.', 'REPLY: ITEM: done: Giriş sayfası yapıldı'],
  '"Ödeme adımı" of the project': [{ SLEEP: 400 }, { PERMIT: { title: 'npm test', kind: 'execute', rawInput: { command: 'npm test' } } }, 'REPLY: Ödeme adımı bitti.'],
  '"Kargo seçimi" of the project': [{ SLEEP: 400 }, 'REPLY: Hangisiyle gidelim?', 'REPLY: ```faustian-choices', 'REPLY: 1. Kargo firması | Yurtiçi | Aras', 'REPLY: ```', 'REPLY: ITEM: done: Kargo seçimi hazır'],
  '"Fatura ekranı" of the project': [{ SLEEP: 1200 }, 'REPLY: ITEM: done: Fatura ekranı yapıldı'],
  '"Profil sayfası" of the project': [{ SLEEP: 400 }, 'REPLY: ITEM: done: Profil sayfası yapıldı'],
  'Butonu büyüt': ['REPLY: Buton büyüdü.', 'REPLY: ITEM: done: Buton büyütüldü'],
  'Bir de şunu sor': ['REPLY: Sorunun cevabı: evet.'],
  'Kendi işim': ['REPLY: ITEM: done: kendi işim bitti'],
}));
process.env.STUB_AGENT_SCENARIOS = SCENES;
process.env.STUB_AGENT_RESUME = '1';
process.env.STUB_AGENT_LOG = AGENT_LOG;
const STUB = { executable: process.execPath, args: [path.join(__dirname, 'stub-agent.js')], env: { ELECTRON_RUN_AS_NODE: '1' } };

async function main() {
  const proj = path.join(HOME, 'shop');
  fs.mkdirSync(proj, { recursive: true });
  const hub = await startHub();
  const all = [];
  process.on('exit', () => { for (const s of all) { try { s.connection.stop(); } catch { /* gone */ } } try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still being written */ } });

  const w = await fakeWindow('One');
  // What workitems/window.js uses of the editor beyond what fakes.js gives.
  const vs = require('vscode');
  vs.window.state = { focused: false };
  vs.workspace.onDidChangeWorkspaceFolders = () => ({ dispose() {} });
  vs.MarkdownString = class { constructor() { this.value = ''; } appendMarkdown(t) { this.value += t; return this; } };
  const wi = require('../workitems/window');
  check('the work items part shares the window\'s hub connection', require('../remote/client') === w.remote);

  // The window's chats, as extension.js wires them: real sessions over the stub agent.
  const closed = [];
  let n = 0;
  const wire = (session) => {
    all.push(session);
    w.open.set(session.id, session);
    session.onChange = () => w.remote.chatsChanged();
    session.onTurnEnd = (reply) => wi.turnEnded(session, reply);
    w.remote.chatsChanged();
    return session;
  };
  const newSession = (account, cwd) => wire(new AgentSession({ account, nickname: `Ajan ${++n}`, cwd: cwd || proj, command: STUB }));
  wi.init({
    context: { globalStorageUri: { fsPath: path.join(HOME, 'storage') }, subscriptions: [] },
    log: (...parts) => w.logs.push(parts.map((p) => (typeof p === 'string' ? p : JSON.stringify(p))).join(' ')),
    accounts: () => w.accounts,
    toolName: (tool) => tool,
    canStart: () => '',
    startChat: (account, cwd) => { const s = newSession(account, cwd); s.start(); return s; },
    resumeChat: async (accountId, sessionId, cwd) => {
      const open = [...w.open.values()].find((s) => s.sessionId === sessionId);
      if (open) { return open; }
      const s = newSession(w.accounts.find((a) => a.id === accountId), cwd);
      s.reopening = sessionId;
      await s.start(undefined, sessionId);
      return s;
    },
    sessions: () => [...w.open.values()],
    closeChat: (s) => { closed.push(s); s.close(); w.open.delete(s.id); w.remote.chatsChanged(); },
    knownFolders: () => [],
  });

  const made = await w.remote.call('project.create', { folder: proj, title: 'Dükkan', goal: 'Ayakkabı sat.', personal: true });
  check('a project for the scene', made.ok, made.error);
  const pid = made.data.id;
  const titles = ['Giriş sayfası', 'Ödeme adımı', 'Kargo seçimi', 'Fatura ekranı', 'Profil sayfası'];
  const created = await w.remote.call('items.create', { project: pid, parent: made.data.rootId, items: titles.map((title) => ({ title })) });
  check('its items', created.ok, created.error);
  await until(() => wi.projects.get(pid) && wi.projects.get(pid).items.length === titles.length + 1);
  const P = () => wi.projects.get(pid);
  const item = (title) => P().items.find((x) => x.title === title);
  const workerOf = (title) => { const c = ((item(title).runtime || {}).chats || []).filter((x) => x.role === 'worker'); return c[c.length - 1] || null; };
  const sessionOf = (title) => { const c = workerOf(title); return c ? all.filter((s) => s.sessionId === c.sessionId).pop() : null; };
  const start = async (title) => {
    await wi.startMany(P(), [{ it: item(title), account: 'acc-claude' }]);
    await until(() => workerOf(title) && sessionOf(title));
    return sessionOf(title);
  };
  const tree = () => w.trees.get('faustian.work');
  const treeItem = (title) => tree().getTreeItem({ p: P(), it: item(title) });

  // ---- finished: closed once the last turn has ended
  const giris = await start('Giriş sayfası');
  check('the item\'s chat is bound and runs', !!giris && item('Giriş sayfası').status !== 'todo');
  check('its agent says it is done: the item goes to review', await until(() => item('Giriş sayfası').status === 'toReview'), giris.items.map((i) => [i.kind, i.text]));
  check('the chat is still open right after its last words', w.open.has(giris.id));
  check('a moment later the chat closes by itself', await until(() => closed.includes(giris)), w.logs.filter((l) => /finished item/.test(l)));
  check('its tab is gone from the window and its agent stopped', !w.open.has(giris.id) && giris.state === 'ended' && await until(() => giris.connection.child.exitCode !== null || giris.connection.child.signalCode !== null));
  check('the transcript stays: the agent\'s chat id is kept on the item', workerOf('Giriş sayfası').sessionId === giris.sessionId && !!giris.sessionId);
  check('the item records that its chat was closed', await until(() => !!workerOf('Giriş sayfası').closed && !workerOf('Giriş sayfası').live), workerOf('Giriş sayfası'));
  const logged = await w.remote.call('item.get', { project: pid, item: item('Giriş sayfası').id });
  check('...and its log says so', logged.ok && (logged.data.log || []).some((l) => l.kind === 'chat closed' && l.auto), logged.ok ? (logged.data.log || []).map((l) => l.kind) : logged.error);
  const byAgent = await w.remote.call('item.chatClosed', { project: pid, item: item('Giriş sayfası').id, sessionId: giris.sessionId }, giris.sessionId);
  check('only a window marks a chat closed, never an agent', !byAgent.ok && /not allowed/.test(byAgent.error), byAgent);
  const shown = treeItem('Giriş sayfası');
  check('the Projects view shows the chat closed and offers Open Chat', /chat closed/.test(shown.description) && /\bopenChat\b/.test(shown.contextValue) && !/\bcontinue\b/.test(shown.contextValue), { d: shown.description, c: shown.contextValue });
  check('Open Chat is a command of the Projects view', w.commands.has('faustian.projects.openChat'));

  // ---- Sohbeti aç: the same conversation, resumed
  const loadsBefore = readLog(AGENT_LOG).filter((e) => e.event === 'load' || e.event === 'resume').length;
  await w.commands.get('faustian.projects.openChat')({ p: P(), it: item('Giriş sayfası') });
  const again = await until(() => [...w.open.values()].some((s) => s.reopening === giris.sessionId || (s !== giris && s.sessionId === giris.sessionId))) && [...w.open.values()].find((s) => s !== giris && (s.reopening === giris.sessionId || s.sessionId === giris.sessionId));
  const loads = readLog(AGENT_LOG).filter((e) => e.event === 'load' || e.event === 'resume');
  check('Open Chat resumes the same conversation with the agent', !!again && loads.length > loadsBefore && loads[loads.length - 1].sessionId === giris.sessionId, loads.slice(-2));
  check('the reopened chat waits for the user', await until(() => again.state === 'idle'), again && again.state);
  check('the item no longer shows the chat closed', await until(() => !/chat closed/.test(treeItem('Giriş sayfası').description) && !/\bopenChat\b/.test(treeItem('Giriş sayfası').contextValue)));
  again.send('Bir de şunu sor: hazır mı?');
  await until(() => again.items.some((i) => i.kind === 'agent' && /evet/.test(i.text)));
  await sleep(2200);
  check('a follow-up in the reopened chat does not close it (the item did not finish again)', w.open.has(again.id) && !closed.includes(again));

  // ---- the reviewer sends it back: it works, finishes, and closes again
  await wi.act('reopen', { p: P(), it: item('Giriş sayfası'), comment: 'Butonu büyüt' });
  check('sent back by the review, the comment reaches the open chat', await until(() => again.items.some((i) => i.kind === 'user' && /Butonu büyüt/.test(i.text || ''))));
  check('done again: to review, and the chat closes again', await until(() => item('Giriş sayfası').status === 'toReview') && await until(() => closed.includes(again)));

  // ---- mid-turn: finished while the agent still asks permission
  const odeme = await start('Ödeme adımı');
  check('the agent asks permission mid-turn', await until(() => odeme.state === 'permission'), odeme.state);
  const set = await w.remote.call('item.setStatus', { project: pid, item: item('Ödeme adımı').id, status: 'done' });
  check('the item is set done while the turn still runs', set.ok && await until(() => item('Ödeme adımı').status === 'done'), set.error);
  await sleep(2500);
  check('a chat mid-turn, with an open permission card, is not closed', w.open.has(odeme.id) && odeme.state === 'permission' && !closed.includes(odeme));
  const ask = odeme.items.find((i) => i.kind === 'permission' && !i.decision);
  odeme.decide(ask.id, ask.options[0].id || ask.options[0].optionId);
  check('once the permission is answered and the turn ends, it closes', await until(() => closed.includes(odeme)), odeme.state);

  // ---- a question for the user at the end of the turn
  const kargo = await start('Kargo seçimi');
  check('done with a question for the user', await until(() => item('Kargo seçimi').status === 'toReview'));
  await sleep(2500);
  check('a chat that asks the user something stays open', w.open.has(kargo.id) && !closed.includes(kargo));

  // ---- the user writes to it while it finishes
  const fatura = await start('Fatura ekranı');
  await until(() => fatura.state === 'running');
  fatura.send('Rengi de mavi olsun.');
  check('done while the user\'s message waits', await until(() => item('Fatura ekranı').status === 'toReview'));
  await until(() => fatura.state === 'idle' && !fatura.queued.length);
  await sleep(2500);
  check('a chat the user wrote to stays open: it is theirs again', w.open.has(fatura.id) && !closed.includes(fatura));

  // ---- the setting off
  w.settings['faustian.projects.closeFinishedChats'] = false;
  const profil = await start('Profil sayfası');
  check('with the setting off, the item still finishes', await until(() => item('Profil sayfası').status === 'toReview'));
  await sleep(2500);
  check('...and its chat stays open', w.open.has(profil.id) && !closed.includes(profil) && profil.state === 'idle');
  w.settings['faustian.projects.closeFinishedChats'] = true;

  // ---- the user's own chat is never closed
  const own = newSession(w.accounts[0], proj);
  await own.start();
  own.send('Kendi işim: şunu yap');
  await until(() => own.items.some((i) => i.kind === 'agent' && /ITEM: done/.test(i.text)));
  await sleep(2500);
  check('a chat not started for an item stays open, even when it says ITEM: done', w.open.has(own.id) && !closed.includes(own) && own.state === 'idle');
  check('only the chats of finished items were closed', closed.length === 3 && closed.every((s) => [giris, again, odeme].includes(s)), closed.map((s) => s.nickname));

  await settle();
  const { passed, failed } = counts();
  console.log(`\nworkitems close: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
