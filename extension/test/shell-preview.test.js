// The preview in the shell (shell/preview.js): PreviewPanel (preview.js) drawn in Ajanlar's right
// column instead of a tab of its own. Its styles scoped under the box, what the shell page is sent to
// mount it, messages both ways through Ajanlar, files as data, an agent's step relayed through the
// column, and the page code's parts it relies on. Run: node test/shell-preview.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const REPO = path.join(ROOT, '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------ the editor's API and the hub, stood in for
const created = [];
const vscode = {
  ViewColumn: { One: 1, Active: -1, Beside: -2 },
  Uri: { file: (p) => ({ fsPath: p, path: p, toString: () => `file://${p}` }), joinPath: (b, ...parts) => ({ fsPath: path.join(b.fsPath, ...parts), path: path.join(b.fsPath, ...parts) }) },
  ThemeIcon: class { constructor(id) { this.id = id; } },
  env: { language: 'tr', clipboard: { writeText: async () => {} } },
  workspace: { getConfiguration: () => ({ get: () => undefined }) },
  window: {
    createWebviewPanel: (...a) => { created.push(a); throw new Error('no tab may be made in the shell'); },
    showWarningMessage: () => {}, setStatusBarMessage: () => {},
  },
};
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_shell_preview__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: vscode };
// The hub (devices and runs) and the simulator tools are not started for this.
const hubSent = [];
const { EventEmitter } = require('events');
const stub = (rel, exports) => { const f = require.resolve(rel); require.cache[f] = { id: f, filename: f, loaded: true, exports }; };
stub('../remote/client', { devEvents: new EventEmitter(), devSend: (m) => hubSent.push(m), devCall: async () => ({ runs: [] }) });
stub('../devices/ios', { canTouch: async () => false });

const { PreviewPanel } = require('../preview');
const { BrowserCards } = require('../previewbrowser');
const { PreviewHost, scopeCss, scopeSelector, ROOT: BOX, MEDIA, SCRIPTS, MODULE, STYLES, MAX_THUMB } = require('../shell/preview');
const ajanlar = require('../shell/areas/ajanlar');
require('../i18n').setLanguage('tr');

/** A shell as Ajanlar and the preview's host use it: its tab, the area shown, what it posts. */
function fakeShell() {
  const shell = {
    context: { extensionUri: { fsPath: ROOT } }, area: 'ajanlar', posted: [], kod: 0, refreshed: 0, provider: null,
    panel: { webview: { cspSource: 'https://fake.vscode-cdn.net', asWebviewUri: (u) => ({ toString: () => `https://file+.vscode-resource.vscode-cdn.net${u.path}` }) } },
    registerArea(name, p) { this.provider = p; return true; },
    postArea(area, msg) { if (this.panel) { this.posted.push(msg); } },
    shown() { return !!this.panel; },
    drawn() { return ['pano', 'ajanlar']; },
    refresh() { this.refreshed++; },
    async setArea(a) { this.area = a; if (a === 'kod') { this.kod++; } },
  };
  return shell;
}

async function main() {
  // ---- the preview's styles, scoped under the box like every area's CSS
  {
    check('a selector goes inside the box; the page itself (html, body, :root) is the box', scopeSelector('#head b', BOX) === `${BOX} #head b` && scopeSelector('body', BOX) === BOX && scopeSelector(':root', BOX) === BOX && scopeSelector('html', BOX) === BOX);
    check('a light theme\'s body rule is the box inside that body', scopeSelector('body.vscode-light', BOX) === `${BOX}:is(body.vscode-light *)`);
    check('a selector that only starts like body is not taken for it', scopeSelector('bodyish', BOX) === `${BOX} bodyish`);
    const css = scopeCss(STYLES.map((f) => fs.readFileSync(path.join(ROOT, 'media', f), 'utf8')).join('\n'));
    // The same reading of rules as test/shell.test.js: what stands before "{", outside @-wrappers and keyframes.
    const loose = [];
    const frames = [];
    let start = 0;
    for (let i = 0; i < css.length; i++) {
      if (css[i] === '{') {
        const prelude = css.slice(start, i).trim();
        if (prelude.startsWith('@')) { frames.push(/keyframes/.test(prelude) ? 'keyframes' : 'at'); } else {
          if (!frames.includes('keyframes')) { for (const sel of prelude.split(',').map((x) => x.trim())) { if (!sel.startsWith(`${BOX} `) && !sel.startsWith(`${BOX}:`) && sel !== BOX) { loose.push(sel); } } }
          frames.push('rule');
        }
        start = i + 1;
      } else if (css[i] === '}') { frames.pop(); start = i + 1; }
    }
    check('every rule of the preview\'s styles (steps, preview, browser cards) is under .ajanlar.a-pvbox', loose.length === 0 && css.length > 5000, loose.slice(0, 10));
    const names = [...css.matchAll(/@keyframes ([\w-]+)/g)].map((m) => m[1]);
    const used = [...css.matchAll(/animation(?:-name)?\s*:\s*([\w-]+)/g)].map((m) => m[1]).filter((n) => n !== 'none');
    check('its animations are renamed (they are global names) and used by their new names', names.length >= 3 && names.every((n) => n.startsWith('pv-')) && used.length && used.every((n) => names.includes(n)), { names, used });
    check('a light theme keeps its own highlight colours', css.includes(`${BOX}:is(body.vscode-light *) {`));
  }

  // ---- the shell page may load the preview's code: its resource roots
  {
    const win = fs.readFileSync(path.join(ROOT, 'shell', 'window.js'), 'utf8');
    check('the shell page\'s resource root is the extension\'s media folder, where the preview\'s code is (a root must be a folder)', /localResourceRoots: \[media\]/.test(win) && /const media = vscode\.Uri\.joinPath\(this\.context\.extensionUri, 'media'\)/.test(win));
    check('MEDIA covers every script, the module and pdf.js, and nothing above media/', [...SCRIPTS, MODULE].every((s) => MEDIA.includes(s.split('/')[0])) && MEDIA.includes('pdfjs') && MEDIA.every((m) => !m.includes('..') && fs.existsSync(path.join(ROOT, 'media', m))), MEDIA);
  }

  // ---- PreviewPanel in Ajanlar's column: no tab, the page mounted by the shell's
  const shell = fakeShell();
  const area = ajanlar.register(shell, { log: () => {}, entries: () => [] });
  const preview = new PreviewPanel({ fsPath: ROOT }, () => {}, () => {}, () => {});
  preview.browsers = new BrowserCards(null);
  preview.surface = () => (area.takesChat() ? area.previewHost() : null);
  {
    const chat = { id: 'c1', sessionId: 's1', title: 'Sohbet', color: '', cwd: os.tmpdir() };
    preview.show(chat, [], undefined, null, null);
    check('a chat with nothing to show still gets the preview in the column (its + Tarayıcı), and no tab is made', !!preview.panel && preview.panel instanceof PreviewHost && created.length === 0);
    const mount = shell.posted.find((m) => m.op === 'pvMount');
    const fw = (u) => String(u).replace(/\\/g, '/'); // the fake vscode keeps Windows separators in file URIs
    check('the shell page is told to mount it: scoped styles, the scripts in order, the module, words, pdf.js', mount && mount.css.includes(BOX) && mount.scripts.length === SCRIPTS.length && fw(mount.scripts[0]).endsWith('/media/md.js') && fw(mount.scripts[4]).endsWith('/media/browsercard.js') && fw(mount.module).endsWith('/media/previewview.js') && mount.strings.lang === 'tr' && typeof mount.strings.browserTitle === 'string' && mount.globals.PDFJS_URL.endsWith('pdf.min.mjs'), mount && { ...mount, css: mount.css.length });
    shell.posted.length = 0;
    shell.provider.onMessage({ op: 'pv', msg: { type: 'ready' } });
    const state = shell.posted.find((m) => m.op === 'pv' && m.msg.type === 'state');
    check('its page\'s ready comes through Ajanlar; the state goes back the same way', preview.ready && state && state.msg.chat.id === 'c1');
    shell.provider.onMessage({ op: 'pv', msg: { type: 'browserNew' } });
    check('+ Tarayıcı makes a browser card for the chat shown', preview.browsers.list({ id: 'c1' }).length === 1 && /^web:/.test(preview.current.select));
    shell.provider.onMessage({ op: 'pv', msg: 'browserNew' });
    shell.provider.onMessage({ op: 'pv', msg: { type: 42 } });
    shell.provider.onMessage({ op: 'pv', msg: [{ type: 'browserNew' }] });
    check('a message that is not an object with a type is dropped', preview.browsers.list({ id: 'c1' }).length === 1);
    // In sight only while Ajanlar shows a chat in the shell's tab.
    check('in sight in Ajanlar\'s chat page', preview.panel.visible === true);
    let told = 0;
    preview.panel.onDidChangeViewState(() => { told++; });
    shell.area = 'pano';
    shell.provider.onArea('pano');
    check('out of sight in another area, and PreviewPanel is told', preview.panel.visible === false && told === 1);
    shell.area = 'ajanlar';
    area.route = 'history';
    check('out of sight on the history page', preview.panel.visible === false);
    area.route = 'chat';
    shell.posted.length = 0;
    preview.panel.reveal();
    check('reveal brings the column\'s Önizleme forward, not a tab', shell.posted.some((m) => m.op === 'rightTab' && m.tab === 'preview'));
  }

  // ---- files: opened in Kod; pictures and PDFs as data, cut to size
  {
    const opened = [];
    preview.openFile = (file) => opened.push(file);
    preview.current.files = [path.join(ROOT, 'package.json')];
    shell.provider.onMessage({ op: 'pv', msg: { type: 'open', file: path.join(ROOT, 'package.json') } });
    await sleep(5);
    check('a file opened from the column opens in Kod', shell.kod === 1 && opened.length === 1);
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'fs-shellpv-'));
    const small = path.join(dir, 'a.png');
    const big = path.join(dir, 'b.png');
    const pdf = path.join(dir, 'c.pdf');
    fs.writeFileSync(small, Buffer.from('89504e470d0a1a0a', 'hex'));
    fs.writeFileSync(big, Buffer.alloc(MAX_THUMB + 10));
    fs.writeFileSync(pdf, '%PDF-1.4');
    const host = preview.panel;
    check('a picture comes as data', host.dataSrc(small, true).startsWith('data:image/png;base64,'));
    check('a large picture: no card picture, but shown in full', host.dataSrc(big, true) === '' && host.dataSrc(big, false).startsWith('data:image/png'));
    check('a PDF only in full; other files and missing ones get nothing', host.dataSrc(pdf, true) === '' && host.dataSrc(pdf, false).startsWith('data:application/pdf') && host.dataSrc(path.join(ROOT, 'package.json'), false) === '' && host.dataSrc(path.join(dir, 'gone.png'), false) === '');
    check('PreviewPanel asks for a card\'s picture as a card\'s', preview.src(big, true) === '' && preview.src(small) !== '');
    fs.rmSync(dir, { recursive: true, force: true });
  }

  // ---- an agent's step goes through the column's page, never a tab
  {
    preview.bridge = true;
    shell.posted.length = 0;
    const answer = preview.relayAgent({ op: 'read', id: 'fb-0123456789', session: 'faustian-chat-c1' }, 2000);
    const step = shell.posted.find((m) => m.op === 'pv' && m.msg.type === 'browserAgent');
    check('the step is handed to the shell page\'s preview', !!step && step.msg.op === 'read');
    shell.provider.onMessage({ op: 'pv', msg: { type: 'browserAgentDone', rid: step && step.msg.rid, ok: true, data: { url: 'https://example.test/' } } });
    const got = await answer;
    check('its answer comes back from there', got.ok && got.data.url === 'https://example.test/', got);
    check('still no tab', created.length === 0);
  }

  // ---- the chat shown was closed: no chat now, not its files
  {
    preview.show({ id: 'c1', sessionId: 's1', title: 'Sohbet', color: '', cwd: os.tmpdir() }, [path.join(ROOT, 'package.json')], undefined, 'sim:UDID-1', null);
    preview.forgetChat('c2');
    check('another chat closed: the preview keeps the chat it shows', preview.current.chat && preview.current.chat.id === 'c1' && preview.current.files.length === 1);
    shell.posted.length = 0;
    preview.forgetChat('c1');
    const state = shell.posted.find((m) => m.op === 'pv' && m.msg.type === 'state');
    check('its chat closed: no chat and none of its files, sent to the page at once', preview.current.chat === null && preview.current.files.length === 0 && state && state.msg.chat === null && state.msg.files.length === 0 && state.msg.browsers.length === 0, state && state.msg);
    check('a device picked to watch stays picked', preview.current.select === 'sim:UDID-1');
    const page = fs.readFileSync(path.join(ROOT, 'media', 'previewview.js'), 'utf8');
    const tr = require('../i18n').tables().tr;
    check('with no chat the page says so, not "Bu sohbet henüz dosya üretmedi"', /T\(state\.chat \? 'previewEmpty' : 'previewNoChat'\)/.test(page) && /T\(state\.chat \? 'previewEmptySims' : 'previewNoChatSims'\)/.test(page) && /^Açık sohbet yok\./.test(tr.previewNoChat) && /^Açık sohbet yok\./.test(tr.previewNoChatSims) && !/sohbet henüz/.test(tr.previewNoChat + tr.previewNoChatSims));
    const ext = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8').replace(/\r\n/g, '\n'); // CRLF in a Windows checkout
    check('a chat closing tells the preview', /open\.delete\(session\.id\);\n[^\n]*\n\s*if \(preview\) \{ preview\.forgetChat\(session\.id\); syncPreview\(\); \}/.test(ext));
  }

  // ---- the page loaded again, the shell closed
  {
    shell.posted.length = 0;
    shell.provider.onReady();
    check('the page loaded again: the preview is mounted again', shell.posted.some((m) => m.op === 'pvMount'));
    shell.provider.onClose();
    check('the shell closed: the column\'s preview is gone, PreviewPanel lets go of it', preview.panel === null && area.pv === null);
    shell.panel = null;
    check('without the shell the preview is a tab of its own again', preview.surface() === null);
  }

  // ---- the page code it mounts
  {
    const view = fs.readFileSync(path.join(ROOT, 'media', 'previewview.js'), 'utf8');
    check('previewview.js mounts in a box the shell gives it, and on its own in its tab', /window\.FaustianPreview = \{ mount \}/.test(view) && /mount\(document, typeof acquireVsCodeApi/.test(view) && /if \(window\.FaustianShell\)/.test(view));
    check('its colour goes on its own box, never the shell page\'s root', /box\.style\.setProperty\('--accent'/.test(view) && !/document\.documentElement\.style\.setProperty/.test(view));
    check('an agent\'s step is taken only from the extension (its own origin, not a frame)', /browserAgent' && BC\) \{ if \(e\.origin === location\.origin && !\[\.\.\.document\.querySelectorAll\('iframe'\)\]/.test(view));
    const card = fs.readFileSync(path.join(ROOT, 'media', 'browsercard.js'), 'utf8');
    check('a browser card\'s page is cut to what the card shows and hidden when anything of the page covers it', /function rectOf\(el\)/.test(card) && /overflowX === 'visible' && cs\.overflowY === 'visible'/.test(card) && /document\.elementFromPoint\(x, y\)/.test(card) && /faustianBrowser: 'hide'/.test(card));
    check('…checked again a few times a second, and when the shell moves its box', /setInterval\(\(\) => \{ if \(shown && bridge\) \{ place\(false\); \} \}, 200\)/.test(card) && /relayout: \(\) => place\(\)/.test(card));
    check('its strip and bar are looked up in its own box', /scope\.querySelector\(`#strip \.bcard/.test(card) && /scope\.querySelector\('#head small'\)/.test(card) && !/document\.querySelector\(/.test(card));
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    check('Ajanlar loads only the extension\'s own scripts for it, with the page\'s nonce', /vscode-\(cdn\|resource\)/.test(page) && /sc\.nonce = NONCE/.test(page));
    check('the box follows the Önizleme slot and is hidden out of it', /querySelector\('#root \.ajan \.pvslot'\)/.test(page) && /pvbox\.classList\.toggle\('off', !slot\)/.test(page));
    const shellPage = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'shell.js'), 'utf8');
    check('the shell page takes the extension\'s messages only from its own origin', /e\.origin !== location\.origin\) \{ return; \}/.test(shellPage));
    const frame = fs.readFileSync(path.join(REPO, 'build', 'frame', 'faustian-browser.js'), 'utf8');
    check('the editor\'s browser cuts a page to its webview too', /function place\(frame, rect\)/.test(frame));
  }

  console.log(`\nshell-preview: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
