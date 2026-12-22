// Demo data for the window screens: the scratch HOME (accounts, token log, a small "shop"
// repository) and what the chats, the preview and the Docker view show. All of it is made up.
const fs = require('fs');
const path = require('path');

const ACCOUNTS = [
  { id: 'claude-work', tool: 'claude', label: 'Work', color: '#d97757' },
  { id: 'claude-personal', tool: 'claude', label: 'Personal', color: '#c084fc' },
  { id: 'codex-personal', tool: 'codex', label: 'Personal', color: '#7ea7ff' },
  { id: 'opencode-zen', tool: 'opencode', label: 'Zen', color: '#4cc38a' },
];

const SHOP_FILES = {
  'package.json': '{\n  "name": "shop",\n  "private": true,\n  "scripts": { "test": "vitest" }\n}\n',
  'src/pricing/lineTotal.js': "import { roundMoney } from './money.js';\n\n/** A line's total with its discount and VAT. */\nexport function lineTotal(price, qty, discount, vat) {\n  const net = price * qty * (1 - discount / 100);\n  const gross = net * (1 + vat / 100);\n  return roundMoney(gross);\n}\n",
  'src/pricing/money.js': '/** Rounds to cents, half away from zero, without binary surprises. */\nexport function roundMoney(x) {\n  return Math.sign(x) * Math.round(Math.abs(x) * 100 + Number.EPSILON) / 100;\n}\n',
  'src/pricing/discount.js': "import { roundMoney } from './money.js';\n\nexport const discountOf = (total, percent) => roundMoney(total * percent / 100);\n",
  'src/checkout/applyCoupon.js': "/** Adds a coupon to the cart; the discount is taken from the net price. */\nexport function applyCoupon(cart, coupon) {\n  cart.coupons.push(coupon);\n  return cart;\n}\n",
  'CHANGES.md': '# Pricing: rounding\n\nLine totals and discounts were rounded with `Math.round`, which is off by a cent for some prices (1.005 became 1.00).\n\n## What changed\n\n- **lineTotal** and **discount** use `roundMoney`.\n- `roundMoney` rounds half away from zero, in cents.\n- 6 new tests cover the prices that went wrong.\n\n## Checked\n\n| Price | Qty | Before | After |\n| --- | --- | --- | --- |\n| 1.005 | 1 | 1.00 | 1.01 |\n| 19.99 | 3 | 59.97 | 59.97 |\n| 4.445 | 2 | 8.89 | 8.89 |\n\nAll 48 pricing tests pass.\n',
  'reports/totals.csv': 'month,orders,revenue\n2026-07,412,18940.50\n2026-08,455,20112.10\n2026-09,498,22870.75\n2026-10,530,24410.00\n2026-11,602,27985.40\n',
  'reports/chart.svg': '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 240" width="400" height="240"><rect width="400" height="240" fill="#101014"/><g fill="#ff6a3d">' + [120, 134, 150, 162, 186].map((h, i) => `<rect x="${40 + i * 70}" y="${210 - h}" width="44" height="${h}" rx="4"/>`).join('') + '</g><g fill="#9a9aa6" font-family="sans-serif" font-size="12">' + ['Jul', 'Aug', 'Sep', 'Oct', 'Nov'].map((m, i) => `<text x="${52 + i * 70}" y="228">${m}</text>`).join('') + '</g></svg>\n',
};

/** Writes the scratch HOME: accounts, two projects, the token log of the last months. */
function seed(home, now = Date.now()) {
  const data = path.join(home, '.faustian');
  fs.mkdirSync(path.join(data, 'usage'), { recursive: true });
  const accounts = ACCOUNTS.map((a) => {
    const directory = path.join(data, 'accounts', a.id);
    fs.mkdirSync(directory, { recursive: true });
    return { ...a, directory };
  });
  fs.writeFileSync(path.join(data, 'accounts.json'), JSON.stringify(accounts, null, 2));
  const shop = path.join(home, 'Projects', 'shop');
  for (const [file, text] of Object.entries(SHOP_FILES)) {
    fs.mkdirSync(path.dirname(path.join(shop, file)), { recursive: true });
    fs.writeFileSync(path.join(shop, file), text);
  }
  fs.mkdirSync(path.join(home, 'Projects', 'blog'), { recursive: true });
  const blog = path.join(home, 'Projects', 'blog');

  // The Chats list, as if each account had just been asked for its chats.
  const H = 3600e3;
  const list = {
    'claude-work': [['Switch line totals to roundMoney', shop, 0.1], ['Fix the checkout tests', shop, 0.2], ['Speed up the product list', shop, 26], ['Add a sitemap', blog, 30]],
    'codex-personal': [['Review the checkout flow', shop, 0.5], ['Fix the reset link', shop, 50]],
    'opencode-zen': [['Add the install steps', blog, 0.8], ['Write the release notes', blog, 75]],
    'claude-personal': [['Plan the coupon rules', shop, 120]],
  };
  const store = { accounts: {} };
  for (const [id, rows] of Object.entries(list)) {
    store.accounts[id] = { listedAt: now, chats: rows.map(([title, cwd, hoursAgo], i) => ({ sessionId: `demo-${id}-${i}`, cwd, title, updatedAt: now - hoursAgo * H })) };
  }
  fs.writeFileSync(path.join(data, 'chats.json'), JSON.stringify(store));

  // About 16 weeks of turns, a little more each week, spread over the accounts.
  const names = { claude: 'Claude Code', codex: 'Codex', opencode: 'OpenCode' };
  const models = { claude: 'Opus', codex: 'GPT-5', opencode: 'Big Pickle' };
  const tabs = ['Switch line totals to roundMoney', 'Review the checkout flow', 'Add the install steps', 'Fix the reset link', 'Speed up the product list', 'Merge a guest cart on sign-in', 'Explain declined cards', 'Add a sitemap', 'Write the release notes', 'Require a postcode', 'Plan the coupon rules'];
  const notes = new Map();
  const weight = { 'claude-work': 1, 'claude-personal': 0.35, 'codex-personal': 0.6, 'opencode-zen': 0.25 };
  let seedNo = 7;
  const rnd = () => { seedNo = (seedNo * 16807) % 2147483647; return seedNo / 2147483647; };
  const lines = {};
  for (let day = 112; day >= 0; day--) {
    const growth = 0.5 + (112 - day) / 112;
    for (const a of accounts) {
      const turns = Math.round(rnd() * 9 * weight[a.id] * growth);
      for (let i = 0; i < turns; i++) {
        const at = new Date(now - day * 86400e3 - rnd() * 8 * 3600e3);
        const input = Math.round(2000 + rnd() * 9000);
        const output = Math.round(400 + rnd() * 3000);
        const cacheRead = Math.round(input * (4 + rnd() * 10));
        const month = at.toISOString().slice(0, 7);
        const d = new Date(Date.UTC(at.getUTCFullYear(), at.getUTCMonth(), at.getUTCDate()));
        d.setUTCDate(d.getUTCDate() + 4 - (d.getUTCDay() || 7));
        const week = `${d.getUTCFullYear()}-W${String(Math.ceil(((d - Date.UTC(d.getUTCFullYear(), 0, 1)) / 86400e3 + 1) / 7)).padStart(2, '0')}`;
        const chatNo = Math.floor(day / 3);
        const chat = `demo-${a.id}-${chatNo}`;
        const tab = tabs[(chatNo + a.id.length) % tabs.length];
        if (!notes.has(chat)) { notes.set(chat, { chat, account: a.id, accountName: `${names[a.tool]} · ${a.label}`, title: tab, first: tab, cwd: shop, at: at.toISOString() }); }
        (lines[month] = lines[month] || []).push(JSON.stringify({
          // The owner key the window gives a signed-in card: tool and identity (see the usage stub in shotmain.js).
          account: a.id, identity: `${a.tool}:${a.id}`, accountName: `${names[a.tool]} · ${a.label}`, tool: a.tool, tab, nickname: 'Deli Recep',
          chat, cwd: shop, model: models[a.tool], stop: 'end_turn', ms: Math.round(20000 + rnd() * 90000),
          tokens: { input, output, cacheRead, cacheWrite: 0, thought: 0, total: input + output + cacheRead }, at: at.toISOString(), week, month,
        }));
      }
    }
  }
  const at = (line) => JSON.parse(line).at;
  for (const [month, rows] of Object.entries(lines)) { fs.writeFileSync(path.join(data, 'usage', `${month}.jsonl`), rows.sort((x, y) => (at(x) < at(y) ? -1 : 1)).join('\n') + '\n'); }
  fs.writeFileSync(path.join(data, 'usage', 'chats.jsonl'), [...notes.values()].map((n) => JSON.stringify(n)).join('\n') + '\n');
  return { shop };
}

const tool = (o) => ({ kind: 'tool', locations: [], diffs: [], status: 'completed', input: '', output: '', title: '', note: '', ...o });

/** The three chats of the overview. */
function chats(shop, now) {
  const f = (p) => path.join(shop, p);
  const recep = {
    title: 'Switch line totals to roundMoney',
    meta: {
      state: 'permission', nickname: 'Deli Recep', queued: ['Commit if the tests pass'], steerable: [true],
      options: [{ category: 'model', currentName: 'Opus' }, { category: 'thought_level', currentName: 'High' }, { category: 'mode', currentName: 'Default' }],
      usage: { used: 41000, size: 200000 },
    },
    items: [
      { id: 'u1', kind: 'user', time: now - 6 * 60e3, text: 'Line totals are rounded with Math.round, which is off by a cent for some prices. Switch them to roundMoney, then run the pricing tests.' },
      { id: 's1', kind: 'subagent', state: 'completed', title: 'Find rounding call sites', agentType: 'Explore', prompt: 'List every place under src/pricing that rounds money with Math.round.', report: 'Two call sites: `lineTotal.js` line 4 and `discount.js` line 3.', tools: [tool({ id: 'x1', toolKind: 'search', title: 'Math.round', input: 'Math.round' }), tool({ id: 'x2', toolKind: 'read', title: 'Read lineTotal.js', input: f('src/pricing/lineTotal.js') })] },
      { id: 'a1', kind: 'agent', text: '`lineTotal` and `discount` both round with `Math.round`. Switching them to **roundMoney**:\n\n- `lineTotal.js`: the total with VAT\n- `discount.js`: the discount amount' },
      tool({ id: 'e1', toolKind: 'edit', title: 'Edit', input: f('src/pricing/lineTotal.js'), locations: [{ path: f('src/pricing/lineTotal.js'), line: 4 }], diffs: [{ path: f('src/pricing/lineTotal.js'), oldText: 'export function lineTotal(price, qty, discount, vat) {\n  const net = price * qty * (1 - discount / 100);\n  return Math.round(net * (1 + vat / 100) * 100) / 100;\n}', newText: 'export function lineTotal(price, qty, discount, vat) {\n  const net = price * qty * (1 - discount / 100);\n  const gross = net * (1 + vat / 100);\n  return roundMoney(gross);\n}' }] }),
      tool({ id: 'r1', toolKind: 'execute', title: 'git status', note: 'Show changed files', input: 'git status --short', output: ' M src/pricing/discount.js\n M src/pricing/lineTotal.js\n A CHANGES.md' }),
      { id: 'p1', kind: 'permission', title: 'Run the pricing tests', detail: 'npm test -- pricing', options: [{ id: 'o1', label: 'Allow Once', kind: 'allow_once' }, { id: 'o2', label: 'Always Allow', kind: 'allow_always' }, { id: 'o3', label: 'Reject', kind: 'reject_once' }] },
    ],
  };
  const temel = {
    title: 'Review the checkout flow',
    meta: { state: 'idle', nickname: 'Varyemez Temel', options: [{ category: 'model', currentName: 'GPT-5' }] },
    items: [{ id: 'u', kind: 'user', time: now - 30 * 60e3, text: 'Walk through the checkout flow and list what could fail.' }, { id: 'a', kind: 'agent', text: 'Three risks: the coupon is applied after VAT, a failed payment leaves the cart locked, and the address form accepts an empty postcode.' }],
  };
  const nazli = {
    title: 'Add the install steps',
    meta: { state: 'idle', nickname: 'Hayalci Nazlı', project: 'blog' },
    items: [{ id: 'u', kind: 'user', time: now - 50 * 60e3, text: 'Add the install steps to the README.' }, { id: 'a', kind: 'agent', text: 'Done: three sections, for Homebrew, the direct download and Linux.' }],
  };
  return { recep, temel, nazli };
}

/** One agent asks another through the faustian MCP server, and gets its answer. */
function relay(shop, now) {
  return {
    title: 'Fix the checkout tests',
    meta: { state: 'running', nickname: 'Deli Recep', options: [{ category: 'model', currentName: 'Opus' }, { category: 'mode', currentName: 'Default' }], peers: [{ id: 'p', nickname: 'Varyemez Temel', tool: 'codex', label: 'Personal' }], usage: { used: 23000, size: 200000 } },
    items: [
      { id: 'u1', kind: 'user', time: now - 4 * 60e3, text: 'The checkout tests fail on main. Ask Temel, who reviewed the checkout flow, what he found, then fix it.' },
      tool({ id: 'm1', toolKind: 'other', title: 'faustian · send_message to Varyemez Temel', input: '', output: 'Three risks: the coupon is applied after VAT, a failed payment leaves the cart locked, and the address form accepts an empty postcode. The failing test is the coupon one.' }),
      { id: 'u2', kind: 'user', time: now - 3 * 60e3, label: 'Varyemez Temel → Deli Recep', text: 'The coupon is applied after VAT in applyCoupon(). Apply it to the net price; checkout.test.js line 88 expects 107.10.' },
      { id: 'a1', kind: 'agent', text: 'Temel found it: the coupon was applied **after VAT**. Moving it to the net price in `applyCoupon()`, then running the checkout tests.' },
      tool({ id: 'e1', toolKind: 'edit', title: 'Edit', input: path.join(shop, 'src/checkout/applyCoupon.js'), diffs: [{ path: path.join(shop, 'src/checkout/applyCoupon.js'), oldText: 'const total = gross(cart) - coupon.amount;', newText: 'const total = gross(net(cart) - coupon.amount);' }] }),
      tool({ id: 'r1', toolKind: 'execute', title: 'npm test -- checkout', status: 'in_progress', input: 'npm test -- checkout', output: ' ✓ applies the coupon to the net price\n ✓ unlocks the cart after a failed payment' }),
    ],
  };
}

const previewFiles = ['CHANGES.md', 'reports/chart.svg', 'reports/totals.csv', 'src/pricing/money.js'];

/** The Docker view's state: the shop's compose project and a database of another project. */
function docker(shop, now) {
  const c = (id, service, image, state, status, extra) => ({ id, short: id.slice(0, 12), name: `shop-${service}-1`, service, number: 1, image, state, status, health: 'none', exitCode: 0, ports: [], crashes: 0, busy: '', cpu: null, mem: null, limit: 0, oneoff: false, ...extra });
  const services = [
    c('a1b2c3d4e5f60001', 'web', 'shop-web', 'running', 'Up 2 hours', { ports: [{ public: 3000, private: 3000 }], cpu: 2.4, mem: 182e6, health: 'healthy' }),
    c('a1b2c3d4e5f60002', 'api', 'shop-api', 'running', 'Up 2 hours', { ports: [{ public: 8080, private: 8080 }], cpu: 6.1, mem: 264e6, health: 'healthy' }),
    c('a1b2c3d4e5f60003', 'db', 'postgres:17', 'running', 'Up 2 hours', { ports: [{ public: 5432, private: 5432 }], cpu: 0.8, mem: 96e6, health: 'healthy' }),
    c('a1b2c3d4e5f60004', 'worker', 'shop-api', 'exited', 'Exited (1) 6 minutes ago', { exitCode: 1 }),
  ];
  const vm = 8 * 1024 ** 3;
  return {
    engines: [{ id: 'desktop', label: 'Docker Desktop', state: 'running', using: true }],
    engine: { id: 'desktop', label: 'Docker Desktop', state: 'running', using: true, context: 'desktop-linux' },
    tab: 'projects', searching: false, vmMemory: vm,
    projects: [
      { name: 'shop', folder: '~/Projects/shop', inFolder: true, repo: 'shop', worktree: '', running: 3, total: 4, health: 'healthy', problems: 1, notStarted: false, canCompose: true, open: true, services, cpu: 9.3, mem: 542e6, shared: false },
      { name: 'blog', folder: '~/Projects/blog', inFolder: false, repo: 'blog', worktree: '', running: 0, total: 2, health: 'none', problems: 0, notStarted: false, canCompose: true, open: false, services: [], cpu: null, mem: null, shared: false },
    ],
    other: [], otherOpen: false, images: null, volumes: null, networks: null, loading: [],
  };
}

/** The work items of the demo project, created through Faustian Link (desktop.js). */
const project = {
  title: 'Checkout, version 2',
  goal: 'A checkout that keeps the cart, takes coupons on the net price and tells the customer what went wrong.',
  items: [
    { title: 'Cart', children: [{ title: 'Keep the cart for 30 days' }, { title: 'Merge a guest cart on sign-in' }, { title: 'Show stock on each line' }] },
    { title: 'Coupons', children: [{ title: 'Apply coupons to the net price' }, { title: 'One coupon per order' }] },
    { title: 'Payment errors', children: [{ title: 'Unlock the cart after a failed payment' }, { title: 'Explain declined cards' }] },
    { title: 'Address form', children: [{ title: 'Require a postcode' }] },
  ],
  // Statuses by title: what the tree shows as done, in review, running.
  status: {
    'Keep the cart for 30 days': 'accepted', 'Merge a guest cart on sign-in': 'accepted', 'Show stock on each line': 'accepted',
    'Apply coupons to the net price': 'accepted', 'One coupon per order': 'toReview',
    'Unlock the cart after a failed payment': 'running',
  },
};

module.exports = { seed, chats, relay, previewFiles, docker, project, ACCOUNTS };
