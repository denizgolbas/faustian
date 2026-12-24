// OpenCode cards' sign-in (usage.js, session.js): a key saved for OpenCode Zen (the `opencode`
// provider) is used for every Zen model, the free ones too, so a key Zen refuses ("Invalid
// credential", such as a DeepSeek key typed into Zen's slot) makes the card not signed in, with
// what to do. A card with no key at all stays usable on the free models (New Agent dialog, jobs,
// list_accounts). Zen is asked with an empty request, which costs nothing; the
// answer is kept per key. A chat whose turn is refused that way says what to do and has the status
// read again. Run: node test/opencode-signin.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-ocsign-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;

const { readStatus, shownStatus } = require('../usage');
const { AgentSession } = require('../session');
const i18n = require('../i18n');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok || extra === undefined ? '' : JSON.stringify(extra)); };

function fakeFetch(status) {
  const calls = [];
  const fn = async (url, init) => {
    calls.push({ url, method: init && init.method, body: init && init.body, auth: init && init.headers && init.headers.Authorization });
    if (status === 'offline') { throw new Error('offline'); }
    return { status, ok: status >= 200 && status < 300, json: async () => ({}) };
  };
  fn.calls = calls;
  return fn;
}

/** An OpenCode card with its own folder; `auth` is written where OpenCode keeps it (null: no file). */
function card(id, auth, tool = 'opencode') {
  const directory = path.join(HOME, '.faustian', 'accounts', id);
  fs.mkdirSync(path.join(directory, 'opencode'), { recursive: true });
  const file = path.join(directory, 'opencode', 'auth.json');
  if (auth) { fs.writeFileSync(file, JSON.stringify(auth)); } else { fs.rmSync(file, { force: true }); }
  return { id, tool, label: 'Test', directory, isDefault: false };
}

(async () => {
  // ---- Status ----
  let net = fakeFetch(400);
  let st = await readStatus(card('opencode-half', null), { fetch: net });
  check('no auth.json: ready on the free models, and the note says so', st.auth === 'ok' && st.note === 'freeModelsOnly' && shownStatus(st).signedIn, st);
  check('...and Zen is not asked', net.calls.length === 0);
  // Where Faustian decides from a card's status whether it can be used: the New Agent dialog (its
  // row, shell/panels/common.js, as extension.js usageOf reads it; shell/areas/ajanlar.js refuses
  // signedIn false), jobs (jobs/service.js skips auth missing or expired), list_accounts and the CLI
  // (shownStatus). A free-only card passes them all; a refused key passes none.
  const usable = (status, tool = 'opencode') => {
    const row = require('../shell/panels/common').accountRows({ accounts: () => [{ id: 'x', tool, label: 'T', status }] })[0];
    return { dialog: row.signedIn === true, jobs: !['missing', 'expired'].includes(status.auth), link: shownStatus(status).signedIn };
  };
  const free = usable(st);
  check('a free-only OpenCode card can be used: New Agent dialog, jobs, list_accounts', free.dialog && free.jobs && free.link, free);
  st = await readStatus(card('opencode-empty', {}), { fetch: net });
  check('every key logged out: the same', st.auth === 'ok' && st.note === 'freeModelsOnly', st);

  net = fakeFetch(401);
  st = await readStatus(card('opencode-bad', { opencode: { type: 'api', key: 'sk-not-a-zen-key' } }), { fetch: net });
  check('a Zen key Zen refuses: not signed in, with what to do', st.auth === 'expired' && st.note === 'ocKeyRejected' && !shownStatus(st).signedIn, st);
  const refused = usable(st);
  check('...and is not used anywhere: New Agent dialog, jobs, list_accounts', !refused.dialog && !refused.jobs && !refused.link, refused);
  check('Zen is asked with an empty request that runs no model', net.calls.length === 1 && /opencode\.ai\/zen\/v1\/chat\/completions$/.test(net.calls[0].url) && net.calls[0].method === 'POST' && net.calls[0].body === '{}' && net.calls[0].auth === 'Bearer sk-not-a-zen-key', net.calls);
  await readStatus(card('opencode-bad', { opencode: { type: 'api', key: 'sk-not-a-zen-key' } }), { fetch: net });
  check('the answer is kept: a redraw does not ask again', net.calls.length === 1, net.calls.length);
  await readStatus(card('opencode-bad', { opencode: { type: 'api', key: 'sk-not-a-zen-key' } }), { fetch: net, force: true });
  check('a forced read (after a sign-in) asks again', net.calls.length === 2, net.calls.length);
  const good = fakeFetch(400);
  st = await readStatus(card('opencode-bad', { opencode: { type: 'api', key: 'sk-a-new-key' } }), { fetch: good });
  check('a new key is asked about at once, and taken: signed in', good.calls.length === 1 && st.auth === 'ok' && st.note === 'usageNotAvailable' && st.plan === 'opencode', st);
  st = await readStatus(card('opencode-403', { opencode: { type: 'api', key: 'sk-x' } }), { fetch: fakeFetch(403) });
  check('403 counts as refused too', st.auth === 'expired' && st.note === 'ocKeyRejected', st);
  st = await readStatus(card('opencode-off', { opencode: { type: 'api', key: 'sk-y' } }), { fetch: fakeFetch('offline') });
  check('offline: not known to be refused, so still signed in', st.auth === 'ok', st);
  net = fakeFetch(401);
  st = await readStatus(card('opencode-anthropic', { anthropic: { type: 'oauth', access: 'x' } }), { fetch: net });
  check('a card with another provider only: signed in, Zen not asked', st.auth === 'ok' && net.calls.length === 0, st);

  // ---- In a chat ----
  const notices = [];
  let refreshed = null;
  AgentSession.onCredentialRejected = (a) => { refreshed = a.id; };
  const session = Object.create(AgentSession.prototype);
  Object.assign(session, { account: { id: 'opencode-bad', tool: 'opencode' }, nickname: 'Test', options: [{ id: 'model', category: 'model', current: 'opencode/big-pickle', choices: [] }], append: (i) => { notices.push(i.text); return i; } });
  check('a refused key in a chat: what to do is said', session.credentialRejected('Internal error: Invalid credential') && notices[0] === i18n.t('ocKeyRejected') && refreshed === 'opencode-bad', notices);
  notices.length = 0;
  check('another error says nothing more', !session.credentialRejected('Internal error: overloaded') && notices.length === 0);
  const ds = Object.create(AgentSession.prototype);
  Object.assign(ds, { account: { id: 'deepseek-x', tool: 'deepseek' }, nickname: 'Ds', options: [{ id: 'model', category: 'model', current: 'deepseek/deepseek-flash', choices: [] }], append: (i) => { notices.push(i.text); return i; } });
  check('a DeepSeek model refused: the DeepSeek key is named', ds.credentialRejected('401 Unauthorized') && notices[0] === i18n.t('dsKeyInvalid'), notices);
  const claude = Object.create(AgentSession.prototype);
  Object.assign(claude, { account: { id: 'c', tool: 'claude' }, options: [], append: (i) => { notices.push(i.text); return i; } });
  check('other tools are left as they are', !claude.credentialRejected('Invalid credential'));

  // ---- Words ----
  const tables = i18n.tables();
  check('the note is in English and Turkish, and names what to do', ['en', 'tr'].every((l) => /opencode auth logout/.test(tables[l].ocKeyRejected) && /DeepSeek/.test(tables[l].ocKeyRejected)));
  const app = fs.readFileSync(path.join(__dirname, '..', 'media', 'remote', 'app.js'), 'utf8');
  check('the phone has the note in both languages', (app.match(/ocKeyRejected:/g) || []).length === 2);
  const client = fs.readFileSync(path.join(__dirname, '..', 'remote', 'client.js'), 'utf8');
  check('list_accounts says why an account is not signed in', /signInNote/.test(client));

  console.log(`\n${passed} passed, ${failed} failed`);
  fs.rmSync(HOME, { recursive: true, force: true });
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.log('FAIL', err && err.stack); process.exit(1); });
