// DeepSeek cards (core/agents.js, usage.js): DeepSeek runs on OpenCode with the DeepSeek API as its
// provider. Checks the tool entry and the command a chat starts (OpenCode in ACP mode, the card's own
// data folder, a DeepSeek model to start on); the message when OpenCode is missing; the card's
// status read from the key OpenCode keeps in the card's folder and DeepSeek's balance answer (with a
// stand-in for the network: balance, used-up balance, refused key, no answer, the reading kept for a
// minute and asked again when forced or when the key changed); and that every table that names the
// tools (side panel, chat, phone, sleep, both languages) knows DeepSeek.
// Run: node test/deepseek.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-deepseek-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
// A stand-in `opencode` on the PATH, so the command can be built where OpenCode is not installed.
const BIN = path.join(HOME, 'bin');
fs.mkdirSync(BIN);
if (process.platform === 'win32') { fs.writeFileSync(path.join(BIN, 'opencode.cmd'), '@echo off\r\n'); }
else { fs.writeFileSync(path.join(BIN, 'opencode'), '#!/bin/sh\n', { mode: 0o755 }); }
process.env.PATH = BIN + path.delimiter + (process.env.PATH || '');
delete process.env.FAUSTIAN_TEST_AGENT;

const agents = require('../core/agents');
const { readStatus } = require('../usage');
const i18n = require('../i18n');
const sleep = require('../sleep');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok || extra === undefined ? '' : JSON.stringify(extra)); };

/** A fetch stand-in that answers with `status` and `body` and remembers what it was asked. */
function fakeFetch(status, body) {
  const calls = [];
  const fn = async (url, init) => {
    calls.push({ url, auth: init && init.headers && init.headers.Authorization });
    if (status === 'offline') { throw new Error('offline'); }
    return { status, ok: status >= 200 && status < 300, json: async () => body };
  };
  fn.calls = calls;
  return fn;
}

/** A DeepSeek card with its own folder; `key` is written where OpenCode keeps it. */
function card(id, key) {
  const directory = path.join(HOME, '.faustian', 'accounts', id);
  fs.mkdirSync(path.join(directory, 'opencode'), { recursive: true });
  const auth = path.join(directory, 'opencode', 'auth.json');
  if (key) { fs.writeFileSync(auth, JSON.stringify({ deepseek: { type: 'api', key } })); } else { fs.rmSync(auth, { force: true }); }
  return { id, tool: 'deepseek', label: 'Test', directory, isDefault: false };
}

(async () => {
  // ---- The tool entry and the command ----
  const tool = agents.TOOLS.deepseek;
  check('DeepSeek is a tool, named DeepSeek', !!tool && tool.name === 'DeepSeek');
  check('it runs on OpenCode', agents.binaryOf('deepseek') === 'opencode' && tool.via === 'opencode' && !!agents.TOOLS.opencode);
  check('its sign-in is OpenCode\'s, straight to DeepSeek', tool.login === 'opencode auth login --provider deepseek');
  check('it is not a single-sign-in tool nor one that works without a sign-in', !tool.single && !tool.open);

  const account = card('deepseek-test', null);
  const spec = agents.commandFor(account);
  check('a chat starts OpenCode', /^opencode(\.cmd)?$/i.test(path.basename(spec.executable)), spec.executable);
  check('in ACP mode', JSON.stringify(spec.args) === '["acp"]', spec.args);
  check('with the card\'s own data folder', spec.env.XDG_DATA_HOME === account.directory, spec.env);
  let config = null;
  try { config = JSON.parse(spec.env.OPENCODE_CONFIG_CONTENT); } catch { /* checked below */ }
  check('starting on a DeepSeek model', !!config && config.model === 'deepseek/deepseek-flash', spec.env.OPENCODE_CONFIG_CONTENT);
  check('and nothing else is narrowed: only the starting model is set', !!config && Object.keys(config).join() === 'model', config);
  check('an OpenCode card gets no DeepSeek setting', !('OPENCODE_CONFIG_CONTENT' in agents.commandFor({ ...account, tool: 'opencode' }).env));

  // ---- When OpenCode is missing ----
  i18n.setLanguage('en');
  check('the message names OpenCode (English)', agents.notInstalledText('deepseek') === 'DeepSeek runs on OpenCode, which is not installed. Install OpenCode first.', agents.notInstalledText('deepseek'));
  i18n.setLanguage('tr');
  check('the message names OpenCode (Turkish)', agents.notInstalledText('deepseek') === 'DeepSeek, OpenCode ile çalışır ve OpenCode kurulu değil. Önce OpenCode kur.', agents.notInstalledText('deepseek'));
  check('other tools keep the plain message', agents.notInstalledText('codex') === 'Codex kurulu değil');
  i18n.setLanguage('en');

  // ---- The card's status ----
  let status = await readStatus(account, { fetch: fakeFetch(200, {}) });
  check('no key: not signed in', status.auth === 'missing' && status.note === 'signInMissing', status);

  const paid = card('deepseek-paid', 'sk-test-one');
  let net = fakeFetch(200, { is_available: true, balance_infos: [{ currency: 'CNY', total_balance: '110.00', granted_balance: '10.00', topped_up_balance: '100.00' }] });
  status = await readStatus(paid, { fetch: net });
  check('a key: signed in, the balance as the plan', status.auth === 'ok' && status.plan === '110.00 CNY' && status.note === 'dsBalance', status);
  check('the balance is asked of DeepSeek with the key', net.calls.length === 1 && net.calls[0].url === 'https://api.deepseek.com/user/balance' && net.calls[0].auth === 'Bearer sk-test-one', net.calls);
  check('no usage window and no identity are made up', status.windows.length === 0 && status.identity === null && status.email === null, status);
  check('the key is not part of the status', !JSON.stringify(status).includes('sk-test-one'));

  status = await readStatus(paid, { fetch: net });
  check('read again within a minute: the last reading, not asked again', net.calls.length === 1 && status.plan === '110.00 CNY', net.calls.length);
  status = await readStatus(paid, { fetch: net, force: true });
  check('a forced refresh asks again', net.calls.length === 2, net.calls.length);
  card('deepseek-paid', 'sk-test-two');
  status = await readStatus(paid, { fetch: net });
  check('a new key is asked about at once', net.calls.length === 3 && net.calls[2].auth === 'Bearer sk-test-two', net.calls.length);

  const two = card('deepseek-two', 'sk-two');
  status = await readStatus(two, { fetch: fakeFetch(200, { is_available: true, balance_infos: [{ currency: 'CNY', total_balance: '5.00' }, { currency: 'USD', total_balance: '2.50' }] }) });
  check('two currencies are both shown', status.plan === '5.00 CNY · 2.50 USD', status.plan);

  const empty = card('deepseek-empty', 'sk-empty');
  status = await readStatus(empty, { fetch: fakeFetch(200, { is_available: false, balance_infos: [{ currency: 'USD', total_balance: '0.00' }] }) });
  check('a used-up balance says so', status.auth === 'ok' && status.note === 'dsBalanceEmpty' && status.plan === '0.00 USD', status);

  const bad = card('deepseek-bad', 'sk-bad');
  status = await readStatus(bad, { fetch: fakeFetch(401, null) });
  check('a refused key asks for a new sign-in', status.auth === 'expired' && status.note === 'dsKeyInvalid', status);

  const offline = card('deepseek-offline', 'sk-offline');
  status = await readStatus(offline, { fetch: fakeFetch('offline') });
  check('no answer: still usable, the balance unread', status.auth === 'ok' && status.note === 'usageUnreadable' && status.plan === 'DeepSeek API', status);
  status = await readStatus(card('deepseek-500', 'sk-500'), { fetch: fakeFetch(500, null) });
  check('a server error: the same', status.auth === 'ok' && status.note === 'usageUnreadable', status);
  status = await readStatus(card('deepseek-odd', 'sk-odd'), { fetch: fakeFetch(200, { is_available: true }) });
  check('an answer with no balances: the API named, nothing made up', status.auth === 'ok' && status.plan === 'DeepSeek API' && status.note === 'dsBalance', status);

  // ---- Every table that names the tools ----
  const read = (f) => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');
  check('the side panel knows DeepSeek', /deepseek: \{ name: 'DeepSeek', color: '#[0-9a-f]{6}', mark: 'Ds' \}/.test(read('media/side.js')));
  check('the chat knows its name and colour', /deepseek: 'DeepSeek'/.test(read('media/chat.js')) && /deepseek: '#[0-9a-f]{6}'/.test(read('media/chat.js')));
  check('the editor gives it a colour', /deepseek: '#[0-9a-f]{6}'/.test(read('extension.js')));
  check('the phone gives it a colour and its notes', /deepseek: '#[0-9a-f]{6}'/.test(read('media/remote/app.js')) && (read('media/remote/app.js').match(/dsKeyInvalid:/g) || []).length === 2);
  check('DeepSeek chats do not sleep, like OpenCode\'s', sleep.toolSleeps('deepseek') === false);
  // Hesaplar's "Hesap ekle" tiles left DeepSeek out, so a new DeepSeek card could only be made as an OpenCode one.
  const addable = require('../shell/panels/accounts').ADDABLE;
  check('Hesaplar offers DeepSeek as its own tool to add, next to OpenCode', addable.includes('deepseek') && addable.includes('opencode'), addable);
  const unaddable = Object.keys(agents.TOOLS).filter((tool) => !addable.includes(tool));
  check('every tool Faustian runs can be added on Hesaplar', unaddable.length === 0, unaddable);
  const noLogo = Object.keys(require('../core/agents').TOOLS).filter((tool) => { try { return !/^<svg[^>]*viewBox/.test(fs.readFileSync(path.join(__dirname, '..', 'media', 'tools', `${tool}.svg`), 'utf8')); } catch { return true; } });
  check('every tool has its logo, DeepSeek too', noLogo.length === 0, noLogo.join());
  const tables = i18n.tables();
  const keys = ['notInstalledVia', 'viaTool', 'dsBalance', 'dsBalanceEmpty', 'dsKeyInvalid'];
  check('every new string is in English and Turkish', ['en', 'tr'].every((l) => tables[l] && keys.every((k) => typeof tables[l][k] === 'string' && tables[l][k].length > 0)), Object.keys(tables));

  console.log(`\n${passed} passed, ${failed} failed`);
  fs.rmSync(HOME, { recursive: true, force: true });
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.log('FAIL', err && err.stack); process.exit(1); });
