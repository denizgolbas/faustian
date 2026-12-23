// The preview's browser cards: the cards each chat keeps (previewbrowser.js), what an address bar
// turns into an address, the workbench script that lays the editor's browser over a card
// (build/frame/faustian-browser.js: what it accepts from a page and where it may draw), and the
// build step that hands it the editor's browser service (build/patch-browser.js).
// Run: node test/preview-browser.test.js
const fs = require('fs');
const path = require('path');
const web = require('../previewbrowser');
const frame = require('../../build/frame/faustian-browser.js');
const patch = require('../../build/patch-browser.js');
const i18n = require('../i18n');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

/** A memento as the editor's globalState: get and update. */
function memento() {
  const data = new Map();
  return { data, get: (k) => data.get(k), update: (k, v) => { data.set(k, JSON.parse(JSON.stringify(v))); return Promise.resolve(); } };
}

// ---- what is typed into the address bar
{
  const a = (s, e) => web.toAddress(s, e);
  check('a full address stays as it is', a('https://example.com/a?b=1#c') === 'https://example.com/a?b=1#c');
  check('a host gets https', a('github.com') === 'https://github.com/' && a('docs.github.com/en') === 'https://docs.github.com/en');
  check('localhost and this computer get http, with port and path', a('localhost:5173') === 'http://localhost:5173/' && a('localhost:3000/api') === 'http://localhost:3000/api' && a('127.0.0.1:8080') === 'http://127.0.0.1:8080/');
  check('the local network gets http', a('192.168.1.20:8081') === 'http://192.168.1.20:8081/' && a('10.0.0.5') === 'http://10.0.0.5/' && a('my-mac.local:19006') === 'http://my-mac.local:19006/');
  check('words are searched for, with the editor\'s engine', a('how to center a div') === 'https://www.google.com/search?q=how+to+center+a+div' && a('vite hmr', 'duckduckgo') === 'https://duckduckgo.com/?q=vite+hmr' && a('x', 'bing').startsWith('https://www.bing.com/'));
  check('an unknown engine falls back to Google', a('hello world', 'none').startsWith('https://www.google.com/search?q=hello+world'));
  check('a single word that is no host is searched', a('react').startsWith('https://www.google.com/search?q=react'));
  check('other kinds of address are refused', [a('javascript:alert(1)'), a('file:///etc/passwd'), a('vscode://settings'), a('data:text/html,x'), a('ftp://example.com/'), a('about:config')].every((x) => x === null));
  check('nothing typed is nothing', a('') === null && a('   ') === null && a(null) === null);
  check('an address with spaces in front and behind is trimmed', a('  example.org  ') === 'https://example.org/');
}

// ---- card keys and screenshot names
{
  const id = web.newId();
  check('a new card\'s id fits the frame\'s pattern', /^[A-Za-z0-9-]{8,64}$/.test(id) && id !== web.newId());
  check('a card\'s key is web:<id>, and back', web.keyOf(id) === `web:${id}` && web.idOf(web.keyOf(id)) === id && web.isKey(web.keyOf(id)));
  check('files and other cards are not browser keys', !web.isKey('/tmp/a.png') && !web.isKey('sim:abc') && !web.isKey('web:') && !web.isKey('web:a/b') && web.idOf('dk:x') === null);
  const name = web.shotName('GitHub · Change is constant', 'https://github.com/', new Date(2026, 11, 23, 9, 5, 7));
  check('a screenshot is named by the page and the time, as one word', name === 'GitHub-Change-is-constant-2026-12-23-090507.png', name);
  check('a page with no title is named by its host', web.shotName('', 'http://localhost:5173/', new Date(2026, 0, 2, 3, 4, 5)) === 'localhost-5173-2026-01-02-030405.png');
  check('a screenshot name has no path in it', !/[\\/]/.test(web.shotName('../../etc/passwd', '')));
}

// ---- each chat's cards
{
  const m = memento();
  const cards = new web.BrowserCards(m);
  const chat = { id: 'chat-1', sessionId: 'sess-1' };
  check('a chat starts with no cards', cards.list(chat).length === 0);
  const k1 = cards.add(chat, 'https://example.com/');
  const k2 = cards.add(chat, '');
  check('cards are added with an address or blank', web.isKey(k1) && web.isKey(k2) && cards.list(chat).length === 2 && cards.list(chat)[1].url === '');
  check('an address already shown uses that card', cards.add(chat, 'https://example.com/') === k1 && cards.list(chat).length === 2);
  check('another chat has its own cards', cards.list({ id: 'chat-2' }).length === 0);
  const k3 = cards.add(chat, 'javascript:alert(1)');
  check('a card that is not a web address is kept blank', cards.find('chat-1', web.idOf(k3)).url === '');
  check('what a page reports is kept: its address and title', cards.update('chat-1', web.idOf(k2), 'http://localhost:5173/', 'devapp') && cards.list(chat).find((c) => web.keyOf(c.id) === k2).title === 'devapp');
  check('an unchanged report changes nothing', cards.update('chat-1', web.idOf(k2), 'http://localhost:5173/', 'devapp') === false);
  check('a report with an address of another kind keeps the old one', cards.update('chat-1', web.idOf(k2), 'file:///etc/passwd', 'x') && cards.find('chat-1', web.idOf(k2)).url === 'http://localhost:5173/');
  check('a popup keeps the id the editor gave it', web.idOf(cards.add(chat, 'https://accounts.example.com/', 'popup-1234-abcd')) === 'popup-1234-abcd');
  check('an id of another shape is not taken', web.idOf(cards.add(chat, 'https://a.example.com/', 'bad id/..')) !== 'bad id/..');
  while (cards.list(chat).length < web.MAX_CARDS) { cards.add(chat, ''); }
  check(`a chat has at most ${web.MAX_CARDS} cards: the next one is refused, none is dropped`, cards.add(chat, 'https://new.example.com/') === null && cards.list(chat).length === web.MAX_CARDS && !!cards.find('chat-1', web.idOf(k1)));
  check('a card closes', cards.remove('chat-1', web.idOf(k1)) && !cards.find('chat-1', web.idOf(k1)) && cards.remove('chat-1', web.idOf(k1)) === false);

  const kept = m.data.get(web.STORE_KEY);
  check('the cards are kept by the chat\'s agent session, without blank ones', Array.isArray(kept['sess-1']) && kept['sess-1'].every((c) => c.url) && kept['sess-1'].length === 3, kept);
  const again = new web.BrowserCards(m);
  const reopened = again.list({ id: 'chat-9', sessionId: 'sess-1' });
  check('a chat reopened after a restart (a new tab, the same session) finds its cards', reopened.length === 3 && reopened.some((c) => c.url === 'http://localhost:5173/' && c.title === 'x'));
  check('a chat with no session keeps its cards for this run only', (() => { const c = new web.BrowserCards(m); c.add({ id: 'x' }, 'https://example.org/'); return !Object.keys(m.data.get(web.STORE_KEY)).includes('undefined') && c.list({ id: 'x' }).length === 1; })());
  for (let i = 0; i < web.MAX_KEPT + 5; i++) { again.add({ id: `c${i}`, sessionId: `s${i}` }, `https://example.com/${i}`); }
  const all = Object.keys(m.data.get(web.STORE_KEY));
  check(`the cards of at most ${web.MAX_KEPT} chats are kept, the newest`, all.length === web.MAX_KEPT && all.includes(`s${web.MAX_KEPT + 4}`) && !all.includes('s0'), all.length);
  m.data.set(web.STORE_KEY, { bad: [{ id: '../x', url: 'https://example.com/' }, { id: 'goodid-123', url: 'javascript:1' }] });
  const odd = new web.BrowserCards(m).list({ id: 'z', sessionId: 'bad' });
  check('kept cards with a bad id or address are not trusted', odd.length === 1 && odd[0].id === 'goodid-123' && odd[0].url === '');
  check('no memento: cards still work', new web.BrowserCards().add({ id: 'q' }, 'https://example.com/') !== null);
}

// ---- the workbench script: what it accepts from a card's page
{
  const ok = (d) => frame.valid(d);
  const rect = { x: 0, y: 40, w: 600, h: 400 };
  check('hello, show, steering and closing are accepted', ok({ faustianBrowser: 'hello' }) && ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect, url: 'https://github.com/', t: 1 }) && ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect })
    && ['hide', 'back', 'forward', 'reload', 'close', 'shot', 'focus'].every((op) => ok({ faustianBrowser: op, id: 'fb-0123456789' })) && ok({ faustianBrowser: 'go', id: 'fb-0123456789', url: 'http://localhost:5173/' }));
  check('an unknown operation is refused', !ok({ faustianBrowser: 'eval', id: 'fb-0123456789' }) && !ok({ faustianBrowser: 'stop', id: 'fb-0123456789' }));
  check('only http(s) and about:blank are opened', !ok({ faustianBrowser: 'go', id: 'fb-0123456789', url: 'javascript:alert(1)' }) && !ok({ faustianBrowser: 'go', id: 'fb-0123456789', url: 'file:///etc/passwd' })
    && !ok({ faustianBrowser: 'go', id: 'fb-0123456789', url: 'vscode-file://vscode-app/x' }) && !ok({ faustianBrowser: 'go', id: 'fb-0123456789', url: 'https://' }) && ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect, url: 'about:blank' }));
  check('go needs an address', !ok({ faustianBrowser: 'go', id: 'fb-0123456789' }));
  check('an id of another shape is refused', !ok({ faustianBrowser: 'hide', id: '../../x' }) && !ok({ faustianBrowser: 'hide', id: 'short' }) && !ok({ faustianBrowser: 'hide', id: 7 }) && !ok({ faustianBrowser: 'hide' }));
  check('show needs a sane rectangle; others take none', !ok({ faustianBrowser: 'show', id: 'fb-0123456789' }) && !ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect: { x: 0, y: 0, w: -5, h: 10 } })
    && !ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect: { x: 0, y: 0, w: 1e9, h: 10 } }) && !ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect: { x: 0, y: 0, w: 10, h: 10, z: 1 } })
    && !ok({ faustianBrowser: 'show', id: 'fb-0123456789', rect: { x: NaN, y: 0, w: 10, h: 10 } }) && !ok({ faustianBrowser: 'hide', id: 'fb-0123456789', rect }));
  check('a message with other keys is refused', !ok({ faustianBrowser: 'hide', id: 'fb-0123456789', script: 'x' }) && !ok({ faustianBrowser: 'hello', id: 'fb-0123456789' }) && !ok(null) && !ok([]) && !ok('hello'));
  check('a too long address is refused', !ok({ faustianBrowser: 'go', id: 'fb-0123456789', url: `https://example.com/${'a'.repeat(9000)}` }));
}

// ---- where a card's page may be drawn
{
  const f = { left: 700, top: 80, right: 1400, bottom: 880 };
  const at = frame.place(f, { x: 140, y: 60, w: 560, h: 740 });
  check('the area is moved by where the webview is', at && at.x === 840 && at.y === 140 && at.width === 560 && at.height === 740, at);
  const big = frame.place(f, { x: -1, y: -1, w: 20000, h: 20000 });
  check('an area larger than the webview is cut to it: the page never covers the editor', big.x >= f.left && big.y >= f.top && big.x + big.width <= f.right && big.y + big.height <= f.bottom, big);
  check('an area outside the webview is not shown', frame.place(f, { x: 800, y: 0, w: 100, h: 100 }) === null && frame.place(f, { x: 0, y: 0, w: 2, h: 400 }) === null);
  const r = { left: 0, top: 0, right: 100, bottom: 100 };
  check('overlaps: a menu over the area hides the page, one beside it does not', frame.overlaps(r, { x: 50, y: 50, width: 100, height: 100 }) && !frame.overlaps(r, { x: 100, y: 0, width: 50, height: 50 }));
}

// ---- what a card's page is told
{
  const st = frame.stateOf('fb-0123456789', { url: 'https://github.com/', title: 'GitHub', loading: 1, canGoBack: true, canGoForward: 0, error: { errorCode: -105, errorDescription: 'ERR_NAME_NOT_RESOLVED' }, favicon: 'data:image/png;base64,AAAA' });
  check('the state is plain values', st.faustianBrowserEvent === 'state' && st.loading === true && st.canGoBack === true && st.canGoForward === false && st.error === 'ERR_NAME_NOT_RESOLVED' && st.favicon.startsWith('data:image/png'));
  check('a favicon that is no picture is left out', frame.stateOf('x', { favicon: 'javascript:alert(1)' }).favicon === '' && frame.stateOf('x', { favicon: `data:image/png;base64,${'A'.repeat(70000)}` }).favicon === '');
  check('no error is an empty one', frame.stateOf('x', {}).error === '' && frame.stateOf('x', {}).url === '');
  const bytes = new Uint8Array([0, 1, 2, 250, 255]);
  check('a screenshot\'s bytes become base64, from the editor\'s buffer too', frame.base64(bytes) === Buffer.from(bytes).toString('base64') && frame.base64({ buffer: bytes }) === Buffer.from(bytes).toString('base64') && frame.base64(null) === '');
  const many = new Uint8Array(200000).map((_, i) => i % 256);
  check('a large screenshot is encoded whole', frame.base64(many) === Buffer.from(many).toString('base64'));
}

// ---- the build step: the editor's browser service handed to the script
{
  const js = 'var a=1;var _I=pe("playwrightService");let x=class{constructor(e){let w=e.getChannel(Dhn);this._browserViewService=iu.toService(w),this._mainWindowId=bt.vscodeWindowId,this._go()}};function lay(){this._model.layout({x:1,zoomFactor:nf(this.window),cornerRadius:g})}';
  const out = patch.patchScript(js);
  check('the service is put on its global with the zoom function and the Playwright service\'s id', !out.error && out.js.includes(`this._browserViewService=iu.toService(w),globalThis.${patch.GLOBAL}=Object.freeze({service:this,zoom:nf,playwright:_I}),this._mainWindowId=`), out);
  check('without the Playwright service it stops the build', /playwright/.test(patch.patchScript(js.replace('"playwrightService"', '"elseService"')).error || ''));
  check('running it again changes nothing', patch.patchScript(out.js).js === out.js);
  check('without the service it stops the build', /browser service/.test(patch.patchScript(js.replace('this._mainWindowId', 'this._windowId')).error || ''));
  check('without one zoom function it stops the build', /zoom/.test(patch.patchScript(js.replace('nf(this.window)', 'zz(this.window)') + 'f({zoomFactor:nf(this.window)})').error || '') && /zoom/.test(patch.patchScript(js.replace('zoomFactor:nf(this.window)', '')).error || ''));
  const html = '<html>\n\t<head>\n\t\t<meta charset="utf-8" />\n\t</head>\n\t<body></body>\n</html>';
  const once = patch.patchHtml(html).html;
  check('the page gets the script line once', (once.match(/faustian-browser\.js/g) || []).length === 1 && patch.patchHtml(once).html === once && once.indexOf('faustian-browser.js') < once.indexOf('</head>'));
  check('a page with no single </head> stops the build', !!patch.patchHtml('<html></html>').error);
  const build = fs.readFileSync(path.join(__dirname, '..', '..', 'build', 'build.sh'), 'utf8');
  check('the build runs the step after the top bar\'s', build.indexOf('patch-browser.js') > build.indexOf('patch-frame.js') && build.includes('patch-browser.js'));
}

// ---- the page's words, in both languages
{
  const t = i18n.tables();
  const keys = Object.keys(require('../i18n-browser').en);
  check('every browser word is in English and Turkish', keys.every((k) => typeof t.en[k] === 'string' && typeof t.tr[k] === 'string' && t.en[k] !== t.tr[k]), keys.filter((k) => !t.tr[k]));
  const css = fs.readFileSync(path.join(__dirname, '..', 'media', 'browsercard.css'), 'utf8');
  const page = fs.readFileSync(path.join(__dirname, '..', 'media', 'browsercard.js'), 'utf8');
  check('the page draws with the preview\'s own colours', /var\(--line\)/.test(css) && /var\(--accent\)/.test(css) && !/#[0-9a-f]{6}/i.test(css.replace(/#f48771/i, '')));
  check('the page talks only to the workbench page, by its origin', page.includes("const TOP = 'vscode-file://vscode-app'") && page.includes('e.source !== window.top'));
}

console.log(`\npreview browser: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
