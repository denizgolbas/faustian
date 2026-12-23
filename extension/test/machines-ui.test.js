// The screens of Faustian across computers (machinesui.js) over a stand-in for the editor: two
// real hubs in scratch homes, a window on each with the real window code. Let Another Computer In
// and Add A Computer through their commands, the Computers page's state and actions, what the
// Chats panel and the chat tabs are told about computers, another computer's chat in a tab (live,
// sending, read-only with See, offline with the outbox), its read-only files and diffs, and New
// Agent's "Where?" step starting an agent on the other computer.
// Run: node test/machines-ui.test.js
const fs = require('fs');
const path = require('path');
const { computer, until, sleep } = require('./machines-fakes');

async function main() {
  const A = await computer('Laptop');
  const B = await computer('Desktop');
  process.on('exit', () => { A.clean(); B.clean(); });
  process.env.HOME = A.home; process.env.USERPROFILE = A.home;
  const { check, counts, fakeWindow } = require('./fakes');
  const i18n = require('../i18n');
  const noMethods = { 'faustian.remote.methods': [], 'faustian.remote.lanPort': 1 };
  const wa = await fakeWindow('Laptop', { ...noMethods, 'faustian.machines.name': 'Laptop' }, { home: A.home, ui: true });
  const wb = await fakeWindow('Desktop', { ...noMethods, 'faustian.machines.name': 'Desktop' }, { home: B.home, ui: true });
  const yes = (text, buttons) => buttons.find((b) => b === i18n.t('mcPairYes')) || buttons[0];
  wa.answer = yes;
  wb.answer = yes;
  const shop = path.join(B.home, 'shop');
  fs.mkdirSync(shop, { recursive: true });
  fs.writeFileSync(path.join(shop, 'notes.md'), '# Notes\nship it\n');
  fs.writeFileSync(path.join(shop, '.env'), 'TOKEN=SECRET-ENV-5150\n');
  wb.projects = [{ path: shop, name: 'shop' }];

  check('with no other computer: no chip on the tabs, no computers in the Chats panel', wa.ui.chipHere() === null && wa.ui.forChats() === null);

  // ---- pairing through the commands
  await wb.commands.get('faustian.machines.letIn')();
  check('Let Another Computer In copies a pairing link', /^faustian-pair:[^#]+#c=/.test(wb.clipboard), wb.clipboard.slice(0, 20));
  wa.input = () => wb.clipboard;
  await wa.commands.get('faustian.machines.add')();
  await until(() => wa.machines.list().some((m) => m.name === 'Desktop' && m.online) && wb.machines.list().some((m) => m.name === 'Laptop' && m.online));
  check('Add A Computer with the pasted link pairs them; both were asked with the six digits', wa.machines.list().length === 1 && wa.warnings.some((w) => /Pair with "Desktop"/.test(w)) && wb.warnings.some((w) => /Let "Laptop" connect/.test(w)), [wa.warnings, wb.warnings]);
  const desktop = wa.machines.list()[0];

  // ---- the Computers page
  await wa.commands.get('faustian.machines.openPage')();
  const page = wa.panels.find((p) => p.viewType === 'faustian.machinesTab');
  await page.fromPage({ type: 'ready' });
  const lastState = () => [...page.posted].reverse().find((m) => m.type === 'state');
  check('the Computers page lists the desktop: online, what each may do', lastState() && lastState().name === 'Laptop' && lastState().list[0].name === 'Desktop' && lastState().list[0].online && lastState().list[0].canThere === 'steer' && lastState().list[0].canHere === 'none', lastState());
  check('the Chats panel gets this computer and the desktop, and was redrawn', wa.ui.forChats() && wa.ui.forChats().here === 'Laptop' && wa.ui.forChats().list[0].name === 'Desktop' && wa.chatsRefreshed > 0);
  check('this computer\'s tabs get the chip with its name', wa.ui.chipHere() && wa.ui.chipHere().name === 'Laptop' && wa.ui.chipHere().online);

  // ---- the Computers sidebar
  await wa.commands.get('faustian.machines.show')();
  check('Computers (the Chats panel\'s monitor icon, the status bar item) brings the sidebar forward', wa.executed.some((x) => x[0] === 'faustian.computers.focus'));
  const tree = wa.trees.get('faustian.computers');
  const top = () => tree.getChildren();
  const node = (label) => top().find((n) => n.label === label);
  check('the sidebar: this computer first, then the desktop, online, with no chat there yet', top()[0].kind === 'here' && top()[0].label === 'Laptop' && top()[1].label === 'Desktop' && /^online · Steer there · 0 running$/.test(top()[1].description) && tree.getChildren(top()[1]).map((n) => n.label).join() === 'No chats', top().map((n) => [n.label, n.description]));
  const deskItem = tree.getTreeItem(node('Desktop'));
  check('...its row: a green circle, open, and the menus of an online computer it may not start agents on', deskItem.iconPath.id === 'circle-filled' && deskItem.iconPath.color.id === 'charts.green' && deskItem.collapsibleState === 2 && /^computer online\b/.test(deskItem.contextValue) && !/\bstart\b/.test(deskItem.contextValue), deskItem);
  check('...this computer says whether Computer Access is on', top()[0].contextValue === `here ${wa.machines.access().on ? 'accessOn' : 'accessOff'}` && top()[0].description.startsWith('This Computer · access '), top()[0]);
  const redrawnBefore = wa.redrawn.get('faustian.computers');

  // ---- another computer's chat in a tab
  const temel = wb.openChat('Varyemez Temel', { cwd: shop, brain: async (text) => `Temel heard: ${text}` });
  await until(() => (wa.ui.forChats().list[0].chats || []).some((x) => x.nickname === 'Varyemez Temel'));
  const remoteRow = wa.ui.forChats().list[0].chats.find((x) => x.nickname === 'Varyemez Temel');
  check('the Chats panel shows the desktop\'s chat under it', !!remoteRow && remoteRow.key.startsWith(`${desktop.id}:`));
  const chatNode = tree.getChildren(node('Desktop'))[0];
  check('...and the sidebar, redrawn when the hub said so, under the desktop: the Chats panel\'s row', wa.redrawn.get('faustian.computers') > redrawnBefore && chatNode.kind === 'chat' && chatNode.label === 'Varyemez Temel' && chatNode.description === `${remoteRow.who} · shop` && chatNode.key === remoteRow.key, chatNode);
  check('its row says the name once: the title, then the tool and account, and the project', remoteRow && remoteRow.title === 'Varyemez Temel' && !remoteRow.who.includes('Varyemez Temel') && remoteRow.project === 'shop', remoteRow);
  const tab = wa.ui.openRemote(remoteRow.key);
  check('it opens in a tab titled with the computer', tab && tab.panel.title === 'Varyemez Temel · Desktop', tab && tab.panel.title);
  await tab.panel.fromPage({ type: 'ready' });
  const updates = () => tab.panel.posted.filter((m) => m.type === 'update');
  await until(() => updates().some((u) => u.full && u.meta.nickname === 'Varyemez Temel'));
  const first = updates().find((u) => u.full);
  check('the tab gets the chat with the computer\'s chip, and nothing to hand over to or link here', first && first.meta.machine.name === 'Desktop' && first.meta.machine.online && !first.meta.remote.readOnly && first.meta.accounts.length === 0 && first.meta.peers.length === 0, first && first.meta);
  check('opening it again brings the same tab forward', wa.ui.openRemote(remoteRow.key) === tab && tab.panel.revealed === 1);
  const click = tree.getTreeItem(chatNode).command;
  check('a click on the chat in the sidebar opens its tab', click.command === 'faustian.machines.openChat' && await wa.commands.get(click.command)(...click.arguments) === tab && tab.panel.revealed === 2, click);
  await tab.panel.fromPage({ type: 'send', text: 'hello from the tab' });
  await until(() => updates().some((u) => (u.items || []).some((i) => i.kind === 'agent' && /Temel heard: hello from the tab/.test(i.text))), 8000);
  check('a message from the tab reaches the desktop, and the reply streams into the tab', temel.items.some((i) => i.kind === 'user' && i.text === 'hello from the tab') && updates().some((u) => (u.items || []).some((i) => /Temel heard/.test(i.text || ''))));

  // ---- read-only files and diffs
  await tab.panel.fromPage({ type: 'openFile', path: 'notes.md' });
  const doc = wa.shown[wa.shown.length - 1];
  check('a file of the chat opens read-only from the desktop', doc && doc.uri.scheme === 'faustian-remote' && /ship it/.test(doc.text), doc);
  const warned = wa.warnings.length;
  await tab.panel.fromPage({ type: 'openFile', path: '.env' });
  check('.env is refused, with a warning', wa.warnings.length === warned + 1 && /not shown to another computer/.test(wa.warnings[wa.warnings.length - 1]), wa.warnings.slice(-1));
  temel.append({ kind: 'tool', title: 'Edit a.txt', diffs: [{ path: path.join(shop, 'a.txt'), oldText: 'old line', newText: 'new line' }] });
  await until(() => tab.items.size && [...tab.items.values()].some((i) => i.diffs));
  const edit = [...tab.items.values()].find((i) => i.diffs);
  await tab.panel.fromPage({ type: 'openDiff', item: edit.id, index: 0 });
  const diff = wa.executed.find((x) => x[0] === 'vscode.diff');
  const provider = wa.providers.get('faustian-remote');
  check('an edit\'s diff opens from what the tab has, both sides read-only', diff && provider.provideTextDocumentContent(diff[1]) === 'old line' && provider.provideTextDocumentContent(diff[2]) === 'new line' && /a\.txt on Desktop/.test(diff[3]), diff);

  // ---- See only: the composer goes, the banner says why
  await wb.commands.get('faustian.machines.openPage')();
  const pageB = wb.panels.find((p) => p.viewType === 'faustian.machinesTab');
  const laptopId = wb.machines.list()[0].id;
  wb.pick = (items) => items.find((i) => i.level === 'see');
  await pageB.fromPage({ type: 'grants', id: laptopId });
  await until(() => updates().some((u) => u.meta.remote && u.meta.remote.readOnly));
  const seeOnly = [...updates()].reverse().find((u) => u.meta.remote.readOnly);
  check('with See only the laptop\'s tab is read-only, and says so', seeOnly && /lets this computer see its chats/.test(seeOnly.meta.remote.banner), seeOnly && seeOnly.meta.remote);
  check('...and What It May Do Here was offered with its four levels, and its agents switch (off)', wb.picks.some((p) => p.items.filter((i) => i.level).length === 4 && p.items.filter((i) => i.level).every((i) => i.detail) && p.items.some((i) => i.agents === true && !i.label.includes('$(check)'))));
  wb.pick = (items) => items.find((i) => i.level === 'start') || items.find((i) => i.value === 'projects');
  await pageB.fromPage({ type: 'grants', id: laptopId });
  await until(() => (wa.machines.list()[0].theirGrants || {}).level === 'start' && wb.machines.list()[0].grants.level === 'start');
  check('Start Agents, in known projects, saved', wb.machines.list()[0].grants.level === 'start' && wb.machines.list()[0].grants.folders === 'projects', wb.machines.list()[0].grants);
  await until(() => /\bstart\b/.test(node('Desktop').contextValue));
  check('the laptop\'s sidebar now offers Start An Agent There on the desktop, and says what it may do there', /\bstart\b/.test(node('Desktop').contextValue) && /Start Agents there/.test(node('Desktop').description), node('Desktop'));

  // ---- New Agent: where?
  const picks = [];
  wa.pick = (items, options) => {
    picks.push(options && options.placeHolder);
    if (items.some((i) => i.id === 'here')) { return items.find((i) => i.id === desktop.id); }
    if (items.some((i) => i.account)) { return items.find((i) => i.account.id === 'acc-claude'); }
    if (items.some((i) => i.path)) { return items.find((i) => i.path === shop); }
    return items.find((i) => i.on === false);
  };
  wa.input = () => 'Say hi';
  const panelsBefore = wa.panels.length;
  const started = await wa.ui.startThere(await wa.ui.pickWhere());
  check('New Agent asks where, then which of the desktop\'s accounts and folders', picks[0] === 'Where should the agent run?' && picks.includes('An account of Desktop') && picks.includes('A folder on Desktop'), picks);
  const accountPick = wa.picks.find((p) => p.options && p.options.placeHolder === 'An account of Desktop');
  check('...the accounts say whose usage it is, with what is left, and no folder of theirs', accountPick.items.every((i) => i.detail === 'Usage counts against Desktop\'s account.') && accountPick.items[0].description === 'win5h 30%' && !JSON.stringify(accountPick.items).includes('accounts'), accountPick.items);
  check('...the agent starts on the desktop and opens here in a tab', started && wa.panels.length === panelsBefore + 1 && / · Desktop$/.test(started.panel.title) && [...wb.open.values()].some((x) => x.cwd === shop && x !== temel), started && started.panel.title);

  // ---- offline: the banner, and a message waits in the outbox
  wa.answer = (text, buttons) => (/Will be sent when/.test(text) ? undefined : yes(text, buttons));
  await wb.commands.get('faustian.machines.accessOff')();
  await until(() => !wa.machines.list()[0].online, 8000);
  await until(() => node('Desktop').contextValue.startsWith('computer offline'));
  check('Turn Off Computer Access on the desktop: the laptop\'s sidebar shows it offline, grey, since when, with Reconnect', /^offline since /.test(node('Desktop').description) && node('Desktop').icon === 'circle-outline' && !/\bstart\b/.test(node('Desktop').contextValue), node('Desktop'));
  await until(() => updates().some((u) => !u.meta.machine.online));
  const off = [...updates()].reverse().find((u) => !u.meta.machine.online);
  check('offline: the chip turns grey and the banner says since when', off && /is offline since/.test(off.meta.remote.banner), off && off.meta.remote);
  await tab.panel.fromPage({ type: 'send', text: 'while you were away' });
  check('a message typed then waits in the outbox, and the user is told', wa.questions.some((q) => /Will be sent when Desktop is back: while you were away/.test(q)), wa.questions.slice(-2));
  await tab.panel.fromPage({ type: 'decide', item: 'x', option: 'y' });
  check('a card answered then is refused: Desktop is offline', /Desktop is offline/.test(wa.warnings[wa.warnings.length - 1]), wa.warnings.slice(-1));
  await wb.commands.get('faustian.machines.accessOn')();
  await until(() => temel.items.some((i) => i.kind === 'user' && i.text === 'while you were away'), 40000);
  check('...and is delivered when the desktop is back', temel.items.filter((i) => i.text === 'while you were away').length === 1);
  await until(() => wa.machines.list()[0].online);

  // ---- the row model of another computer's chat, and the version the page shows
  const row = wa.ui.chatRow({ key: 'mx:1', nickname: 'Long task', title: '', state: 'running', toolName: 'Claude Code', account: 'Work', project: 'shop-b' });
  check('a chat with no title of its own: the name as the title, said once', row.title === 'Long task' && row.who === 'Claude Code · Work' && row.project === 'shop-b' && row.badge === 'run', row);
  const titled = wa.ui.chatRow({ key: 'mx:2', nickname: 'Temel', title: 'Fix the cart', state: 'permission', toolName: 'Codex', account: 'Home', project: '' });
  check('a titled chat: the title, then the name, tool and account; waiting for you is a warning badge', titled.title === 'Fix the cart' && titled.who === 'Temel · Codex · Home' && titled.badge === 'wait', titled);
  check('an idle chat wears no badge, an unknown state none either', wa.ui.chatRow({ key: 'k', nickname: 'a', state: 'idle' }).badge === null && wa.ui.chatRow({ key: 'k', nickname: 'a', state: 'odd' }).badge === null);
  const words = require('../i18n-machines');
  check('every state badge has its words in English and Turkish', ['starting', 'running', 'permission', 'failed', 'ended'].every((st) => words.en[`mcSt${st}`] && words.tr[`mcSt${st}`]) && words.en.mcNoChatsHere && words.tr.mcNoChatsHere);
  const { appVersion } = require('../appversion');
  const app = path.join(A.home, 'app');
  const ext = path.join(app, 'extensions', 'faustian');
  fs.mkdirSync(ext, { recursive: true });
  fs.writeFileSync(path.join(ext, 'package.json'), JSON.stringify({ version: '0.1.79' }));
  check('outside the app, the version is the extension\'s', appVersion(ext) === '0.1.79');
  fs.writeFileSync(path.join(app, 'product.json'), JSON.stringify({ faustianVersion: '2.0.0-beta.2' }));
  check('in the app, the version is the app\'s (product.json), as faustian --version says', appVersion(ext) === '2.0.0-beta.2');
  check('the Computers page shows the version the other computer runs: the app\'s', lastState().list[0].version === appVersion(), lastState().list[0]);

  // ---- rename and unpair from the page
  // What the hub would refuse is said while typing, in the user's words; never the hub's English.
  wa.input = (o) => { wa.validated = ['ab:cd', 'deadbeef', '  ', 'Big Desktop'].map((v) => o.validateInput(v)); return 'deadbeef'; };
  const renameWarned = wa.warnings.length;
  await wa.commands.get('faustian.machines.rename')(node('Desktop'));
  await sleep(200);
  const bad = require('../i18n').t('mcRenameBad');
  check('Rename says a bad name while it is typed (":", eight hex digits, empty)', wa.validated.slice(0, 3).every((x) => x === bad) && wa.validated[3] === '', JSON.stringify(wa.validated));
  check('...and a name the hub refuses is said in the user\'s words', wa.warnings.slice(renameWarned).length === 1 && wa.warnings[renameWarned] === bad && wa.machines.list()[0].name === 'Desktop', JSON.stringify(wa.warnings.slice(renameWarned)));
  wa.input = () => 'Big Desktop';
  await wa.commands.get('faustian.machines.rename')(node('Desktop'));
  await until(() => wa.machines.list()[0].name === 'Big Desktop');
  check('Rename from the sidebar', wa.machines.list()[0].name === 'Big Desktop' && !!node('Big Desktop'));
  await page.fromPage({ type: 'unpair', id: desktop.id });
  await until(() => !wa.machines.list().length && !wb.machines.list().length);
  check('Unpair from the Computers page unpairs both', !wa.machines.list().length && !wb.machines.list().length && wa.ui.forChats() === null);
  check('...and the sidebar is empty again, so its welcome shows', tree.getChildren().length === 0);

  check('no secret crossed into the laptop\'s window', !JSON.stringify([wa.panels.map((p) => p.posted), wa.logs]).includes('SECRET-ENV'));
  await sleep(200);
  const { passed, failed } = counts();
  console.log(`machines ui: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); console.log('FAIL crashed'); process.exit(1); });
