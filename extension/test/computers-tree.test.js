// The Computers sidebar's rows (computerstree.js) over stand-ins: this computer with Computer
// Access, the linked computers in the hub's order with what this one may do there and how many
// run, their chats as the Chats panel draws them, the phones, the context values the menus go by,
// and the empty state that lets the welcome show. Also the menus of package.json, which go by the
// same context values, and that every new word is there in English and Turkish.
// Run: node test/computers-tree.test.js
const fs = require('fs');
const path = require('path');
const { model } = require('../computerstree');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(extra)); };

const words = require('../i18n-machines');
const base = require('../i18n');
base.setLanguage('en');
const t = base.t;
// A time written as the stand-in says, so the rows can be compared word for word.
const when = (ms) => (ms ? `T${ms}` : '');
const f = { t, when };

// ---- the empty state
check('nothing linked and no phone: no rows, so the welcome shows', model({ name: 'Laptop', access: { on: false }, list: [], phones: [] }, f).length === 0);
check('...also with nothing said at all', model({ name: 'Laptop' }, f).length === 0);

// ---- two computers and a phone
const desktop = {
  id: 'd1', name: 'Desktop', owner: 'self', online: true, lastSeen: 50, keepAccepting: false, version: '2.0.0',
  grants: { level: 'see' }, theirGrants: { level: 'start' },
  chats: [
    { key: 'd1:w:1', nickname: 'Temel', title: 'Fix the cart', state: 'running', toolName: 'Claude Code', account: 'Work', project: 'shop' },
    { key: 'd1:w:2', nickname: 'Dursun', title: '', state: 'permission', toolName: 'Codex', account: 'Home', project: '' },
    { key: 'd1:w:3', nickname: 'Idle one', title: '', state: 'idle', toolName: 'Codex', account: 'Home', project: 'site' },
  ],
};
const server = { id: 's1', name: 'Server', owner: 'other', online: false, lastSeen: 100, since: 120, error: 'refused', grants: { level: 'none' }, theirGrants: { level: 'steer' }, chats: [] };
const fresh = { id: 'n1', name: 'New', owner: 'self', online: false, keepAccepting: true, grants: { level: 'none' }, chats: [] };
const phone = { id: 'p1', name: 'Pixel', online: true, lastSeen: 10 };
const oldPhone = { id: 'p2', name: 'Old iPhone', online: false, lastSeen: 20 };
const rows = model({ name: 'Laptop', access: { on: true, expiresAt: 999 }, list: [desktop, server, fresh], phones: [phone, oldPhone] }, f);

check('the order: this computer, the computers as the hub lists them, then the phones', rows.map((r) => r.label).join(' | ') === 'Laptop | Desktop | Server | New | Phones', rows.map((r) => r.label));
const [here, d, s, n, phones] = rows;
check('this computer: its name, and Computer Access on until when', here.kind === 'here' && here.description === 'This Computer · access on until T999' && here.icon === 'device-desktop' && here.color === 'charts.green', here);
check('...its menu turns access off', here.contextValue === 'here accessOn');
const off = model({ name: 'Laptop', access: { on: false }, list: [desktop], phones: [] }, f)[0];
check('...or, when access is off, says so and its menu turns it on', off.description === 'This Computer · access off' && off.contextValue === 'here accessOff' && !off.color, off);

check('an online computer: online, the level this computer has there, how many run', d.description === 'online · Start Agents there · 2 running', d.description);
check('...a green circle, opened, with its own id', d.icon === 'circle-filled' && d.color === 'charts.green' && d.expanded && d.id === 'computer:d1' && d.machine === 'd1', d);
check('...its menus: online, Start There (this computer may start agents there), Keep Accepting (one of mine)', d.contextValue === 'computer online start keep', d.contextValue);
check('...its tooltip says what each may do, and its version', d.tooltip.split('\n').join('|') === 'Desktop|online|This computer may: Start Agents|It may here: See|Faustian 2.0.0', d.tooltip);
check('an offline computer: offline since when, grey, what it may do there; running only when known', s.description === 'offline since T120 · Steer there' && s.icon === 'circle-outline' && s.color === 'disabledForeground', s);
check('...no Start There while offline, nor Keep Accepting for one that is not mine', s.contextValue === 'computer offline', s.contextValue);
check('...its last problem is in the tooltip', /last problem: refused/.test(s.tooltip), s.tooltip);
check('a computer never seen and never allowed anything: not seen yet, Nothing there; kept accepting', n.description === 'not seen yet · Nothing there' && n.contextValue === 'computer offline kept', n);
const startOffline = model({ name: 'L', access: {}, list: [{ ...desktop, online: false }], phones: [] }, f)[1];
check('Start An Agent There is not offered on a computer that is offline', !/\bstart\b/.test(startOffline.contextValue) && /2 running/.test(startOffline.description), startOffline);

// ---- chats
const [c1, c2, c3] = d.children;
check('its chats, in its order, titled as the Chats panel titles them', d.children.map((c) => c.label).join(' | ') === 'Fix the cart | Dursun | Idle one', d.children.map((c) => c.label));
check('a titled running chat: the state, the name with tool and account, the project', c1.description === 'running · Temel · Claude Code · Work · shop' && c1.icon === 'sync~spin', c1);
check('a chat waiting for you: needs you, with a bell; no project, no empty part', c2.description === 'needs you · Codex · Home' && c2.icon === 'bell-dot' && c2.color === 'charts.yellow', c2);
check('an idle chat wears no state', c3.description === 'Codex · Home · site' && c3.icon === 'comment', c3);
check('a click opens the remote chat tab with its key; the row knows its computer', c1.command.command === 'faustian.machines.openChat' && c1.command.args[0] === 'd1:w:1' && c1.machine === 'd1' && c1.contextValue === 'chat' && c1.id === 'chat:d1:w:1', c1);
check('...its tooltip says on which computer', c1.tooltip.endsWith('Desktop · running'), c1.tooltip);
check('a computer with no chat: one line, "No chats", with no menu of its own', s.children.length === 1 && s.children[0].label === 'No chats' && s.children[0].contextValue === 'noChats' && !s.children[0].command, s.children);

// ---- phones
check('the phones: one group, with how many', phones.kind === 'phones' && phones.description === '2' && phones.icon === 'device-mobile', phones);
check('...each phone: online, or when last seen; its menu removes it', phones.children.map((p) => `${p.label}:${p.description}:${p.contextValue}:${p.phone}`).join('|') === 'Pixel:online:phone:p1|Old iPhone:last seen T20:phone:p2', phones.children);
const noPhones = model({ name: 'Laptop', access: {}, list: [desktop], phones: [] }, f);
check('no phone paired: no Phones group', !noPhones.some((r) => r.kind === 'phones') && noPhones.length === 2);
const onlyPhones = model({ name: 'Laptop', access: { on: false }, list: [], phones: [phone] }, f);
check('a phone but no computer: this computer, a line that none is linked (Let Another Computer In), the phones', onlyPhones.map((r) => r.kind).join() === 'here,none,phones' && onlyPhones[1].label === 'No other computer is linked yet.' && onlyPhones[1].command.command === 'faustian.machines.letIn', onlyPhones);

// ---- Turkish
base.setLanguage('tr');
const tr = model({ name: 'Dizüstü', access: { on: false }, list: [desktop, server], phones: [phone] }, { ...f, t: base.t });
check('in Turkish: this computer, the levels, running and the empty line', tr[0].description === 'Bu Bilgisayar · erişim kapalı' && tr[1].description === 'bağlı · orada Ajan Başlatma · 2 çalışıyor' && tr[2].children[0].label === 'Sohbet yok' && tr[3].label === 'Telefonlar', tr.map((r) => r.description));
base.setLanguage('en');

// ---- the menus in package.json go by these context values
const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));
const c = pkg.contributes;
const bar = c.viewsContainers.activitybar.map((x) => x.id);
check('its own activity bar container, right after Projects, with its icon', bar.indexOf('faustian-computers') === bar.indexOf('faustian-projects') + 1 && c.viewsContainers.activitybar.find((x) => x.id === 'faustian-computers').icon === 'media/computers.svg' && fs.existsSync(path.join(__dirname, '..', 'media', 'computers.svg')), bar);
check('...holding the tree view, with a welcome', c.views['faustian-computers'].map((v) => v.id).join() === 'faustian.computers' && c.viewsWelcome.some((w) => w.view === 'faustian.computers'));
const svg = fs.readFileSync(path.join(__dirname, '..', 'media', 'computers.svg'), 'utf8');
check('the icon: 24 by 24, drawn in currentColor', /width="24" height="24" viewBox="0 0 24 24"/.test(svg) && /stroke="currentColor"/.test(svg) && !/#[0-9a-f]{3,6}/i.test(svg));
const menus = c.menus['view/item/context'].filter((m) => m.when.includes('view == faustian.computers'));
// A tiny reading of the `when` clauses these menus use: viewItem =~ /re/ and viewItem == value.
const shows = (m, value) => {
  const re = /viewItem =~ \/(.+?)\/(?:\s|$)/.exec(m.when);
  if (re) { return new RegExp(re[1]).test(value); }
  const eq = /viewItem == (\S+)/.exec(m.when);
  return !!eq && eq[1] === value;
};
const offered = (value) => [...new Set(menus.filter((m) => shows(m, value)).map((m) => m.command))].sort().join(' ');
check('an online computer I may start on: start there, what it may do, rename, keep accepting, reconnect link, unpair', offered(d.contextValue) === 'faustian.machines.grants faustian.machines.keepOn faustian.machines.reconnectLink faustian.machines.rename faustian.machines.startThere faustian.machines.unpair', offered(d.contextValue));
check('an offline one that is not mine: no start, no keep, but Reconnect', offered(s.contextValue) === 'faustian.machines.grants faustian.machines.reconnect faustian.machines.reconnectLink faustian.machines.rename faustian.machines.unpair', offered(s.contextValue));
check('a kept one: Stop Keeping It Accepted instead', offered(n.contextValue).includes('faustian.machines.keepOff') && !offered(n.contextValue).includes('keepOn'));
check('this computer: turn access off, or on', offered('here accessOn') === 'faustian.machines.accessOff' && offered('here accessOff') === 'faustian.machines.accessOn');
check('a chat opens; a phone is removed; the empty line and the groups have no menu', offered('chat') === 'faustian.machines.openChat' && offered('phone') === 'faustian.remote.removePhone' && offered('noChats') === '' && offered('phones') === '' && offered('none') === '');
check('inline: access on the row of this computer, Start There and What It May Do Here on a computer, Remove on a phone',
  menus.filter((m) => m.group.startsWith('inline')).map((m) => m.command).sort().join(' ') === 'faustian.machines.accessOff faustian.machines.accessOn faustian.machines.grants faustian.machines.startThere faustian.remote.removePhone');
const title = c.menus['view/title'].filter((m) => m.when === 'view == faustian.computers' && m.group.startsWith('navigation')).sort((a, b) => a.group.localeCompare(b.group)).map((m) => m.command);
check('the title buttons: Let Another Computer In, Add A Computer, Open The Computers Page, Refresh', title.join() === 'faustian.machines.letIn,faustian.machines.add,faustian.machines.openPage,faustian.machines.refresh', title);
const palette = new Set(c.menus.commandPalette.filter((m) => m.when === 'false').map((m) => m.command));
check('the row actions are not offered in the command palette, where no row is picked', menus.every((m) => palette.has(m.command)));
const declared = new Set(c.commands.map((x) => x.command));
check('every command in these menus is declared', [...menus, ...c.menus['view/title']].every((m) => declared.has(m.command)));

// ---- the words, in English and Turkish
const en = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.nls.json'), 'utf8'));
const trNls = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.nls.tr.json'), 'utf8'));
const used = JSON.stringify(c).match(/%[\w.]+%/g).map((x) => x.slice(1, -1));
check('every %word% of package.json is in English and Turkish', used.every((k) => en[k] && trNls[k]), used.filter((k) => !en[k] || !trNls[k]));
check('the sidebar\'s words are in both tables', ['mcTreeAccessOn', 'mcTreeAccessOff', 'mcTreeCan', 'mcTreeNoChats', 'mcTreePhones'].every((k) => words.en[k] && words.tr[k]));
check('the welcome has its two buttons, in both languages', [en, trNls].every((x) => /\(command:faustian\.machines\.letIn\)/.test(x['views.computersWelcome']) && /\(command:faustian\.machines\.add\)/.test(x['views.computersWelcome'])));

console.log(`computers tree: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
