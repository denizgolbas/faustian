// An agent picks a new agent's model, effort and mode (start_agent), and changes a chat's
// (set_chat_option), end to end: a real hub, the real window code, stub agents calling the
// `faustian` tools. Values are the tool's own choices (list_chats options[].choices[].value); a value
// it does not offer is refused with the valid ones and the new chat closed; the first turn already
// runs on what was asked; a mode that acts without asking is the user's only; set_chat_option
// reaches only chats the caller may reach. Also link/modes.js applyChoices on its own, a session's
// start options and the account's default model (session.js), and a DeepSeek card's free model.
// Run: node test/start-options.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-startopts-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, settle, startHub, fakeWindow } = require('./fakes');
const modes = require('../link/modes');
const balance = require('../balance');

/** OpenCode's options as it reports them for a DeepSeek card (model and mode; no effort). */
const OPENCODE = [
  { id: 'model', name: 'Model', category: 'model', current: 'deepseek/deepseek-flash', choices: [{ value: 'deepseek/deepseek-flash', name: 'DeepSeek Flash' }, { value: 'opencode/deepseek-v4.1-flash-free', name: 'DeepSeek V4.1 Flash Free' }, { value: 'opencode/big-pickle', name: 'Big Pickle' }] },
  { id: 'mode', name: 'Mode', category: 'mode', current: 'build', choices: [{ value: 'build', name: 'Build' }, { value: 'plan', name: 'Plan' }] },
];
/** Claude's: a model, an effort that follows it, and modes, one of them automatic. */
const CLAUDE = [
  { id: 'model', category: 'model', current: 'sonnet', choices: [{ value: 'sonnet', name: 'Sonnet' }, { value: 'opus', name: 'Opus' }] },
  { id: 'effort', category: 'thought_level', current: 'medium', choices: [{ value: 'low', name: 'Low' }, { value: 'medium', name: 'Medium' }, { value: 'high', name: 'High' }] },
  { id: 'mode', category: 'mode', current: 'default', choices: [{ value: 'default', name: 'Default' }, { value: 'plan', name: 'Plan' }, { value: 'bypassPermissions', name: 'Bypass Permissions' }] },
];
const copy = (x) => JSON.parse(JSON.stringify(x));

async function unit() {
  let opts = copy(CLAUDE);
  const order = [];
  const set = async (id, value) => { order.push(id); opts.find((o) => o.id === id).current = value; };
  let r = await modes.applyChoices({ mode: 'plan', effort: 'HIGH', model: 'Opus' }, { options: () => opts, set });
  check('applyChoices: model first, then effort, then mode; names and case are taken', r.ok && order.join() === 'model,effort,mode' && r.applied.model === 'opus' && r.applied.effort === 'high' && r.applied.mode === 'plan', [r, order]);
  r = await modes.applyChoices({ model: 'gpt-9' }, { options: () => opts, set });
  check('an unknown value: refused with the valid values', !r.ok && /gpt-9 is not a model/.test(r.error) && /valid values: sonnet, opus/.test(r.error), r);
  r = await modes.applyChoices({ mode: 'bypassPermissions' }, { options: () => opts, set });
  check('a mode that acts without asking: the user\'s only', !r.ok && /without asking/.test(r.error) && opts.find((o) => o.id === 'mode').current === 'plan', r);
  r = await modes.applyChoices({ effort: 'high' }, { options: () => copy(OPENCODE), set });
  check('an option the tool does not have: said', !r.ok && /no effort/.test(r.error), r);
  opts = copy(CLAUDE);
  r = await modes.applyChoices({ model: 'opus' }, { options: () => opts, set: async () => {} });
  check('an agent that does not take the value: said, not claimed', !r.ok && /did not take/.test(r.error), r);
  check('optionOf finds an effort by its id when the tool gives no category', modes.optionOf([{ id: 'reasoning_effort', choices: [] }], 'effort').id === 'reasoning_effort');
}

async function sessions() {
  const { AgentSession } = require('../session');
  const fake = (account, options) => {
    const s = Object.create(AgentSession.prototype);
    const notices = [];
    Object.assign(s, { account, nickname: 'T', options: copy(options), append: (i) => { notices.push(i.text); return i; }, onChange() {} });
    s.setOption = async (id, value) => { s.options.find((o) => o.id === id).current = value; };
    return { s, notices };
  };
  let { s } = fake({ id: 'd', tool: 'deepseek', defaultModel: 'opencode/big-pickle' }, OPENCODE);
  const asked = s.startWith({ model: 'opencode/deepseek-v4.1-flash-free', mode: 'plan' });
  await s.applyStartOptions(true);
  const r = await asked;
  check('a session takes its start options before it opens', r.ok && s.options[0].current === 'opencode/deepseek-v4.1-flash-free' && s.options[1].current === 'plan', r);
  ({ s } = fake({ id: 'd', tool: 'deepseek', defaultModel: 'opencode/big-pickle' }, OPENCODE));
  await s.applyStartOptions(true);
  check('the account\'s default model, for a new chat', s.options[0].current === 'opencode/big-pickle');
  ({ s } = fake({ id: 'd', tool: 'deepseek', defaultModel: 'opencode/big-pickle' }, OPENCODE));
  await s.applyStartOptions(false);
  check('...not for a chat continued (it keeps its own)', s.options[0].current === 'deepseek/deepseek-flash');
  // A stale default never fails what was asked for: it is said in the chat and left.
  const stale = fake({ id: 'd', tool: 'deepseek', defaultModel: 'opencode/gone-model' }, OPENCODE);
  const onlyMode = stale.s.startWith({ mode: 'plan' });
  await stale.s.applyStartOptions(true);
  const r2 = await onlyMode;
  check('a start asking only for a mode, with a stale default model: the mode is set, the start not refused', r2.ok && stale.s.options[1].current === 'plan' && stale.notices.length === 1 && /gone-model/.test(stale.notices[0]), [r2, stale.notices]);
  const both = fake({ id: 'd', tool: 'deepseek', defaultModel: 'opencode/big-pickle' }, OPENCODE);
  const modeToo = both.s.startWith({ mode: 'plan' });
  await both.s.applyStartOptions(true);
  check('...a default model still offered goes with an asked mode', (await modeToo).ok && both.s.options[0].current === 'opencode/big-pickle' && both.s.options[1].current === 'plan' && both.notices.length === 0, both.notices);
  const gone = fake({ id: 'd', tool: 'deepseek', defaultModel: 'opencode/gone-model' }, OPENCODE);
  await gone.s.applyStartOptions(true);
  check('a default the tool no longer offers: said in the chat, the chat still opens', gone.notices.length === 1 && /gone-model/.test(gone.notices[0]) && gone.s.options[0].current === 'deepseek/deepseek-flash', gone.notices);
  // OpenCode falls back to Big Pickle when the DeepSeek model it is told to start on cannot run: a
  // DeepSeek chat is put on DeepSeek's free model before its first turn, whatever the balance says.
  const PICKLED = [{ ...OPENCODE[0], current: 'opencode/big-pickle' }, OPENCODE[1]];
  for (const [what, st] of [['no balance read yet', null], ['a balance of 0', { auth: 'ok', note: 'dsBalanceEmpty', balanceEmpty: true, balance: '0.00 USD' }], ['no key', { auth: 'missing', note: 'signInMissing' }], ['credit left', { auth: 'ok', note: 'dsBalance' }]]) {
    AgentSession.balanceOf = () => st;
    const one = fake({ id: 'd', tool: 'deepseek' }, PICKLED);
    await one.s.freeModelForBalance();
    check(`a DeepSeek chat OpenCode put on Big Pickle runs DeepSeek's free model (${what})`, one.s.options[0].current === 'opencode/deepseek-v4.1-flash-free' && one.notices.length === 1, [one.s.options[0].current, one.notices]);
  }
  AgentSession.balanceOf = () => ({ auth: 'ok', note: 'dsBalanceEmpty', balanceEmpty: true, balance: '0.00 USD' });
  const paid = fake({ id: 'd', tool: 'deepseek' }, OPENCODE);
  await paid.s.freeModelForBalance();
  check('a DeepSeek chat with 0 balance on the paid model goes to the free DeepSeek one', paid.s.options[0].current === 'opencode/deepseek-v4.1-flash-free', paid.s.options[0].current);
  const chosen = fake({ id: 'd', tool: 'deepseek', defaultModel: 'deepseek/deepseek-flash' }, PICKLED);
  await chosen.s.freeModelForBalance();
  check('...unless the account has a default model of its own (set after this)', chosen.s.options[0].current === 'opencode/big-pickle');
  const noFree = fake({ id: 'd', tool: 'deepseek' }, [{ ...OPENCODE[0], current: 'opencode/big-pickle', choices: OPENCODE[0].choices.filter((c) => !/deepseek-v4/.test(c.value)) }]);
  await noFree.s.freeModelForBalance();
  check('no free DeepSeek model on offer: never another vendor\'s instead', noFree.s.options[0].current === 'opencode/big-pickle' && noFree.notices.length === 0, noFree.notices);
  AgentSession.balanceOf = () => null;
  const okDs = fake({ id: 'd', tool: 'deepseek' }, OPENCODE);
  await okDs.s.freeModelForBalance();
  check('a DeepSeek chat on DeepSeek\'s paid model with nothing known against it stays', okDs.s.options[0].current === 'deepseek/deepseek-flash' && okDs.notices.length === 0);
  // A DeepSeek card with no balance starts on DeepSeek's own free model, not another free one.
  const free = balance.freeModel(OPENCODE, 'deepseek');
  check('a DeepSeek card\'s free model is DeepSeek\'s free one', free && free.value === 'opencode/deepseek-v4.1-flash-free', free);
  const onPickle = balance.freeModel([{ ...OPENCODE[0], current: 'opencode/big-pickle' }], 'deepseek');
  check('...even when OpenCode fell back to Big Pickle by itself', onPickle && onPickle.value === 'opencode/deepseek-v4.1-flash-free' && !onPickle.current, onPickle);
  check('other cards as before: the first of OpenCode Zen\'s free ones', balance.freeModel([{ ...OPENCODE[0], choices: [...OPENCODE[0].choices].reverse() }], 'opencode').value === 'opencode/big-pickle');
}

async function endToEnd() {
  fs.mkdirSync(path.join(HOME, 'proj'), { recursive: true });
  const hub = await startHub();
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still writing */ } });
  const w = await fakeWindow('One', { 'faustian.mcp.agentReach': 'linked', 'faustian.mcp.sameWorkFree': false });
  w.accounts.push({ id: 'deepseek-free', tool: 'deepseek', label: 'Free', defaultModel: '' });
  const recep = w.openChat('Deli Recep');
  recep.options = copy(CLAUDE);
  const loner = w.openChat('Yalnız Kurt');
  loner.options = copy(CLAUDE);
  await settle();
  const a = recep.mcp();
  w.startedOptions = OPENCODE;
  let seen = null;
  w.startedBrain = async (text, session) => { seen = session.options.find((o) => o.id === 'model').current; return 'done'; };

  const started = await a.call('start_agent', { account: 'deepseek-free', folder: recep.cwd, prompt: 'Say hi', model: 'opencode/deepseek-v4.1-flash-free', wait: true });
  check('start_agent on a free DeepSeek model: the first turn already runs on it', started.ok && started.data.status === 'replied' && seen === 'opencode/deepseek-v4.1-flash-free' && started.data.options.model === 'opencode/deepseek-v4.1-flash-free', [started, seen]);
  const before = w.open.size;
  const wrong = await a.call('start_agent', { account: 'deepseek-free', folder: recep.cwd, prompt: 'Say hi', model: 'deepseek/no-such' });
  check('an unknown model: refused with the valid values, and the new chat closed', !wrong.ok && /no-such is not a model/.test(wrong.text) && /opencode\/deepseek-v4\.1-flash-free/.test(wrong.text) && w.open.size === before, [wrong.text, w.open.size, before]);
  w.startedOptions = CLAUDE;
  const auto = await a.call('start_agent', { account: 'Work', folder: recep.cwd, mode: 'bypassPermissions' });
  check('a mode that acts without asking cannot be asked for at the start', !auto.ok && /without asking/.test(auto.text), auto.text);
  w.startedOptions = CLAUDE;
  const planned = await a.call('start_agent', { account: 'Work', folder: recep.cwd, model: 'opus', effort: 'high', mode: 'plan' });
  const kid = planned.ok && w.open.get(planned.data.chat.split(':').pop());
  check('model, effort and mode together', planned.ok && kid && kid.options.map((o) => o.current).join() === 'opus,high,plan', planned);

  await settle();
  const own = await a.call('set_chat_option', { chat: 'Deli Recep', model: 'opus' });
  check('set_chat_option: an agent changes its own model', own.ok && recep.options[0].current === 'opus' && own.data.current.model === 'opus', own);
  const child = await a.call('set_chat_option', { chat: planned.data.chat, effort: 'low' });
  check('...and the one it started (linked)', child.ok && kid.options[1].current === 'low', child);
  const far = await a.call('set_chat_option', { chat: 'Yalnız Kurt', model: 'opus' });
  check('...not a chat it may not reach', !far.ok && /not linked/.test(far.text) && loner.options[0].current === 'sonnet', far.text);
  const bad = await a.call('set_chat_option', { chat: 'Deli Recep', model: 'gpt-9' });
  check('...an unknown value: the valid ones', !bad.ok && /valid values: sonnet, opus/.test(bad.text), bad.text);
  const bypass = await a.call('set_chat_option', { chat: 'Deli Recep', mode: 'bypassPermissions' });
  check('...never a mode that acts without asking', !bypass.ok && /without asking/.test(bypass.text) && recep.options[2].current === 'default', bypass.text);
  const nothing = await a.call('set_chat_option', { chat: 'Deli Recep' });
  check('...nothing asked: said', !nothing.ok && /model, an effort or a mode/.test(nothing.text), nothing.text);
  const accounts = await a.call('list_accounts', {});
  const ds = accounts.ok && (accounts.data.accounts || accounts.data).find((x) => x.id === 'deepseek-free');
  check('list_accounts gives the account\'s default model', ds && 'defaultModel' in ds, ds);
  hub.kill();
}

(async () => {
  await unit();
  await sessions();
  await endToEnd();
  const { passed, failed } = counts();
  console.log(`\nstart options: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.log('FAIL', err && err.stack); process.exit(1); });
