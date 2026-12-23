// Kod as drawn (docs/plans/redesign/5-kod.html), played with the stand-in agent in an isolated
// Faustian, for screenshots next to the mockup: a git repository (shop) on a branch of its own, two
// agents that changed files in it, one of them asking for a permission (git commit).
//
//   HOME=/tmp/x node scene.js setup <root>   before Faustian starts: neutral accounts, <root>/shop
//   HOME=/tmp/x node scene.js play <root>    while it runs (FAUSTIAN_TEST_AGENT=test/stub-agent.js)
//
// The stand-in agent writes nothing: the scene writes the files the agents' edits describe, then
// plays the edits (tool calls with diffs) in their chats. Never point HOME at a real profile.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');

const [cmd, root = '/tmp/kod-scene'] = process.argv.slice(2);
const HOME = os.homedir();
const CLI = path.join(__dirname, '..', '..', '..', 'cli', 'faustian.js');
const ACCOUNTS = [['claude-is', 'claude', 'İş'], ['claude-kisisel', 'claude', 'Kişisel'], ['codex-is', 'codex', 'İş']];

for (const k of Object.keys(process.env)) { if (/^FAUSTIAN_(CHAT|LINK|TOKEN)/.test(k)) { delete process.env[k]; } }
if (!['setup', 'play'].includes(cmd)) { console.error('usage: node scene.js setup|play <root>'); process.exit(2); }
if (!/^\/(tmp|private\/tmp|var\/folders)\//.test(HOME)) { console.error(`scene.js: HOME must be a throwaway folder, not ${HOME}`); process.exit(2); }

const SHOP = path.join(root, 'shop');
const LINE_OLD = `import { roundMoney } from './roundMoney.js';

// Satırın KDV dahil toplamı, kuruşa yuvarlanmış.
export function lineTotal(price, qty, discount, vat) {
  const net = price * qty * (1 - discount / 100);
  return Math.round(net * (1 + vat / 100) * 100) / 100;
}

export function linesTotal(lines, vat) {
  return lines.reduce((sum, l) => sum + lineTotal(l.price, l.qty, l.discount, vat), 0);
}

export function vatOf(gross, vat) {
  return roundMoney(gross - gross / (1 + vat / 100));
}
`;
const LINE_NEW = LINE_OLD.replace('  return Math.round(net * (1 + vat / 100) * 100) / 100;\n', '  const gross = net * (1 + vat / 100);\n  return roundMoney(gross);\n');
const DISC_OLD = `// İndirim tutarı.
export function discountOf(price, qty, discount) {
  const amount = price * qty * discount / 100;
  return Math.round(amount * 100) / 100;
}
`;
const DISC_NEW = `import { roundMoney } from './roundMoney.js';

// İndirim tutarı.
export function discountOf(price, qty, discount) {
  const amount = price * qty * discount / 100;
  return roundMoney(amount);
}
`;
const FILES = {
  'src/pricing/lineTotal.js': LINE_OLD,
  'src/pricing/discount.js': DISC_OLD,
  'src/pricing/roundMoney.js': '// Kuruşa yuvarlar.\nexport const roundMoney = (n) => Math.round(n * 100) / 100;\n',
  'src/cart/cart.js': 'export const cart = [];\n',
  'src/checkout/checkout.js': 'export function checkout() {}\n',
  'docs/pricing.md': '# Fiyatlar\n',
  'package.json': '{\n  "name": "shop",\n  "type": "module",\n  "scripts": { "test": "node --test" }\n}\n',
};
const TESTS = `import { test } from 'node:test';
import assert from 'node:assert';
import { lineTotal, linesTotal } from '../src/pricing/lineTotal.js';
import { discountOf } from '../src/pricing/discount.js';
${Array.from({ length: 11 }, (_, i) => `\ntest('lineTotal case ${i + 1}', () => {\n  assert.equal(lineTotal(${i + 1}.1, 3, 0, 20), ${Math.round((i + 1.1) * 3 * 1.2 * 100) / 100});\n});`).join('\n')}
`;
const CHANGES = '# Değişiklikler\n\n- Satır toplamları roundMoney ile yuvarlanıyor.\n- İndirim tutarı roundMoney ile yuvarlanıyor.\n';

const git = (...args) => execFileSync('git', ['-c', 'user.name=scene', '-c', 'user.email=scene@example.invalid', ...args], { cwd: SHOP, encoding: 'utf8' });

function setup() {
  const data = path.join(HOME, '.faustian');
  fs.mkdirSync(data, { recursive: true });
  fs.writeFileSync(path.join(data, 'accounts.json'), JSON.stringify(ACCOUNTS.map(([id, t, label], i) => {
    const dir = path.join(HOME, 'accounts', id);
    fs.mkdirSync(dir, { recursive: true });
    return { id, tool: t, label, directory: dir, group: '', isDefault: i === 0 };
  }), null, 1));
  fs.rmSync(SHOP, { recursive: true, force: true });
  for (const [f, text] of Object.entries(FILES)) { fs.mkdirSync(path.dirname(path.join(SHOP, f)), { recursive: true }); fs.writeFileSync(path.join(SHOP, f), text); }
  fs.writeFileSync(path.join(SHOP, 'README.md'), '# shop\n');
  git('init', '-q', '-b', 'main');
  git('add', '-A');
  git('commit', '-q', '-m', 'start');
  git('checkout', '-q', '-b', 'fix/rounding');
  console.log(`scene: accounts and ${SHOP} ready`);
}

function cli(...args) {
  const out = execFileSync(process.execPath, [CLI, ...args, '--json'], { env: process.env, encoding: 'utf8', timeout: 60000 });
  try { return JSON.parse(out.trim().split('\n').pop()); } catch { return out; }
}
const tool = (id, kind, title, status, extra = {}) => `UPDATE: ${JSON.stringify({ sessionUpdate: 'tool_call', toolCallId: id, title, kind, status, ...extra })}`;
const diff = (rel, oldText, newText) => ({ content: [{ type: 'diff', path: path.join(SHOP, rel), oldText, newText }], locations: [{ path: path.join(SHOP, rel) }] });
const start = (account, text) => cli('start', '--account', account, '--folder', SHOP, '--prompt', text);
const write = (rel, text) => { fs.mkdirSync(path.dirname(path.join(SHOP, rel)), { recursive: true }); fs.writeFileSync(path.join(SHOP, rel), text); };

async function play() {
  // The tests come first (an agent that wrote them a while ago), then the agent at work on rounding.
  write('tests/pricing.test.js', TESTS);
  start('codex-is', [
    'Fiyat testlerini yaz',
    tool('w1', 'edit', 'Write tests/pricing.test.js', 'completed', diff('tests/pricing.test.js', '', TESTS)),
    'REPLY: 14 test yazdım: satır toplamı, indirim ve satırların toplamı.',
  ].join('\n'));
  await new Promise((r) => setTimeout(r, 1500));
  write('src/pricing/lineTotal.js', LINE_NEW);
  write('src/pricing/discount.js', DISC_NEW);
  write('CHANGES.md', CHANGES);
  start('claude-is', [
    'Satır toplamlarını roundMoney\'e taşı',
    tool('e1', 'edit', 'Edit src/pricing/lineTotal.js', 'completed', diff('src/pricing/lineTotal.js', LINE_OLD, LINE_NEW)),
    tool('e2', 'edit', 'Edit src/pricing/discount.js', 'completed', diff('src/pricing/discount.js', DISC_OLD, DISC_NEW)),
    tool('e3', 'edit', 'Write CHANGES.md', 'completed', diff('CHANGES.md', '', CHANGES)),
    tool('x1', 'execute', 'npm test -- pricing', 'completed', { rawInput: { command: 'npm test -- pricing' } }),
    'REPLY: 14 testin hepsi geçti. Commit atıyorum: `Round line totals with roundMoney`',
    `PERMIT: ${JSON.stringify({ title: 'git commit -am "Round line totals…"', kind: 'execute', rawInput: { command: 'git commit -am "Round line totals with roundMoney"' } })}`,
  ].join('\n'));
  console.log('scene: playing; pick Kod in the top bar and open src/pricing/lineTotal.js');
}

(cmd === 'setup' ? Promise.resolve(setup()) : play()).then(() => process.exit(0), (err) => { console.error('scene:', err && err.message || err); process.exit(1); });
