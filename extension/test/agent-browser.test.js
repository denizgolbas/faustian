// An agent's own web pages in its chat's preview: the browser tools of the ops table
// (link/browser.js), the window's rules (agentbrowser.js: the setting, http(s) only, only the
// agent's own cards, the user's "Stop agent"), the cards it keeps (previewbrowser.js), what the
// workbench script accepts for an agent and how it makes an agent's page (build/frame/faustian-browser.js),
// and the whole way from an MCP tool call through the hub to the window and back.
// Run: node test/agent-browser.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-agent-browser-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, settle, startHub, fakeWindow, mcpClient, rawLink } = require('./fakes');
const ops = require('../link/ops');
const web = require('../previewbrowser');
const ab = require('../agentbrowser');
const frame = require('../../build/frame/faustian-browser.js');
const i18n = require('../i18n');

const BROWSER_TOOLS = ['click_element', 'close_browser_page', 'list_browser_pages', 'navigate_page', 'open_browser_page', 'read_page', 'screenshot_page', 'type_in_page'];

/** A memento as the editor's globalState. */
function memento() {
  const data = new Map();
  return { data, get: (k) => data.get(k), update: (k, v) => { data.set(k, JSON.parse(JSON.stringify(v))); return Promise.resolve(); } };
}

/** agentbrowser.create with a fake editor browser: every step it is handed, and what it answers. */
function harness(opts = {}) {
  const cards = new web.BrowserCards(memento());
  const steps = [];
  const shown = [];
  const h = {
    cards, steps, shown, on: true, bridgeWhy: '',
    answer: (step) => {
      if (step.op === 'open') { return { ok: true, data: { url: step.url, title: 'Dev App', summary: '- heading "Dev App" [ref=e1]\n- button "Count" [ref=e2]' } }; }
      if (step.op === 'shot') { return { ok: true, data: { url: 'http://localhost:5173/', title: 'Dev App', data: '/9j/4AAQSkZJRg==' } }; }
      if (step.op === 'text') { return { ok: true, data: { url: 'http://localhost:5173/', title: 'Dev App', text: 'Dev App\nCount: 3' } }; }
      return { ok: true, data: { url: 'http://localhost:5173/', title: 'Dev App', summary: '- button "Count: 1" [ref=e2]' } };
    },
    ...opts,
  };
  h.api = ab.create({
    cards,
    enabled: () => h.on,
    bridge: async () => h.bridgeWhy,
    relay: async (step) => { steps.push(step); return h.answer(step); },
    shown: (chat, key) => shown.push([chat.id, key]),
    changed: () => {},
  });
  return h;
}

async function units() {
  // ---- the ops table
  const rows = ops.OPS.filter((o) => o.name.startsWith('browser.'));
  check('the browser tools are in the ops table, with VS Code\'s names for its own agent browser tools', rows.map((o) => o.tool).sort().join() === BROWSER_TOOLS.join(), rows.map((o) => o.tool));
  check('each needs the browser grant, and only while the user lets agents use the browser', rows.every((o) => o.grant === 'browser' && o.agentsIf === 'mayBrowse'));
  check('every one is about the agent\'s own page by its id', rows.filter((o) => !['browser.open', 'browser.list'].includes(o.name)).every((o) => o.args.page && o.args.page.required));
  check('open_browser_page says the user\'s sign-ins are never there, and only http(s)', /never there/.test(ops.byName['browser.open'].description) && /http and https/.test(ops.byName['browser.open'].description));
  check('the table\'s argument check still applies (a page id too long)', /too long/.test(ops.check(ops.byName['browser.read'], { page: 'x'.repeat(65) })));

  // ---- addresses and steps
  check('an agent opens http and https, localhost included', ab.agentAddress('http://localhost:5173') === 'http://localhost:5173/' && ab.agentAddress('https://example.com/a?b=1') === 'https://example.com/a?b=1' && ab.agentAddress('http://127.0.0.1:4780/x') === 'http://127.0.0.1:4780/x');
  check('...and nothing else', ['file:///etc/passwd', 'javascript:alert(1)', 'data:text/html,x', 'about:blank', 'vscode://settings', 'ftp://example.com/', 'chrome://settings', 'example.com', ''].every((u) => ab.agentAddress(u) === null));
  check('what is wrong with a call is said before anything is done', /http and https/.test(ab.problem('browser.open', { url: 'file:///x' }))
    && /url, back/.test(ab.problem('browser.navigate', { page: 'p', type: 'sideways' }))
    && /needs an http/.test(ab.problem('browser.navigate', { page: 'p', type: 'url' }))
    && ab.problem('browser.navigate', { page: 'p', type: 'back' }) === ''
    && /outline or text/.test(ab.problem('browser.read', { page: 'p', mode: 'html' }))
    && /ref .* or a selector/.test(ab.problem('browser.click', { page: 'p', element: 'x' }))
    && /left, right or middle/.test(ab.problem('browser.click', { page: 'p', ref: 'e1', button: 'side' }))
    && /text or key/.test(ab.problem('browser.type', { page: 'p' })));
  const st = ab.stepOf;
  check('a click goes by its ref (as the editor\'s own tools do) or its selector', JSON.stringify(st('browser.click', { ref: 'e7' }).args) === JSON.stringify({ selector: 'aria-ref=e7', button: 'left', dbl: false }) && st('browser.click', { selector: '#go', dblClick: true, button: 'right' }).args.selector === '#go');
  check('typing: text with submit, or a key; an element when given', JSON.stringify(st('browser.type', { ref: 'e3', text: 'hi', submit: true }).args) === JSON.stringify({ selector: 'aria-ref=e3', text: 'hi', submit: true }) && JSON.stringify(st('browser.type', { key: 'Enter' }).args) === JSON.stringify({ key: 'Enter', submit: false }));
  check('navigate: an address, back, forward, reload', st('browser.navigate', { url: 'https://example.com' }).op === 'go' && st('browser.navigate', { url: 'https://example.com' }).url === 'https://example.com/' && ['back', 'forward', 'reload'].every((t) => st('browser.navigate', { type: t }).op === t));
  check('read: the outline by default, or the text', st('browser.read', {}).op === 'read' && st('browser.read', { mode: 'text' }).op === 'text');
  check('a chat\'s agent session has a plain name, one for each chat', ab.sessionOf('c-12') === 'faustian-chat-c-12' && ab.sessionOf('a b/"c') === 'faustian-chat-abc' && ab.sessionOf('a') !== ab.sessionOf('b'));

  // ---- the cards: the user's and an agent's are never used for each other
  {
    const m = memento();
    const cards = new web.BrowserCards(m);
    const chat = { id: 'c1', sessionId: 's1' };
    const mine = cards.add(chat, 'https://example.com/');
    const theirs = cards.add(chat, 'https://example.com/', undefined, { agent: true });
    check('an agent\'s card is never the user\'s card for the same address', mine !== theirs && cards.find('c1', web.idOf(theirs)).agent === true && !cards.find('c1', web.idOf(mine)).agent);
    check('...nor the other way round', cards.add(chat, 'https://example.com/') === mine && cards.add(chat, 'https://example.com/', undefined, { agent: true }) === theirs);
    check('the chat a card is in is found by its id', cards.chatOf(web.idOf(theirs)) === 'c1' && cards.chatOf('fb-nothing-here') === null);
    check('the user stops an agent\'s card once', cards.stop('c1', web.idOf(theirs)) === true && cards.stop('c1', web.idOf(theirs)) === false && cards.stop('c1', web.idOf(mine)) === false);
    check('a stopped card is not used again for the agent', cards.add(chat, 'https://example.com/', undefined, { agent: true }) !== theirs);
    const kept = new web.BrowserCards(m).list({ id: 'c9', sessionId: 's1' });
    check('an agent\'s card and its stop are kept across restarts', kept.some((c) => c.id === web.idOf(theirs) && c.agent && c.stopped) && kept.some((c) => c.id === web.idOf(mine) && !c.agent && !c.stopped));
  }

  // ---- the window's rules
  {
    const h = harness();
    const chat = { id: 'chat-a', sessionId: 'sa' };
    const other = { id: 'chat-b', sessionId: 'sb' };
    const opened = await h.api.run(chat, 'browser.open', { url: 'http://localhost:5173' });
    const page = opened.ok && opened.data.page;
    check('open: a new agent card in the agent\'s own chat, shown, with the page\'s outline', opened.ok && h.cards.find('chat-a', page).agent && /ref=e2/.test(opened.data.outline) && h.shown.length === 1 && h.shown[0][0] === 'chat-a', opened);
    check('...made in the chat\'s agent session, for that address only', h.steps[0].op === 'open' && h.steps[0].session === 'faustian-chat-chat-a' && h.steps[0].url === 'http://localhost:5173/' && h.steps[0].id === page, h.steps[0]);
    check('...and its title kept with the card', h.cards.find('chat-a', page).title === 'Dev App');
    const again = await h.api.run(chat, 'browser.open', { url: 'http://localhost:5173/' });
    check('the same address again uses the same card', again.ok && again.data.page === page && h.cards.list(chat).length === 1);
    const fresh = await h.api.run(chat, 'browser.open', { url: 'http://localhost:5173/', newPage: true });
    check('...unless newPage', fresh.ok && fresh.data.page !== page && h.cards.list(chat).length === 2);
    const listed = await h.api.run(chat, 'browser.list', {});
    check('list: only the agent\'s own cards', listed.ok && listed.data.pages.length === 2 && listed.data.pages.every((p) => p.controlled));

    const userKey = h.cards.add(chat, 'https://mail.example.com/');
    const userPage = web.idOf(userKey);
    const n = h.steps.length;
    const intoUser = await h.api.run(chat, 'browser.read', { page: userPage });
    check('the user\'s own card is never the agent\'s, even in its own chat', !intoUser.ok && /No page/.test(intoUser.error) && h.steps.length === n, intoUser);
    const fromOther = await h.api.run(other, 'browser.screenshot', { page });
    check('another chat\'s agent cannot reach this agent\'s page', !fromOther.ok && /No page/.test(fromOther.error) && h.steps.length === n);
    const listedOther = await h.api.run(other, 'browser.list', {});
    check('...nor see it in its list', listedOther.ok && listedOther.data.pages.length === 0);

    const shot = await h.api.run(chat, 'browser.screenshot', { page });
    check('screenshot: a JPEG for the agent', shot.ok && shot.data.image.mimeType === 'image/jpeg' && shot.data.image.data === '/9j/4AAQSkZJRg==' && h.steps.at(-1).op === 'shot' && h.steps.at(-1).args.fullPage === false, shot);
    const text = await h.api.run(chat, 'browser.read', { page, mode: 'text' });
    const outline = await h.api.run(chat, 'browser.read', { page });
    check('read: the text, or the outline', text.ok && /Count: 3/.test(text.data.text) && outline.ok && /ref=e2/.test(outline.data.outline));
    const click = await h.api.run(chat, 'browser.click', { page, ref: 'e2', element: 'Count button' });
    check('click: by ref, in the agent\'s session, with the outline after', click.ok && h.steps.at(-1).op === 'click' && h.steps.at(-1).args.selector === 'aria-ref=e2' && h.steps.at(-1).session === 'faustian-chat-chat-a' && /Count: 1/.test(click.data.outline));
    const typed = await h.api.run(chat, 'browser.type', { page, ref: 'e5', element: 'name', text: 'Ada', submit: true });
    check('type: into the element, then Enter', typed.ok && h.steps.at(-1).op === 'type' && h.steps.at(-1).args.text === 'Ada' && h.steps.at(-1).args.submit === true);
    const nav = await h.api.run(chat, 'browser.navigate', { page, type: 'back' });
    check('navigate back', nav.ok && h.steps.at(-1).op === 'back');
    const badNav = await h.api.run(chat, 'browser.navigate', { page, url: 'file:///etc/passwd' });
    check('navigate to anything but http(s) is refused before the browser is asked', !badNav.ok && h.steps.at(-1).op === 'back');

    // The user's "Stop agent".
    check('the user stops the agent\'s control', await h.api.stop(chat, page) === true && h.steps.at(-1).op === 'release' && h.steps.at(-1).id === page && h.steps.at(-1).session === 'faustian-chat-chat-a');
    const after = await h.api.run(chat, 'browser.read', { page });
    check('...after which the agent can no longer read or use the page', !after.ok && /stopped your control/.test(after.error) && h.steps.at(-1).op === 'release', after);
    const listedAfter = await h.api.run(chat, 'browser.list', {});
    check('...and its list says so', listedAfter.data.pages.find((p) => p.page === page).controlled === false);
    check('stopping a card twice, or the user\'s card, does nothing', await h.api.stop(chat, page) === false && await h.api.stop(chat, userPage) === false);
    const reopen = await h.api.run(chat, 'browser.open', { url: 'http://localhost:5173/' });
    check('opening the address again uses the agent\'s card still in its control, never the stopped one', reopen.ok && reopen.data.page === fresh.data.page && reopen.data.page !== page, reopen);

    const closed = await h.api.run(chat, 'browser.close', { page: fresh.data.page });
    check('close: the agent closes its own page and card', closed.ok && !h.cards.find('chat-a', fresh.data.page) && h.steps.at(-1).op === 'close');

    // The setting.
    h.on = false;
    const k = h.steps.length;
    const off = await h.api.run(chat, 'browser.open', { url: 'https://example.com' });
    check('with faustian.browser.agents off, every call is refused and nothing is asked of the browser', !off.ok && /faustian\.browser\.agents/.test(off.error) && h.steps.length === k && !(await h.api.run(chat, 'browser.list', {})).ok);
  }
  {
    const h = harness({ answer: () => ({ ok: false, error: 'net::ERR_CONNECTION_REFUSED' }) });
    const chat = { id: 'chat-c' };
    const failed = await h.api.run(chat, 'browser.open', { url: 'http://localhost:9' });
    check('a page that did not open leaves no card behind', !failed.ok && /REFUSED/.test(failed.error) && h.cards.list(chat).length === 0);
    const h2 = harness();
    h2.bridgeWhy = 'this build of Faustian has no integrated browser for agents';
    const none = await h2.api.run(chat, 'browser.open', { url: 'https://example.com' });
    check('without the editor\'s browser the agent is told why', !none.ok && /no integrated browser/.test(none.error) && h2.steps.length === 0);
    const h3 = harness();
    for (let i = 0; i < web.MAX_CARDS; i++) { await h3.api.run(chat, 'browser.open', { url: `https://example.com/${i}` }); }
    const full = await h3.api.run(chat, 'browser.open', { url: 'https://example.com/more' });
    check('a full preview is said, with what to do', !full.ok && /close_browser_page/.test(full.error));
  }

  // ---- the workbench script: what it accepts for an agent, and how it makes an agent's page
  {
    const base = { faustianBrowser: 'agent', rid: 'ar-1', id: 'fb-0123456789abcdef', session: 'faustian-chat-c1' };
    const ok = (d) => frame.valid({ ...base, ...d });
    check('an agent\'s open and go take an http(s) address only', ok({ op: 'open', url: 'http://localhost:5173/' }) && ok({ op: 'go', url: 'https://example.com/' }) && !ok({ op: 'open', url: 'about:blank' }) && !ok({ op: 'open', url: 'file:///etc/passwd' }) && !ok({ op: 'open', url: 'javascript:alert(1)' }) && !ok({ op: 'open' }));
    check('the other steps take no address', ok({ op: 'read' }) && ok({ op: 'text' }) && !ok({ op: 'read', url: 'https://example.com/' }));
    check('a step needs its session and an id', !frame.valid({ ...base, op: 'read', session: undefined }) && !frame.valid({ ...base, op: 'read', session: 'a b' }) && !frame.valid({ ...base, op: 'read', rid: '' }) && !frame.valid({ ...base, op: 'read', id: 'x' }));
    check('unknown steps and unknown fields are refused', !ok({ op: 'eval' }) && !ok({ op: 'read', code: '1' }));
    check('click: a selector, a button, single or double', ok({ op: 'click', args: { selector: 'aria-ref=e2', button: 'left', dbl: false } }) && !ok({ op: 'click', args: { button: 'left', dbl: false } }) && !ok({ op: 'click', args: { selector: '#a', button: 'side', dbl: false } }) && !ok({ op: 'click', args: { selector: '#a', button: 'left', dbl: false, force: true } }));
    check('type: text or a key, never both', ok({ op: 'type', args: { text: 'hi', submit: false } }) && ok({ op: 'type', args: { selector: '#q', key: 'Enter', submit: false } }) && !ok({ op: 'type', args: { text: 'a', key: 'Enter', submit: false } }) && !ok({ op: 'type', args: { submit: false } }));
    check('shot: the visible part or the whole page', ok({ op: 'shot', args: { fullPage: true } }) && !ok({ op: 'shot' }));
    check('a card\'s show may name its agent session (to make the page again in it), other messages not', frame.valid({ faustianBrowser: 'show', id: base.id, rect: { x: 0, y: 0, w: 10, h: 10 }, agent: 'faustian-chat-c1' })
      && frame.valid({ faustianBrowser: 'show', id: base.id, rect: { x: 0, y: 0, w: 10, h: 10 }, agent: 'faustian-chat-c1', released: true })
      && !frame.valid({ faustianBrowser: 'go', id: base.id, url: 'https://example.com/', agent: 'faustian-chat-c1' })
      && !frame.valid({ faustianBrowser: 'show', id: base.id, rect: { x: 0, y: 0, w: 10, h: 10 }, released: true }));
    const o = frame.agentOptions('faustian-chat-c1', 'http://localhost:5173/');
    check('an agent\'s page: owned by the agent, in the chat\'s own agent session, seen by that agent only', o.owner.type === 'agent' && o.owner.sessionId === 'faustian-chat-c1' && o.session.scope === 'agent' && o.session.affinity === 'faustian-chat-c1' && o.initialAudiences.length === 1 && o.initialAudiences[0].sessionId === 'faustian-chat-c1' && o.initialUrl === 'http://localhost:5173/');
    check('...never the user\'s browser session', !['global', 'workspace'].includes(o.session.scope) && !/persist/.test(JSON.stringify(o)));
    check('a page the user took back is made with no audience', frame.agentOptions('faustian-chat-c1', '', true).initialAudiences.length === 0);
    check('a page is an agent\'s only when the editor says it owns it', frame.ownedBy({ owner: { type: 'agent', sessionId: 'faustian-chat-c1' } }, 'faustian-chat-c1') && !frame.ownedBy({ owner: { type: 'user' } }, 'faustian-chat-c1') && !frame.ownedBy({ owner: { type: 'agent', sessionId: 'faustian-chat-c2' } }, 'faustian-chat-c1') && !frame.ownedBy({}, 'faustian-chat-c1'));
    const src = fs.readFileSync(path.join(__dirname, '..', '..', 'build', 'frame', 'faustian-browser.js'), 'utf8');
    check('the user\'s Stop takes the agent out of the page\'s audience in the editor', /setAudience\(d\.id, \{ type: 'agent', sessionId: d\.session \}, false\)/.test(src));
    check('the agent\'s steps go through the editor\'s Playwright service, by the agent\'s session', /pw\.invokeFunction\(d\.session, d\.id/.test(src) && /pw\.getSummary\(d\.session, d\.id\)/.test(src));
  }

  // ---- the page and the words
  {
    const page = fs.readFileSync(path.join(__dirname, '..', 'media', 'browsercard.js'), 'utf8');
    const view = fs.readFileSync(path.join(__dirname, '..', 'media', 'previewview.js'), 'utf8');
    check('an agent\'s step reaches the page from the extension only, never from a frame shown in it', /browserAgent' && BC\) \{ if \(e\.origin === location\.origin && !\[\.\.\.document\.querySelectorAll\('iframe'\)\]\.some\(\(f\) => f\.contentWindow === e\.source\)\)/.test(view));
    check('the card shows the agent\'s mark and a Stop button', /bagent/.test(page) && /browserAgentUsing/.test(page) && /browserAgentStop/.test(page));
    for (const lang of ['en', 'tr']) {
      i18n.setLanguage(lang);
      check(`the agent's words in ${lang}`, ['browserAgentBadge', 'browserAgentUsing', 'browserAgentStop', 'browserAgentStopTip', 'browserAgentStopped', 'browserAgentReleased'].every((k) => i18n.t(k) && i18n.t(k) !== k));
    }
    i18n.setLanguage('tr');
    check('in Turkish the mark says "Ajan kullanıyor"', i18n.t('browserAgentUsing') === 'Ajan kullanıyor');
    i18n.setLanguage('en');
    check('in English it says "Agent is using this"', i18n.t('browserAgentUsing') === 'Agent is using this');
    const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));
    const setting = pkg.contributes.configuration.properties ? pkg.contributes.configuration.properties['faustian.browser.agents'] : [].concat(pkg.contributes.configuration).map((c) => c.properties && c.properties['faustian.browser.agents']).find(Boolean);
    const en = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.nls.json'), 'utf8'));
    const tr = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.nls.tr.json'), 'utf8'));
    check('the setting faustian.browser.agents: on by default, described in English and Turkish', setting && setting.type === 'boolean' && setting.default === true && setting.description === '%cfg.browser.agents%' && /never yours/.test(en['cfg.browser.agents']) && /asla seninkini/.test(tr['cfg.browser.agents']));
  }
}

async function live() {
  const clients = [];
  let hub = null;
  process.on('exit', () => { for (const c of clients) { try { c.child.kill(); } catch { /* gone */ } } try { if (hub) { hub.kill(); } } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing */ } });
  hub = await startHub();
  const w = await fakeWindow('One');
  const recep = w.openChat('Deli Recep');
  w.openChat('Varyemez Temel');
  await settle();
  const calls = [];
  w.browse = async (session, op, args) => {
    calls.push({ chat: session.id, op, args });
    if (op === 'browser.screenshot') { return { ok: true, data: { page: args.page, url: 'http://localhost:5173/', title: 'Dev App', image: { mimeType: 'image/jpeg', data: '/9j/4AAQSkZJRg==' } } }; }
    return { ok: true, data: { page: 'fb-0123456789abcdef', url: 'http://localhost:5173/', title: 'Dev App', outline: '- button "Count" [ref=e2]' } };
  };
  const agent = mcpClient({ FAUSTIAN_CHAT_TOKEN: recep.chatToken });
  clients.push(agent);
  const tools = await agent.tools();
  check('an agent inside Faustian sees the browser tools', BROWSER_TOOLS.every((t) => tools.includes(t)), tools);
  const opened = await agent.call('open_browser_page', { url: 'http://localhost:5173' });
  check('open_browser_page reaches the agent\'s own chat in its window', opened.ok && calls.length === 1 && calls[0].chat === recep.id && calls[0].op === 'browser.open' && calls[0].args.url === 'http://localhost:5173' && opened.data.page === 'fb-0123456789abcdef', opened.text);
  const shot = await agent.request('tools/call', { name: 'screenshot_page', arguments: { page: 'fb-0123456789abcdef' } });
  const content = shot.result && shot.result.content;
  check('screenshot_page comes back as an image for the agent', content && content[0].type === 'image' && content[0].mimeType === 'image/jpeg' && content[0].data === '/9j/4AAQSkZJRg==', content);
  check('...and its bytes only there, not in the text', content && content.length === 2 && !content[1].text.includes('/9j/4AAQ') && !JSON.stringify(shot.result.structuredContent || {}).includes('/9j/4AAQ'));
  const unknownArg = await agent.call('read_page', { page: 'fb-0123456789abcdef', code: 'x' });
  check('arguments the table does not know are refused', !unknownArg.ok && /unknown argument/.test(unknownArg.text));

  // Not for anyone but an agent inside Faustian.
  const made = await w.remote.hubRequest({ t: 'mcpClients', op: 'add', name: 'Claude Desktop' });
  await w.remote.hubRequest({ t: 'mcpClients', op: 'update', client: made.data.id, grants: { start: true, permissions: true, jobs: true, jobsAdmin: true, autoChats: true } });
  const desktop = mcpClient({ FAUSTIAN_MCP_TOKEN: made.data.token });
  clients.push(desktop);
  check('an outside client never sees the browser tools, whatever its grants', !(await desktop.tools()).some((t) => BROWSER_TOOLS.includes(t)));
  const n = calls.length;
  const fromClient = await desktop.call('open_browser_page', { url: 'https://example.com' });
  check('...and calling one anyway is refused before any window is asked', !fromClient.ok && /browser grant/.test(fromClient.text) && calls.length === n, fromClient.text);
  const term = rawLink(undefined);
  const fromTerminal = await term.call('browser.open', { url: 'https://example.com' }).catch((e) => e);
  check('the user\'s terminal has no browser of an agent', fromTerminal instanceof Error && /browser grant/.test(fromTerminal.message) && calls.length === n, String(fromTerminal && fromTerminal.message));
  term.close();

  // The setting, as the window tells the hub.
  w.settings['faustian.browser.agents'] = false;
  w.remote.chatsChanged();
  await settle();
  const offAgent = mcpClient({ FAUSTIAN_CHAT_TOKEN: recep.chatToken });
  clients.push(offAgent);
  check('with faustian.browser.agents off, an agent is not shown the browser tools', !(await offAgent.tools()).some((t) => BROWSER_TOOLS.includes(t)));
  for (const c of clients) { c.close(); }
}

(async () => {
  await units();
  await live();
  const { passed, failed } = counts();
  console.log(`\nagent browser: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
