// A chat's logo (vendors.js): router tools (OpenCode, and DeepSeek on it) show their model's vendor
// with the logos Faustian has, the tool's own when the vendor is unknown; other tools always their
// own. The chat's logo follows a change of model; the pages read it (`logo`) where a chat shows its
// logo; Hesaplar shows the vendor of an account's default model with the tool's mark.
// Run: node test/vendors.test.js
const fs = require('fs');
const path = require('path');
const vendors = require('../vendors');
const { AgentSession } = require('../session');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok || extra === undefined ? '' : JSON.stringify(extra)); };

const cases = {
  'opencode/deepseek-v4.1-flash-free': 'deepseek', 'deepseek/deepseek-flash': 'deepseek', 'deepseek/deepseek-reasoner': 'deepseek',
  'anthropic/claude-sonnet-4-5': 'claude', 'opencode/claude-opus-4-5': 'claude', 'opencode/gpt-5.4-nano': 'codex', 'openai/o3': 'codex', 'openai/gpt-5-codex': 'codex',
  'google/gemini-3-pro': 'gemini', 'opencode/gemini-3-flash': 'gemini', 'xai/grok-4': 'grok', 'opencode/grok-code': 'grok',
  // No logo for these vendors yet: the tool's own.
  'opencode/qwen3-coder': 'opencode', 'opencode/kimi-k2': 'opencode', 'opencode/glm-5.3-flash-free': 'opencode', 'mistral/mistral-large': 'opencode', 'opencode/minimax-m2': 'opencode', 'opencode/big-pickle': 'opencode', '': 'opencode',
};
const wrong = Object.entries(cases).filter(([m, want]) => vendors.logoFor('opencode', m) !== want).map(([m]) => `${m} → ${vendors.logoFor('opencode', m)}`);
check('OpenCode: the model\'s vendor, else OpenCode', wrong.length === 0, wrong);
check('a DeepSeek card on Big Pickle shows OpenCode, on DeepSeek DeepSeek', vendors.logoFor('deepseek', 'opencode/big-pickle') === 'opencode' && vendors.logoFor('deepseek', 'opencode/deepseek-v4.1-flash-free') === 'deepseek');
check('a DeepSeek card with nothing known keeps its own', vendors.logoFor('deepseek', '') === 'deepseek');
check('other tools keep their own, whatever the model', vendors.logoFor('claude', 'gpt-5') === 'claude' && vendors.logoFor('codex', 'claude-opus') === 'codex' && vendors.logoFor('gemini', 'deepseek') === 'gemini');
const missing = ['deepseek', 'claude', 'codex', 'gemini', 'grok', 'opencode'].filter((l) => !fs.existsSync(path.join(__dirname, '..', 'media', 'tools', `${l}.svg`)));
check('every logo it names is one Faustian has', missing.length === 0, missing);

// A chat's logo follows its model.
const s = Object.create(AgentSession.prototype);
Object.assign(s, { account: { id: 'o', tool: 'opencode', label: 'Ev' }, options: [{ id: 'model', category: 'model', current: 'opencode/big-pickle', choices: [] }], items: [], dirty: new Set(), commands: [], queued: [], peers: [], cwd: '/tmp', nickname: 'X', state: 'idle', title: '' });
AgentSession.logoSvg = (name) => `<svg data-l="${name}"/>`;
let meta = null;
try { meta = s.snapshot(true).meta; } catch (err) { meta = { error: err.message }; }
check('a chat on Big Pickle: OpenCode', meta.account && meta.account.logo === 'opencode' && /data-l="opencode"/.test(meta.account.logoSvg), meta);
s.options[0].current = 'opencode/deepseek-v4.1-flash-free';
meta = s.snapshot(true).meta;
check('the model changed to DeepSeek: its logo follows', meta.account.logo === 'deepseek' && /data-l="deepseek"/.test(meta.account.logoSvg), meta.account);

// Where chats show their logo, the pages read it.
const read = (f) => fs.readFileSync(path.join(__dirname, '..', f), 'utf8');
check('Pano, Ajanlar, Projeler and Notlar read a chat\'s logo', /logo\(c\.logo \|\| c\.tool\)/.test(read('media/shell/shell.js')) && /c\.logo \|\| c\.tool/.test(read('media/shell/areas/ajanlar.js')) && /live\.logo \|\| live\.tool/.test(read('media/shell/areas/projeler.js')) && /e\.logo \|\| e\.tool/.test(read('media/shell/pages/notlar.js')));
check('the chats the pages, the hub and the phone get carry it', /logo: require\('\.\.\/vendors'\)\.logoFor/.test(read('remote/client.js')) && (read('shell/areas/ajanlar.js').match(/logoFor\(ss\.account\.tool/g) || []).length === 2 && /logoFor\(s\.account\.tool/.test(read('shell/areas/projeler.js')) && (read('extension.js').match(/logoFor\(ss\.account\.tool/g) || []).length === 2 && /x\.logo/.test(read('remote/hub.js')));
check('Hesaplar: an account\'s default model gives its card the vendor\'s logo with the tool\'s mark', /logoFor\(a\.tool, \(saved/.test(read('shell/panels/accounts.js')) && /a-via/.test(read('media/shell/panels/accounts.js')));

console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
