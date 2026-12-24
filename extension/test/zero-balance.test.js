// A zero balance is information, not a block (balance.js). Checks the words ("Bakiye 0,00 USD ·
// ücretsiz modeller kullanılabilir" and the English), which of an agent's models are free, which
// provider errors are about money and which are only limits; DeepSeek's status carrying the zero
// balance to every screen; a chat of such an account starting on a free model; a balance error in a
// chat turned into a card with "Continue on a free model" and "Pick another account" (played by the
// stub agent through a $STUB_AGENT_SCENARIOS file, as a person's chat would read); and that the
// accounts panel, Pano, projects, jobs, the new agent dialog, the phone and MCP keep such an account
// usable, ranked after accounts with credit. The jobs' own runs are in jobs-hub.test.js.
// Run: node test/zero-balance.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-zero-balance-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
delete process.env.FAUSTIAN_TEST_AGENT;

// The shell's files ask for the editor's API; these checks need none of it.
const Module = require('module');
const FAKE = path.join(__dirname, '__vscode_zero_balance__.js');
const resolveName = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolveName.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: { window: {}, workspace: { getConfiguration: () => ({ get: (k, d) => d }) } } };

const balance = require('../balance');
const i18n = require('../i18n');
const { readStatus, shownStatus } = require('../usage');
const { AgentSession } = require('../session');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok || extra === undefined ? '' : JSON.stringify(extra)); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 8000) => { const end = Date.now() + ms; while (Date.now() < end) { if (fn()) { return true; } await sleep(20); } return false; };
const read = (f) => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');

const STUB = path.join(__dirname, 'stub-agent.js');
const SCENARIOS = path.join(HOME, 'scenarios.json');
// What a person would write; the stub plays the provider's side.
fs.writeFileSync(SCENARIOS, JSON.stringify({
  'Fatura özetini çıkar': ['BALANCE', 'REPLY: Özet hazır: üç fatura, toplam 1.240 TL.'],
  'Kodu gözden geçir': ['ERROR: Your credit balance is too low to access the Anthropic API.'],
  'Sınırı dene': ['ERROR: Claude usage limit reached. Your limit will reset at 5pm.'],
}));

/** A chat on the stub agent, as the given tool; `env` adds to the stub's environment. */
function chat(tool, env = {}) {
  const account = { id: `${tool}-test`, tool, label: 'Test' };
  return new AgentSession({ account, nickname: 'Ada', cwd: HOME, command: { executable: process.execPath, args: [STUB], env: { ELECTRON_RUN_AS_NODE: '1', STUB_AGENT_TOOL: tool, STUB_AGENT_SCENARIOS: SCENARIOS, ...env } } });
}
const notices = (s) => s.items.filter((i) => i.kind === 'notice').map((i) => i.text);
const stop = (s) => { try { s.close(); } catch { /* gone */ } };

function fakeFetch(status, body) {
  return async () => ({ status, ok: status >= 200 && status < 300, json: async () => body });
}

(async () => {
  // ---- the words
  const empty = { auth: 'ok', plan: '0.00 USD', note: 'dsBalanceEmpty', balanceEmpty: true, balance: '0.00 USD' };
  check('a used-up balance is seen by its flag and by DeepSeek\'s note', balance.isEmpty(empty) && balance.isEmpty({ note: 'dsBalanceEmpty' }) && !balance.isEmpty({ note: 'dsBalance', plan: '110.00 CNY' }) && !balance.isEmpty(null));
  check('the Turkish line, as the user asked for it', balance.line(empty, { lang: 'tr' }) === 'Bakiye 0,00 USD · ücretsiz modeller kullanılabilir', balance.line(empty, { lang: 'tr' }));
  check('the English line', balance.line(empty, { lang: 'en' }) === 'Balance 0.00 USD · free models available', balance.line(empty, { lang: 'en' }));
  check('two currencies are both said', balance.line({ balanceEmpty: true, balance: '0.00 CNY · 0.00 USD' }, { lang: 'tr' }) === 'Bakiye 0,00 CNY · 0,00 USD · ücretsiz modeller kullanılabilir');
  check('a tool without free models gets only the amount', balance.line(empty, { lang: 'en', tool: 'claude' }) === 'Balance 0.00 USD');
  check('no line when there is credit', balance.line({ note: 'dsBalance', plan: '5.00 USD' }) === '');
  const tables = i18n.tables();
  const keys = ['balanceZeroFree', 'balanceZero', 'balanceFreePicked', 'balanceNoFree', 'balanceTitle', 'balanceFailed', 'balanceFailedHint', 'balanceFailedNoFree', 'balanceContinueFree', 'balancePickOther', 'balanceFreeOn', 'balanceFreeRefused', 'balanceDoneFree', 'balanceDoneOther', 'balanceStopped', 'balanceItemStopped', 'balanceOtherAsk', 'balanceOtherEmpty', 'jobBalanceMsg', 'jobRunFree', 'jobRunOther', 'jobRunOtherPick'];
  check('every new string is in English and Turkish', ['en', 'tr'].every((l) => keys.every((k) => typeof tables[l][k] === 'string' && tables[l][k] && (l === 'en' || tables.tr[k] !== tables.en[k]))), keys.filter((k) => tables.tr[k] === tables.en[k]));
  check('the buttons say what the user asked for', tables.tr.balanceContinueFree === 'Ücretsiz modelle devam et' && tables.tr.balancePickOther === 'Başka hesap seç');
  check('the DeepSeek note no longer calls the account used up', !/bitti/.test(tables.tr.dsBalanceEmpty) && /ücretsiz modeller/.test(tables.tr.dsBalanceEmpty) && /free models/.test(tables.en.dsBalanceEmpty));

  // ---- free models and money errors
  const ocChoices = [{ value: 'deepseek/deepseek-flash', name: 'DeepSeek Flash' }, { value: 'anthropic/claude-sonnet', name: 'Claude Sonnet' }, { value: 'opencode/flint-40b-free', name: 'Flint 40B Free' }, { value: 'opencode/big-pickle', name: 'Big Pickle' }];
  check('OpenCode Zen\'s free models are seen as free', ['opencode/flint-40b-free', 'opencode/big-pickle', 'opencode/glm-5.3-flash-free'].every((value) => balance.isFreeModel({ value, name: value })));
  check('paid models are not', !balance.isFreeModel(ocChoices[0]) && !balance.isFreeModel(ocChoices[1]) && !balance.isFreeModel({ value: 'freedom-7b', name: 'Freedom' }));
  const free = balance.freeModel([{ id: 'model', category: 'model', current: 'deepseek/deepseek-flash', choices: ocChoices }]);
  check('the free model an agent offers, with the option to set it', free && free.id === 'model' && free.value === 'opencode/flint-40b-free' && !free.current, free);
  check('the free one in use is kept', balance.freeModel([{ id: 'model', category: 'model', current: 'opencode/big-pickle', choices: ocChoices }]).value === 'opencode/big-pickle');
  check('none when the agent offers no free model', balance.freeModel([{ id: 'model', category: 'model', current: 'opus', choices: [{ value: 'opus', name: 'Opus' }] }]) === null && balance.freeModel([]) === null);
  const money = ['Insufficient Balance', '402 Payment Required', 'Your credit balance is too low to access the Anthropic API.', 'You exceeded your current quota, please check your plan and billing details.', '{"error":{"code":"insufficient_quota"}}', 'Insufficient credits. Add more using https://example.com/credits'];
  check('a provider\'s balance and credit errors are seen as such', money.every(balance.isBalanceError), money.filter((m) => !balance.isBalanceError(m)));
  const limits = ['Claude usage limit reached. Your limit will reset at 5pm.', '429 Too Many Requests', 'Rate limit exceeded', 'The agent process exited', ''];
  check('usage limits and other errors are not', !limits.some(balance.isBalanceError), limits.filter(balance.isBalanceError));
  const ranked = balance.creditFirst([{ id: 'ds' }, { id: 'a' }, { id: 'b' }], (a) => a.id === 'ds').map((a) => a.id);
  check('accounts with credit first, the zero-balance one kept after them', ranked.join() === 'a,b,ds', ranked);

  // ---- DeepSeek's status carries it to every screen
  const dir = path.join(HOME, '.faustian', 'accounts', 'deepseek-zero');
  fs.mkdirSync(path.join(dir, 'opencode'), { recursive: true });
  fs.writeFileSync(path.join(dir, 'opencode', 'auth.json'), JSON.stringify({ deepseek: { type: 'api', key: 'sk-test-zero' } }));
  const card = { id: 'deepseek-zero', tool: 'deepseek', label: 'Test', directory: dir, isDefault: false };
  let st = await readStatus(card, { fetch: fakeFetch(200, { is_available: false, balance_infos: [{ currency: 'USD', total_balance: '0.00' }] }), force: true });
  check('a used-up DeepSeek balance: signed in, usable, flagged with its amount', st.auth === 'ok' && st.balanceEmpty === true && st.balance === '0.00 USD' && st.plan === '0.00 USD' && st.note === 'dsBalanceEmpty', st);
  st = await readStatus(card, { fetch: fakeFetch(200, { is_available: true, balance_infos: [{ currency: 'USD', total_balance: '0.00' }] }), force: true });
  check('every balance at zero counts too, even when DeepSeek says available', st.balanceEmpty === true, st);
  st = await readStatus(card, { fetch: fakeFetch(200, { is_available: true, balance_infos: [{ currency: 'USD', total_balance: '3.10' }] }), force: true });
  check('credit: no zero-balance flag', !st.balanceEmpty && st.note === 'dsBalance', st);
  const shown = shownStatus(empty);
  check('the phone and other computers get the flag and the amount, still signed in', shown.signedIn && shown.balanceEmpty === true && shown.balance === '0.00 USD', shown);
  check('...and nothing when there is credit', !('balanceEmpty' in shownStatus({ auth: 'ok', plan: '5.00 USD', windows: [] })));

  // ---- a chat of an account with a zero balance starts on a free model
  i18n.setLanguage('tr');
  AgentSession.balanceOf = (a) => (a.tool === 'deepseek' || a.tool === 'claude' ? empty : null);
  let s = chat('deepseek');
  await s.start();
  const model = () => (s.options.find((o) => o.category === 'model') || {}).current;
  check('a new DeepSeek chat with a zero balance opens, not refused', s.state === 'idle', s.state);
  check('...on OpenCode Zen\'s free DeepSeek model (never another vendor\'s)', model() === 'opencode/deepseek-v4.1-flash-free', model());
  check('...and says so in the user\'s words', notices(s).some((n) => n === 'Bakiye 0,00 USD: bu sohbet ücretsiz model OpenCode Zen/DeepSeek V4.1 Flash Free ile başlıyor. Başka bir model ayarlardan seçilebilir.'), notices(s));
  s.send('Fatura özetini çıkar');
  check('the turn works on the free model', await until(() => s.items.some((i) => i.kind === 'agent' && /Özet hazır/.test(i.text))), s.items.map((i) => i.kind));
  stop(s);

  s = chat('claude');
  await s.start();
  check('a tool with no free model still opens with a zero balance, and says paid models may fail', s.state === 'idle' && notices(s).some((n) => /^Bakiye 0,00 USD: bu ajan ücretsiz model sunmuyor/.test(n)), notices(s));
  stop(s);

  // ---- a balance error in a chat: a card with the way on, never the raw error
  AgentSession.balanceOf = () => null;
  s = chat('deepseek');
  const seen = [];
  s.onBalance = (item) => seen.push(item);
  await s.start();
  check('with credit the chat stays on its own model', model() === 'deepseek/deepseek-flash', model());
  s.send('Fatura özetini çıkar');
  check('the provider\'s balance error becomes a balance card', await until(() => s.items.some((i) => i.kind === 'balance')), s.items.map((i) => i.kind));
  let cardItem = s.items.find((i) => i.kind === 'balance');
  check('the card says it in Turkish and offers the free model', cardItem.state === 'ask' && cardItem.free && cardItem.free.value === 'opencode/deepseek-v4.1-flash-free' && /bakiyesi ya da kredisi kalmadı/.test(cardItem.text), cardItem);
  check('the provider\'s own words are kept under it', cardItem.reason === 'Insufficient Balance', cardItem.reason);
  check('no raw "Hata:" notice is shown instead', !notices(s).some((n) => /^Hata:/.test(n)), notices(s));
  check('the chat is told (projects and jobs hear of it this way)', seen.length === 1 && seen[0] === cardItem);
  check('the chat stays usable', s.state === 'idle', s.state);
  const ok = await s.continueFree(cardItem.id);
  check('"Ücretsiz modelle devam et" switches to the free model', ok && model() === 'opencode/deepseek-v4.1-flash-free' && cardItem.state === 'free', { ok, model: model(), state: cardItem.state });
  check('...and sends the message again, which now works', await until(() => s.items.some((i) => i.kind === 'agent' && /Özet hazır/.test(i.text))), s.items.map((i) => i.kind));
  check('a card answered once is not answered again', (await s.continueFree(cardItem.id)) === false);
  stop(s);

  s = chat('claude');
  await s.start();
  s.send('Kodu gözden geçir');
  check('a credit error of a tool without free models: a card that offers only another account', await until(() => s.items.some((i) => i.kind === 'balance')) && s.items.find((i) => i.kind === 'balance').free === null && /başka bir hesaba devredebilirsin/.test(s.items.find((i) => i.kind === 'balance').text), s.items.filter((i) => i.kind !== 'user'));
  cardItem = s.items.find((i) => i.kind === 'balance');
  s.balanceHandedOver(cardItem.id);
  check('handing the chat over closes the card', cardItem.state === 'other');
  s.send('Sınırı dene');
  await until(() => notices(s).some((n) => /usage limit/.test(n)));
  check('a usage limit stays a plain error, not a balance card', s.items.filter((i) => i.kind === 'balance').length === 1 && notices(s).some((n) => /^Hata: Claude usage limit/.test(n)), notices(s));
  stop(s);

  s = chat('deepseek');
  await s.start();
  s.send('STDERR_EXIT: Error: Insufficient Balance');
  check('an agent that quits for want of balance: the card too, offering another account (no model change on a dead agent)', await until(() => s.items.some((i) => i.kind === 'balance')) && s.items.find((i) => i.kind === 'balance').free === null, s.items.filter((i) => i.kind !== 'user'));
  stop(s);
  i18n.setLanguage('en');

  // ---- the chat screen, the phone's path and the shell let the card's buttons through
  const chatJs = read('media/chat.js');
  check('the chat screen draws the card with both buttons', /case 'balance':/.test(chatJs) && /data-act="balanceFree"/.test(chatJs) && /data-act="balanceOther"/.test(chatJs));
  check('the editor acts on both', /case 'balanceFree':/.test(read('extension.js')) && /case 'balanceOther':/.test(read('extension.js')));
  const { validChatMsg } = require('../shell/areas/ajanlar');
  check('the shell lets them through, checked', validChatMsg({ type: 'balanceFree', item: 'x' }) && validChatMsg({ type: 'balanceOther', item: 'x', account: 'y' }) && !validChatMsg({ type: 'balanceOther', item: 'x' }));
  check('a phone may press them', /'balanceFree', 'balanceOther'/.test(read('remote/hub.js')));
  check('a transcript reads the card as text', require('../link/transcript').compact({ kind: 'balance', text: 'Hesabın bakiyesi kalmadı.' }, 3, 200).text === 'Hesabın bakiyesi kalmadı.');

  // ---- the accounts panel, Pano, groups, projects, the dialog: usable, after those with credit
  const common = require('../shell/panels/common');
  const rows = common.accountRows({ accounts: () => [
    { id: 'ds', tool: 'deepseek', label: 'Test', status: empty },
    { id: 'cl', tool: 'claude', label: 'İş', status: { auth: 'ok', windows: [{ name: 'win5h', percent: 30 }] } },
  ], toolName: (t) => t });
  const ds = rows.find((r) => r.id === 'ds');
  check('the accounts panel: signed in, not full, its balance said in Turkish', ds.signedIn && !ds.full && ds.noCredit && ds.balance === 'Bakiye 0,00 USD · ücretsiz modeller kullanılabilir', ds);
  check('an account with credit has no balance line', rows.find((r) => r.id === 'cl').noCredit === false);
  const groups = require('../shell/groups');
  const stored = [{ id: 'full', group: 'İş' }, { id: 'ds', group: 'İş' }, { id: 'cl', group: 'İş' }];
  const usage = [{ id: 'full', signedIn: true, full: true }, { id: 'ds', signedIn: true, full: false, noCredit: true }, { id: 'cl', signedIn: true, full: false }];
  const rules = { order: {}, switchOnFull: true };
  check('a full account\'s work goes to one with credit before the zero-balance one', groups.next(stored[0], stored, usage, rules).id === 'cl');
  check('...and to the zero-balance one when it is the only one left', groups.next(stored[0], stored.slice(0, 2), usage, rules).id === 'ds');
  check('Pano\'s account line keeps it, after the others, with its balance instead of a percentage', /sort\(\(x, y\) => Number\(!!x\.noCredit\) - Number\(!!y\.noCredit\)\)/.test(read('media/shell/shell.js')) && /\$\{zero\[0\]\.balance \|\| 'bakiye 0 · ücretsiz modeller kullanılabilir'\}/.test(read('media/shell/shell.js')));
  check('the summary Pano and projects read carries the balance', /noCredit: balance\.isEmpty\(status\), balance: balance\.line\(status, \{ lang: 'tr', tool: a\.tool \}\)/.test(read('extension.js')) && /noCredit: !!u\.noCredit, balance: clip\(u\.balance, 80\)/.test(read('shell/areas/projeler.js')));
  const projeler = read('media/shell/areas/projeler.js');
  check('projects: picked after accounts with credit, never "dolu", its balance shown', /Number\(!!a\.noCredit\) - Number\(!!c\.noCredit\)/.test(projeler) && /acc\.noCredit \? `· \$\{acc\.balance/.test(projeler) && /if \(!full && acc\.noCredit\)/.test(projeler));
  const dialog = read('media/shell/areas/ajanlar.js');
  check('the new agent dialog: the card stays usable and says its balance; it starts on the free model', !/LIMIT_FULL = \(a\) => !!\(a\.full \|\| a\.opens \|\| a\.noCredit/.test(dialog) && /a\.noCredit \? el\('span', null, a\.balance/.test(dialog) && /chosen\.noCredit && chosen\.freeModel \? chosen\.freeModel/.test(dialog));
  check('the accounts panel says the balance where usage would be', /a\.noCredit && a\.balance\) \{ part\(el\('span', 'a-bal', a\.balance\)\)/.test(read('media/shell/panels/accounts.js')));
  check('the classic accounts panel too', /balanceZeroFree/.test(read('media/side.js')));

  // ---- the phone and MCP
  const app = read('media/remote/app.js');
  check('the phone\'s account list says the balance, in both languages', /balanceZero: 'Bakiye \{0\} · ücretsiz modeller kullanılabilir'/.test(app) && /balanceZero: 'Balance \{0\} · free models available'/.test(app) && /a\.balanceEmpty \? balanceLine\(a\)/.test(app));
  check('list_accounts says it in words and calls the account usable', /balanceNote: line, usable: true/.test(read('remote/client.js')) && /zero balance \(balanceEmpty, balanceNote\) is still usable/.test(read('link/ops.js')));
  check('start_agent never refuses for it, and says the agent starts on a free model', !/balanceEmpty[^\n]*ok: false/.test(read('mcp-server/window.js')) && /the new agent starts on a free model/.test(read('mcp-server/window.js')));

  // ---- jobs' words for a balance failure
  const { failWords } = require('../shell/areas/isler');
  check('a run that failed for balance says so, not "kullanım sınırı"', /bakiyesi yetmedi/.test(failWords('balance: Insufficient Balance').text) && /bakiyesi yetmedi/.test(failWords('the agent exited (1): Insufficient Balance').text), failWords('balance: Insufficient Balance'));
  check('a usage limit is still a usage limit', /kullanım sınırı/.test(failWords('usage limit reached').text));

  console.log(`\n${passed} passed, ${failed} failed`);
  fs.rmSync(HOME, { recursive: true, force: true });
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.log('FAIL', err && err.stack); process.exit(1); });
