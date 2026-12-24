// The Faustian shell (shell/window.js) over a stand-in for the editor's API: which area shows what,
// how the tabs move the area, and the colour tokens (media/shared/tokens.css and the colours in
// package.json). Run: node test/shell.test.js
const fs = require('fs');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const REPO = path.join(ROOT, '..');

// ------------------------------------------------------------ the editor's API, stood in for

class TabInputWebview { constructor(viewType) { this.viewType = viewType; } }
class TabInputText { constructor(uri) { this.uri = uri; } }

/** A window with tab groups, commands and webview panels; `ran` keeps the commands run, in order. */
function fakeEditor(settings = {}) {
  const ed = { ran: [], commands: new Map(), panels: [], tabListeners: [], settings: { 'faustian.shell.enabled': true, ...settings } };
  const group = { tabs: [], activeTab: null, isActive: true, viewColumn: 1 };
  ed.group = group;
  /** Adds a tab, in front when `active`; a webview tab with `viewType`, else a text tab. */
  ed.addTab = (label, viewType, active = true) => {
    const tab = { label, input: viewType ? new TabInputWebview(`mainThreadWebview-${viewType}`) : new TabInputText({ path: `/${label}` }), group, get isActive() { return group.activeTab === tab; } };
    group.tabs.push(tab);
    if (active) { ed.activate(tab); }
    return tab;
  };
  ed.activate = (tab) => { group.activeTab = tab; for (const fn of ed.tabListeners) { fn(); } };
  ed.vscode = {
    ViewColumn: { One: 1, Active: -1, Beside: -2 },
    TabInputWebview, TabInputText,
    Uri: { joinPath: (base, ...parts) => ({ fsPath: path.join(base.fsPath || '', ...parts), path: [base.path || '', ...parts].join('/') }), file: (p) => ({ fsPath: p, path: p }) },
    commands: {
      registerCommand: (id, fn) => { ed.commands.set(id, fn); return { dispose() {} }; },
      executeCommand: async (id, ...args) => { ed.ran.push(args.length ? `${id} ${args.join(' ')}` : id); },
    },
    workspace: { getConfiguration: (section) => ({ get: (key) => ed.settings[`${section}.${key}`] }) },
    window: {
      registerWebviewPanelSerializer: () => ({ dispose() {} }),
      showQuickPick: async () => undefined,
      showTextDocument: async (uri) => { ed.ran.push(`show ${uri.path}`); },
      tabGroups: {
        get all() { return [group]; },
        get activeTabGroup() { return group; },
        onDidChangeTabs: (fn) => { ed.tabListeners.push(fn); return { dispose() {} }; },
        close: async (tabs) => { for (const t of [].concat(tabs)) { group.tabs.splice(group.tabs.indexOf(t), 1); if (group.activeTab === t) { group.activeTab = group.tabs[0] || null; } } },
      },
      createWebviewPanel: (viewType, title) => {
        const listeners = { message: [], dispose: [], state: [] };
        const panel = {
          viewType, title, active: true, visible: true, viewColumn: 1, posted: [],
          webview: { html: '', options: {}, cspSource: 'fake:', asWebviewUri: (u) => u.path, postMessage: (m) => { panel.posted.push(m); return Promise.resolve(true); }, onDidReceiveMessage: (fn) => { listeners.message.push(fn); return { dispose() {} }; } },
          reveal: () => { panel.revealed = (panel.revealed || 0) + 1; const t = group.tabs.find((x) => x.panel === panel); if (t) { ed.activate(t); } },
          onDidChangeViewState: (fn) => { listeners.state.push(fn); return { dispose() {} }; },
          onDidDispose: (fn) => { listeners.dispose.push(fn); return { dispose() {} }; },
          dispose: () => { for (const fn of listeners.dispose) { fn(); } },
          fromPage: (m) => { for (const fn of listeners.message) { fn(m); } },
        };
        const tab = ed.addTab(title, viewType);
        tab.panel = panel;
        ed.panels.push(panel);
        return panel;
      },
    },
  };
  return ed;
}

let current = null;
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_shell__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: new Proxy({}, { get: (_, k) => current.vscode[k] }) };

const { Shell, DRAWN } = require('../shell/window');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A shell in a fake editor, started; `deps` stands in for the extension's side. */
async function started(settings) {
  current = fakeEditor(settings);
  const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT } };
  const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: () => {}, newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}) });
  shell.activate();
  await sleep(250);
  return { ed: current, shell };
}

async function main() {
  // ---- step 1 of the migration: the shell draws Pano, the editor's views are the other areas
  {
    check('step 1: the shell draws Pano only', DRAWN.join() === 'pano', DRAWN);
    const { ed, shell } = await started();
    check('at start the shell opens on Pano', shell.area === 'pano' && ed.panels.length === 1 && ed.group.activeTab.panel === ed.panels[0], shell.area);
    const state = ed.panels[0].posted.filter((m) => m.type === 'state').pop();
    check('the page is told which areas it draws', state && state.drawn.join() === 'pano', state);
    ed.ran.length = 0;
    await shell.setArea('ajanlar');
    check('Ajanlar opens the Chats view', ed.ran.includes('faustian.chats.focus'), ed.ran);
    await shell.setArea('projeler');
    check('Projeler opens the Projects container', ed.ran.includes('workbench.view.extension.faustian-projects'), ed.ran);
    await shell.setArea('isler');
    check('İşler opens the Jobs view', ed.ran.includes('faustian.jobs.focus'), ed.ran);
    await shell.setArea('pano');
    check('Pano closes the side bar and panel and shows the shell', ['workbench.action.closeSidebar', 'workbench.action.closePanel'].every((c) => ed.ran.includes(c)) && ed.group.activeTab.panel === ed.panels[0], ed.ran);
    await sleep(250);
    ed.addTab('notes.md');
    check('a file tab coming to the front is Kod', shell.area === 'kod', shell.area);
    ed.addTab('Chat', 'faustianChat');
    check('a chat tab coming to the front is Ajanlar', shell.area === 'ajanlar', shell.area);
    // Kod's own parts (shell/kod.js) come with Kod, picked or reached by a file tab.
    let kod = 0;
    shell.onKod = () => { kod++; };
    ed.ran.length = 0;
    await shell.setArea('kod');
    check('Kod shows its own parts instead of the explorer', kod === 1 && !ed.ran.includes('workbench.view.explorer'), [kod, ed.ran]);
    await shell.setArea('pano');
    await sleep(250);
    ed.addTab('other.md');
    check('a file tab bringing Kod shows its parts too', shell.area === 'kod' && kod === 2, [shell.area, kod]);
    shell.onKod = null;
  }
  // ---- the chats of last time come back at start without moving the window off Pano
  {
    const { ed, shell } = await started();
    check('before: Pano is shown', shell.area === 'pano' && ed.group.activeTab.panel === ed.panels[0]);
    shell.quietly(() => { ed.addTab('Lucky Jack', 'faustianChat'); ed.addTab('Grumpy Fred', 'faustianChat'); });
    check('while they come back the area stays Pano', shell.area === 'pano', shell.area);
    await sleep(400);
    check('afterwards the shell is in front again and the area is still Pano', shell.area === 'pano' && ed.group.activeTab.panel === ed.panels[0], [shell.area, ed.group.activeTab.label]);
    await shell.setArea('kod');
    await sleep(250);
    shell.quietly(() => ed.addTab('Captain Pete', 'faustianChat'));
    await sleep(400);
    check('in Kod the shell does not come to the front', shell.area === 'kod' && ed.group.activeTab.label === 'Captain Pete', [shell.area, ed.group.activeTab.label]);
    ed.addTab('Busy Bertie', 'faustianChat');
    check('a chat tab opened afterwards moves the area as before', shell.area === 'ajanlar', shell.area);
  }
  {
    const { ed, shell } = await started({ 'faustian.shell.enabled': false });
    check('with the setting off no shell opens', ed.panels.length === 0 && shell.panel === null);
  }

  // ---- colours: one list of tokens, read from the theme, never written by hand
  {
    const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
    const colors = new Map(pkg.contributes.colors.map((c) => [c.id, c.defaults]));
    const css = fs.readFileSync(path.join(ROOT, 'media', 'shared', 'tokens.css'), 'utf8');
    const tokens = [...css.matchAll(/--([a-z0-9-]+): var\(--vscode-(faustian-[A-Za-z0-9]+), (#[0-9a-f]+)\);/g)].map((m) => ({ name: m[1], id: m[2].replace('-', '.'), dark: m[3] }));
    check('tokens.css maps every token to a colour Faustian contributes', tokens.length >= 40 && tokens.every((t) => colors.has(t.id)), tokens.filter((t) => !colors.has(t.id)).map((t) => t.id));
    check('each token falls back to its dark default', tokens.every((t) => colors.get(t.id).dark === t.dark), tokens.filter((t) => colors.get(t.id) && colors.get(t.id).dark !== t.dark).map((t) => t.name));
    check('every contributed shell colour has a light value', tokens.every((t) => /^#[0-9a-f]{6,8}$/.test(colors.get(t.id).light)));
    const ink = tokens.find((t) => t.name === 'ember-ink');
    check('--ember-ink is there, #c8461c in light (README open item 9)', ink && colors.get(ink.id).light === '#c8461c', ink);
    // Colours written by hand: hex colours and rgb()/rgba() outside tokens.css. An account's own
    // colour comes as data and is checked by the frame's schema, not written here.
    const panelFiles = fs.readdirSync(path.join(ROOT, 'media', 'shell', 'panels')).filter((f) => /\.(js|css)$/.test(f)).map((f) => `extension/media/shell/panels/${f}`);
    const files = ['extension/media/shell/shell.css', 'extension/media/shell/shell.js', 'build/frame/faustian-frame.css', 'build/frame/faustian-frame.js', 'extension/media/shell/areas/isler.css', 'extension/media/shell/areas/isler.js',
      'extension/media/shell/areas/ajanlar.css', 'extension/media/shell/areas/ajanlar.js', 'extension/media/shell/chat-skin.css', 'extension/media/shell/chat-skin.js', 'extension/media/shell/states.css', 'extension/media/shell/states.js', 'extension/media/shell/pages/notlar.css', 'extension/media/shell/pages/notlar.js', 'extension/media/shell/pages/ilk-acilis.css', 'extension/media/shell/pages/ilk-acilis.js', 'extension/media/shell/areas/projeler.css', 'extension/media/shell/areas/projeler.js', 'extension/shell/areas/projeler.js', ...panelFiles,
      'extension/media/shell/kod/kod.css', 'extension/media/shell/kod/dock.js', 'extension/media/shell/kod/head.js', 'extension/media/shell/kod/dock-chat.css'];
    const handWritten = files.flatMap((f) => {
      const text = fs.readFileSync(path.join(REPO, f), 'utf8').replace(/const HEX = \/.*\/i;/, '');
      return [...text.matchAll(/#[0-9a-fA-F]{3,8}\b|rgba?\(/g)].map((m) => `${f}: ${m[0]}`);
    });
    check('no colour is written by hand in the shell or the frame', handWritten.length === 0, handWritten);
  }

  // ---- every area's CSS is loaded into the one shell page: its rules stay under the area's root
  {
    // Every area scopes its rules: no exceptions left.
    const UNSCOPED = new Set([]);
    const dir = path.join(ROOT, 'media', 'shell', 'areas');
    const loose = [];
    for (const file of fs.readdirSync(dir).filter((f) => f.endsWith('.css'))) {
      const root = `.${file.replace(/\.css$/, '')}`;
      // Selectors are what stands before a "{", outside comments and @-wrappers (@media, @supports, @keyframes' steps).
      const css = fs.readFileSync(path.join(dir, file), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
      const frames = [];
      let depth = 0;
      let start = 0;
      for (let i = 0; i < css.length; i++) {
        if (css[i] === '{') {
          const prelude = css.slice(start, i).trim();
          if (prelude.startsWith('@')) { frames.push(/^@(-\w+-)?keyframes/.test(prelude) ? 'keyframes' : 'at'); } else {
            if (!frames.includes('keyframes') && prelude !== ':root') {
              for (const sel of prelude.split(',').map((x) => x.trim())) {
                if (!(sel === root || sel.startsWith(`${root} `) || sel.startsWith(`${root}.`) || sel.startsWith(`${root}:`) || sel.startsWith(`${root}>`) || sel.startsWith(`${root}[`))) { loose.push(`${file}: ${sel}`); }
              }
            }
            frames.push('rule');
          }
          depth++;
          start = i + 1;
        } else if (css[i] === '}') { frames.pop(); depth--; start = i + 1; } else if (css[i] === ';' && frames[frames.length - 1] !== 'rule') { start = i + 1; }
      }
    }
    const mine = loose.filter((l) => !UNSCOPED.has(l.split(':')[0]));
    check('every rule of an area\'s CSS starts with the area\'s root class (.isler, …)', mine.length === 0, mine.slice(0, 20));
    check('the check finds loose rules (the known exceptions have some)', loose.length > 0 || UNSCOPED.size === 0);
    const page = fs.readFileSync(path.join(dir, 'isler.js'), 'utf8');
    check('İşler\'s page puts its root class on what it draws', /el\('div', '[^']*\bisler\b[^']*'\)/.test(page));
    const ajanlar = fs.readFileSync(path.join(dir, 'ajanlar.js'), 'utf8');
    const projeler = fs.readFileSync(path.join(dir, 'projeler.js'), 'utf8');
    check('Projeler\'s page puts its root class on both its pages', (projeler.match(/d\(`projeler pj v-/g) || []).length === 2 && !/document\.body\.append/.test(projeler));
    check('Ajanlar\'s page puts its root class on its pages, its chat frames\' box, the preview\'s box and the new agent dialog', /el\('div', `ajanlar \$\{cls\}`\)/.test(ajanlar) && /el\('div', 'ajanlar a-chatbox'\)/.test(ajanlar) && /el\('div', 'ajanlar a-pvbox off'\)/.test(ajanlar) && /el\('div', 'ajanlar na-scrim'\)/.test(ajanlar) && !/document\.body\.append\((?!box\)|scrim\)|pvbox\))/.test(ajanlar));
  }

  // ---- Kod: the editor's own parts restyled by the frame, only while the shell shows Kod
  {
    const css = fs.readFileSync(path.join(REPO, 'build', 'frame', 'faustian-frame.css'), 'utf8');
    const kod = css.slice(css.indexOf('/* ---------- Kod'));
    const rules = [...kod.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({ sel: m[1].trim(), body: m[2] }));
    check('Kod has its own rules in the frame', rules.length >= 20, rules.length);
    const topLevel = (sel) => { const out = ['']; let depth = 0; for (const c of sel) { if (c === '(') { depth++; } if (c === ')') { depth--; } if (c === ',' && !depth) { out.push(''); } else { out[out.length - 1] += c; } } return out; };
    const loose = rules.filter((r) => topLevel(r.sel).some((one) => !/^\.monaco-workbench\.faustian-shell-on\.faustian-area-kod\b/.test(one.trim())));
    check('every Kod rule needs the shell on and Kod shown, so the editor without the shell is as before', loose.length === 0, loose.map((r) => r.sel));
    // The editor lays its parts out in script: moving or resizing them cuts off its scroll bars.
    const sizing = rules.filter((r) => /(^|[;\s])(margin[a-z-]*|width|height|padding[a-z-]*|clip-path|--modern-ui-floating-card-[a-z-]*margin)\s*:/.test(r.body));
    check('Kod changes no size, margin or clip of the editor\'s parts', sizing.length === 0, sizing.map((r) => r.sel));
    const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
    const dark = (id) => pkg.contributes.colors.find((c) => c.id === id).defaults.dark;
    const theme = JSON.parse(fs.readFileSync(path.join(ROOT, 'themes', 'faustian-dark.json'), 'utf8'));
    const colorOf = (scope) => theme.tokenColors.find((t) => [].concat(t.scope).includes(scope)).settings.foreground;
    const syn = [['keyword', 'faustian.synKeyword'], ['string', 'faustian.synString'], ['comment', 'faustian.synComment'], ['constant.numeric', 'faustian.synNumber'], ['entity.name.function', 'faustian.synFunction']];
    check('Faustian Dark writes code in the drawings\' syntax colours', syn.every(([scope, id]) => colorOf(scope) === dark(id)), syn.map(([scope, id]) => [scope, colorOf(scope), dark(id)]));
  }

  // ---- a narrow window: the bar and Pano give way in steps instead of running over each other
  {
    const frame = require('../../build/frame/faustian-frame.js');
    const widths = [1920, 1600, 1440, 1360, 1280, 1200, 1100, 1024, 960, 900, 800];
    // The parts as drawn: the left one ends 465 px in on macOS (after the window lights), the right
    // one reaches 364 px in, or 500 px with the window controls of Windows and Linux; four accounts.
    for (const [left, right, name] of [[465, 364, 'macOS'], [400, 500, 'Windows and Linux']]) {
      const fits = widths.map((w) => frame.fitBar(w, left, right, 4));
      const levels = fits.map((f) => f.level);
      check(`${name}: the bar gives up more the narrower the window`, levels.every((l, i) => i === 0 || l >= levels[i - 1]) && levels[0] === 0 && levels[levels.length - 1] === 3, levels);
      check(`${name}: with its text the command bar is never under 240 px`, fits.every((f) => f.level >= 2 || f.cmd >= 240), fits);
      // The command bar sits in the middle of the window moved by `shift`: it must clear both sides.
      const over = widths.filter((w, i) => {
        const f = fits[i];
        const l = left - (f.level >= 3 ? 100 : 0);
        const r = right - (f.level >= 1 ? 64 : 0) - Math.max(0, 4 - frame.RINGS_SHOWN[f.level]) * 28;
        const start = w / 2 + f.shift - f.cmd / 2;
        return w >= 900 && (start < l + 8 || start + f.cmd > w - r - 8);
      });
      check(`${name}: the command bar is in the middle of the space between the two parts`, fits.every((f, i) => f.level >= 3 || Math.abs((widths[i] / 2 + f.shift) - (left + (widths[i] - left - right + (f.level >= 1 ? 64 : 0) + Math.max(0, 4 - frame.RINGS_SHOWN[f.level]) * 28) / 2)) <= 1), fits);
      check(`${name}: from 900 px on the command bar clears both sides`, over.length === 0, over);
    }
    check('macOS, 1600 px as drawn: the command bar is 560 px and everything shows', JSON.stringify(frame.fitBar(1600, 465, 364, 4)) === JSON.stringify({ level: 0, cmd: 560, shift: 51 }), frame.fitBar(1600, 465, 364, 4));
    check('macOS, 1200 px: the command bar keeps its text (three quarters of the space between)', frame.fitBar(1200, 465, 364, 4).level === 0 && frame.fitBar(1200, 465, 364, 4).cmd === 278, frame.fitBar(1200, 465, 364, 4));
    check('rings shown: all, all, two, one, one', frame.RINGS_SHOWN.join() === '8,8,2,1,1');
    check('a window as narrow as a phone (430 px, 13-durumlar) folds the tabs into one button', frame.fitBar(430, 465, 364, 4).level === 4 && frame.fitBar(430, 400, 500, 4).level === 4, [frame.fitBar(430, 465, 364, 4), frame.fitBar(430, 400, 500, 4)]);
    check('but 800 px keeps the tabs', frame.fitBar(800, 465, 364, 4).level === 3 && frame.fitBar(800, 400, 500, 4).level === 3);
    const css = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.css'), 'utf8');
    const media = (w) => { const m = new RegExp(`@media \\(max-width: ${w}px\\) \\{([\\s\\S]*?)\\n\\}`).exec(css) || new RegExp(`@media \\(max-width: ${w}px\\) \\{(.*)\\}`).exec(css); return m ? m[1] : ''; };
    check('Pano: two columns of agents under 1360 px', /\.grid \{ grid-template-columns: repeat\(2/.test(media(1360)), media(1360));
    check('Pano: the right column goes under the rest under 1120 px', /\.main \{ grid-template-columns: minmax\(0, 1fr\); \}/.test(media(1120)), media(1120));
    check('Pano: one column of agents under 900 px', /\.grid, \.right \{ grid-template-columns: 1fr; \}/.test(media(900)), media(900));
  }

  // ---- Windows, Linux (custom title bar): the editor's menus fold into its menu button, still reachable
  {
    const frame = require('../../build/frame/faustian-frame.js');
    const css = fs.readFileSync(path.join(REPO, 'build', 'frame', 'faustian-frame.css'), 'utf8');
    const rules = [...css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{}]+)\{([^}]*)\}/g)].map((m) => ({ sel: m[1].trim(), body: m[2] }));
    const menuRules = rules.filter((r) => r.sel.split(',').some((s) => /\.menubar\s*$/.test(s.trim())));
    check('the menu bar is never hidden with the shell (its menus would be out of reach)', menuRules.length > 0 && menuRules.every((r) => !/display:\s*none/.test(r.body) && !/visibility:\s*hidden/.test(r.body)), menuRules);
    const cap = menuRules.map((r) => /max-width:\s*(\d+)px/.exec(r.body)).find(Boolean);
    // The editor shows only its menu button when a quarter of its menus or fewer fit; one button is 34-40 px.
    check('the menu bar is held to one button, so the editor folds its menus', cap && Number(cap[1]) >= 34 && Number(cap[1]) < 60, cap && cap[1]);
    check('the hold is keyed on html.faustian-frame-on (there before the editor first lays out)', menuRules.some((r) => /^html\.faustian-frame-on /.test(r.sel) && /max-width/.test(r.body)));
    const after = rules.find((r) => /\.menubar\s*~\s*\.faustian-left/.test(r.sel));
    check('Faustian\'s logo and tabs come after the menu button', after && /order:\s*[3-9]/.test(after.body), after);
    // relayoutTitleBar: the editor lays out only parts whose size changed, so the window is laid out
    // once 1 px narrower, then at its width; the window's own innerWidth is given back as it was.
    const win = new EventTarget();
    let real = 1400;
    const getter = () => real;
    Object.defineProperty(win, 'innerWidth', { configurable: true, enumerable: true, get: getter, set: (v) => { real = v; } });
    const seen = [];
    win.addEventListener('resize', () => seen.push(win.innerWidth));
    frame.relayoutTitleBar(win);
    const back = Object.getOwnPropertyDescriptor(win, 'innerWidth');
    check('the title bar is laid out at 1 px less, then at the real width', seen.join() === '1399,1400', seen);
    check('the window\'s innerWidth is given back as it was', back.get === getter && back.configurable && win.innerWidth === 1400);
    const plain = new EventTarget();
    let n = 0;
    plain.addEventListener('resize', () => n++);
    frame.relayoutTitleBar(plain);
    check('without an innerWidth to hold, one plain resize', n === 1);
    // The menu button stands before the tabs: the left part ends further in, and the bar gives up sooner.
    const MENU = 46;
    const without = frame.fitBar(1400, 400, 500, 4);
    const withMenu = frame.fitBar(1400, 400 + MENU, 500, 4);
    check('fitBar: with the menu button the command bar moves right by half of it', withMenu.level === without.level && withMenu.shift - without.shift === MENU / 2, [without, withMenu]);
    const clash = [1600, 1400, 1200, 1100, 1000, 900].filter((w) => {
      const f = frame.fitBar(w, 400 + MENU, 500, 4);
      const l = 400 + MENU - (f.level >= 3 ? 100 : 0);
      const r = 500 - (f.level >= 1 ? 64 : 0) - Math.max(0, 4 - frame.RINGS_SHOWN[f.level]) * 28;
      const at = w / 2 + f.shift - f.cmd / 2;
      return at < l || at + f.cmd > w - r;
    });
    check('fitBar: from 900 px on the command bar clears the menu button, the tabs and the right part', clash.length === 0, clash);
  }

  // ---- the bar's schema (the review's criteria): only the shell's own state is drawn
  {
    const { valid } = require('../../build/frame/faustian-frame.js');
    const ok = { faustianShell: 'state', area: 'pano', drawn: ['pano'], badges: { ajanlar: 1 }, accounts: [{ label: 'Claude · İş', used: 40, color: '#a78bfa', tool: 'claude' }] };
    check('a state as the shell sends it is valid', valid(ok));
    check('a hello is valid only bare', valid({ faustianShell: 'hello' }) && !valid({ faustianShell: 'hello', area: 'pano' }));
    check('an unknown key is dropped', !valid({ ...ok, html: '<img onerror=x>' }));
    check('an unknown area is dropped', !valid({ ...ok, area: 'evil' }));
    check('Kod cannot be drawn by the page', !valid({ ...ok, drawn: ['pano', 'kod'] }));
    check('a colour that is not #rrggbb is dropped', !valid({ ...ok, accounts: [{ ...ok.accounts[0], color: 'red;background:url(x)' }] }));
    check('an unknown tool is dropped', !valid({ ...ok, accounts: [{ ...ok.accounts[0], tool: '../../x' }] }));
    check('a badge out of range is dropped', !valid({ ...ok, badges: { ajanlar: 5000 } }));
    check('more than eight accounts are dropped', !valid({ ...ok, accounts: Array(9).fill(ok.accounts[0]) }));
    // A ring's usage: the two windows' percentages, whether usage was read, signed out.
    const acc = ok.accounts[0];
    check('a ring may carry its 5-hour and weekly percentages', valid({ ...ok, accounts: [{ ...acc, h5: 12, week: 40, read: true, out: false }] }) && valid({ ...ok, accounts: [{ ...acc, h5: null, week: null, read: false }] }));
    check('a percentage out of range or not a number is dropped', !valid({ ...ok, accounts: [{ ...acc, h5: 140 }] }) && !valid({ ...ok, accounts: [{ ...acc, week: '40' }] }) && !valid({ ...ok, accounts: [{ ...acc, read: 'yes' }] }));
  }

  // ---- the rings' tooltips: each window's percentage, or why there is none
  {
    const { ringTitle } = require('../../build/frame/faustian-frame.js');
    check('a ring says both windows\' percentages', ringTitle({ label: 'Codex · İş', used: 22, h5: 10, week: 22, read: true }) === 'Codex · İş · 5 saat %10 · hafta %22');
    check('a ring with one window read says that one', ringTitle({ label: 'Gemini · Google', used: 30, h5: null, week: 30, read: true }) === 'Gemini · Google · hafta %30');
    check('a ring whose usage cannot be read says so, with "—"', ringTitle({ label: 'OpenCode · Ev', used: 0, h5: null, week: null, read: false }) === 'OpenCode · Ev · — · kullanımı okunamıyor');
    check('a signed-out ring says it, not %0', ringTitle({ label: 'Claude · İş', used: 0, h5: null, week: null, read: false, out: true }) === 'Claude · İş · oturum yok');
    check('an older state without the windows keeps its one percentage', ringTitle({ label: 'Claude · İş', used: 40 }) === 'Claude · İş · %40');
  }

  // ---- Pano's controls do what they say
  {
    const shellPage = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.js'), 'utf8');
    check('Pano: "Tümü →" of the next jobs goes to İşler', /el\('button', 'linkbtn faint', 'Tümü →'\)/.test(shellPage) && /allJobs\.addEventListener\('click', \(\) => vscode\.postMessage\(\{ type: 'area', area: 'isler' \}\)\)/.test(shellPage));
    check('Pano: a click on an agent\'s card opens its chat (not on its buttons)', /card\.addEventListener\('click', \(e\) => \{\s*if \(e\.target\.closest\('button'\)[^}]*\}\s*vscode\.postMessage\(\{ type: 'openChat', chat: c\.id \}\)/.test(shellPage));
    const ext = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8');
    const summary = ext.slice(ext.indexOf('function shellSummary()'), ext.indexOf('function shellBranch('));
    check('Pano: "Telefona da gönderildi" has the phones it reads (the summary says whether a phone is on)', /s\.phones \? 'Telefona da gönderildi'/.test(shellPage) && /\n    phones: /.test(summary));
    check('the page can open the command bar (for keys pressed in a chat\'s frame)', /commandBar\(mode\) \{ vscode\.postMessage\(mode === 'commands' \? \{ type: 'commandBar', mode \} : \{ type: 'commandBar' \}\); \}/.test(shellPage));
  }

  // ---- usage percentages beside the bars: Pano's Hesaplar card, the new agent dialog, ⌘K
  {
    const shellPage = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.js'), 'utf8');
    const ajanlar = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    const command = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'command.js'), 'utf8');
    const pct = /el\('span', `pc\$\{v == null \? ' none' : v >= 100 \? ' full' : ''\}`, v == null \? '—' : `%\$\{v\}`\)/;
    check('Pano: each Hesaplar bar has its percentage, "—" when not read', pct.test(shellPage) && /for \(const v of \[a\.h5, a\.week\]\)/.test(shellPage));
    check('Pano: an account whose usage cannot be read says so', /unread \? \[a\.plan, 'kullanımı okunamıyor'\]\.filter\(Boolean\)\.join\(' · '\)/.test(shellPage));
    check('the bar gets each ring\'s windows', /h5: a\.h5 == null \? null : a\.h5, week: a\.week == null \? null : a\.week/.test(shellPage));
    check('new agent: each account bar has its percentage, "—" when not read', pct.test(ajanlar));
    check('⌘K: an account whose usage cannot be read shows "—", not %0', /a\.read === false \? '—'/.test(command));
    const shellCss = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.css'), 'utf8');
    const ajCss = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.css'), 'utf8');
    check('the percentages are in tabular numerals, right-aligned', [shellCss.match(/^\.bars \.pc \{([^}]*)\}/m), ajCss.match(/^\.ajanlar \.na-modal \.nacc \.pc \{([^}]*)\}/m)].every((m) => m && /tabular-nums/.test(m[1]) && /text-align: right/.test(m[1])));
  }

  // ---- Pano's SORU card: the answer goes to the work item, checked first
  {
    current = fakeEditor();
    const answers = [];
    const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT } };
    const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: () => {}, newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}), answer: (...a) => answers.push(a) });
    shell.onMessage({ type: 'answer', project: 'p1', item: 'i1', text: '  Evet ' });
    shell.onMessage({ type: 'answer', project: 'p1', item: 'i1', text: '   ' });
    shell.onMessage({ type: 'answer', project: 'p1', item: 5, text: 'x' });
    shell.onMessage({ type: 'answer', project: 'p1', item: 'i1', text: 'x'.repeat(4001) });
    check('an answer reaches its work item, trimmed', answers.length === 1 && answers[0].join('|') === 'p1|i1|Evet', answers);
  }

  // ---- a state's way on (13-durumlar) goes to the extension's fixes as an object only
  {
    const fixes = [];
    const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT } };
    const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: () => {}, newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}), fix: (m) => fixes.push(m) });
    shell.onMessage({ type: 'fix', fix: { op: 'resume', chat: 'c1' } });
    shell.onMessage({ type: 'fix', fix: 'resume' });
    shell.onMessage({ type: 'fix' });
    check('a state\'s action reaches the fixes, nothing else does', fixes.length === 1 && fixes[0].op === 'resume', fixes);
  }

  // ---- areas drawn by their own files: registerArea
  {
    const { ed, shell } = await started();
    let got = null;
    check('Kod and Pano cannot be registered', !shell.registerArea('kod', { data: () => ({}) }) && !shell.registerArea('pano', { data: () => ({}) }));
    check('an area is registered once', shell.registerArea('projeler', { data: () => ({ n: 7 }), onMessage: (m) => { got = m; } }) && !shell.registerArea('projeler', { data: () => ({}) }));
    check('a registered area is drawn', shell.drawn().join() === 'pano,projeler', shell.drawn());
    {
      const html = ed.panels[0].webview.html;
      check('the shared states load before the shell page, which uses them', html.indexOf('states.js') > 0 && html.indexOf('states.js') < html.indexOf('shell.js') && /states\.css/.test(html));
      const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'states.js'), 'utf8');
      check('the states never build markup from text', !/innerHTML|outerHTML|insertAdjacentHTML|document\.write/.test(page));
      const shellPage = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.js'), 'utf8');
      check('Pano draws its empty places with the shared states', !/el\('div', 'empty'/.test(shellPage) && /S\.line\(/.test(shellPage) && /S\.tile\(/.test(shellPage) && /S\.loading\(/.test(shellPage));
    }
    check('the page loads the area file only when it exists', !/areas\/projeler\.js/.test(ed.panels[0].webview.html) === !fs.existsSync(path.join(ROOT, 'media', 'shell', 'areas', 'projeler.js')));
    ed.ran.length = 0;
    await shell.setArea('projeler');
    const st = ed.panels[0].posted.filter((m) => m.type === 'state').pop();
    check('a drawn area shows the shell, not the old view', !ed.ran.includes('workbench.view.extension.faustian-projects') && ed.group.activeTab.panel === ed.panels[0], ed.ran);
    check('the state carries the area data', st && st.area === 'projeler' && st.areaData && st.areaData.n === 7 && st.drawn.includes('projeler'), st);
    shell.onMessage({ type: 'areaMsg', area: 'projeler', msg: { op: 'x' } });
    check('the page\'s area messages reach the provider', got && got.op === 'x', got);
    got = null;
    shell.onMessage({ type: 'areaMsg', area: 'isler', msg: { op: 'y' } });
    check('messages for an area not registered are dropped', got === null);
    // Hooks an area may have: the area shown changed, the page loaded; and messages to its page code.
    const seen = [];
    shell.registerArea('isler', { data: () => ({}), onArea: (a) => seen.push(`area ${a}`), onReady: () => seen.push('ready') });
    await shell.setArea('isler');
    shell.onMessage({ type: 'ready' });
    check('an area hears the area change and the page load', seen.includes('area isler') && seen.includes('ready'), seen);
    shell.postArea('isler', { op: 'hi' });
    shell.postArea('ajanlar', { op: 'no' });
    const sent = ed.panels[0].posted.filter((m) => m.type === 'areaMsg');
    check('postArea reaches only a registered area\'s page code', sent.length === 1 && sent[0].area === 'isler' && sent[0].msg.op === 'hi', sent);
  }

  {
    // Pano's card grids: a long one-line summary must not widen its column past the others.
    const css = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.css'), 'utf8');
    const cols = (sel) => (css.match(new RegExp(`^\\${sel} \\{[^}]*grid-template-columns: ([^;]+);`, 'm')) || [])[1] || '';
    const fixed = ['.grid', '.waits', '.stats'].every((s) => /minmax\(0, 1fr\)/.test(cols(s)));
    check('Pano grid columns can shrink below their content', fixed, ['.grid', '.waits', '.stats'].map(cols));
  }

  {
    // Pages that are the window's height scroll inside it at a laptop's size (1280×800 to 1600×900):
    // nothing runs past the bottom edge.
    const rule = (css, sel) => { const m = css.match(new RegExp(`^${sel.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')} \\{([^}]*)\\}`, 'm')); return m ? m[1] : ''; };
    const acc = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'accounts.css'), 'utf8');
    check('Hesaplar: the page is the window\'s height', /height: 100vh/.test(rule(acc, '.layer-accounts .a-main')), rule(acc, '.layer-accounts .a-main'));
    check('Hesaplar: the middle column keeps to it', /overflow: hidden/.test(rule(acc, '.layer-accounts .a-cen')) && /min-height: 0/.test(rule(acc, '.layer-accounts .a-cen')));
    const list = rule(acc, '.layer-accounts .a-groups');
    check('Hesaplar: the account list takes what is left and scrolls', /flex: 1/.test(list) && /min-height: 0/.test(list) && /overflow-y: auto/.test(list), list);
    check('Hesaplar: the right column scrolls', /overflow-y: auto/.test(rule(acc, '.layer-accounts .a-rp')) && /min-height: 0/.test(rule(acc, '.layer-accounts .a-rp')));
    const cue = rule(acc, '.layer-accounts .a-groups, .layer-accounts .a-rp');
    check('Hesaplar: the scroll shows (a bar that stays, the bottom fades instead of a cut card)', /scrollbar-color: auto/.test(cue) && /mask-image: linear-gradient\(to bottom/.test(cue) && /::-webkit-scrollbar-thumb/.test(acc), cue);
    const w = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'pages', 'ilk-acilis.css'), 'utf8');
    check('first start: the page is the window\'s height, not at least it', /(^|[;\s])height: max\(100vh, \d+px\)/.test(rule(w, '.w-wrap')), rule(w, '.w-wrap'));
    const cols = rule(w, '.w-cols');
    check('first start: the columns take what is left, with no fixed minimum', /flex: 1 1 0/.test(cols) && /min-height: 0/.test(cols) && !/min-height: [1-9]/.test(cols), cols);
    check('first start: a column scrolls when its content is taller', /overflow-y: auto/.test(rule(w, '.w-st')) && /min-height: 0/.test(rule(w, '.w-st')));
    check('first start: only the lists give up height, their boxes keep theirs', /flex: none/.test(rule(w, '.w-st > *')) && /flex: 0 1 auto/.test(rule(w, '.w-st > .w-list, .w-st > .w-gbs')) && /flex: none/.test(rule(w, '.w-wrap .w-gbs > *')));
    check('first start: one column under 1100 px goes back to the page scrolling', /@media \(max-width: 1100px\) \{[^\n]*height: auto; min-height: 100vh;/.test(w));
    const set = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'settings.css'), 'utf8');
    check('Ayarlar: the settings scroll in the window and show it', /overflow-y: auto/.test(rule(set, '.layer-settings .s-scroll')) && /height: 100vh/.test(rule(set, '.layer-settings .s-main')) && /scrollbar-color: auto/.test(set) && /mask-image: linear-gradient\(to bottom/.test(set));
  }

  {
    // The new window is what people get unless they turn it off.
    const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
    const props = pkg.contributes.configuration.reduce ? pkg.contributes.configuration.reduce((all, c) => ({ ...all, ...(c.properties || {}) }), {}) : pkg.contributes.configuration.properties;
    check('the new window is on by default', props['faustian.shell.enabled'] && props['faustian.shell.enabled'].default === true, props['faustian.shell.enabled']);
  }

  console.log(`\nshell: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
