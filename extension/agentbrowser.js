// An agent's own web pages in its chat's preview (the tools are in link/browser.js). The window's
// side: it checks faustian.browser.agents and that a page is the calling agent's own and still under
// its control, keeps the agent's cards with the chat's other browser cards (previewbrowser.js), and
// hands each step to the editor's browser through the preview page (build/frame/faustian-browser.js),
// which reuses the editor's own agent browser: the integrated browser's agent sessions and its
// Playwright service.
//
// Safety by default:
// - an agent's pages use an agent session of their own for its chat (in memory only), never the
//   user's browser session, so the user's sign-ins and cookies are never visible to the agent;
// - only http and https addresses (localhost included);
// - the card says the agent is using it, and the user can stop the agent's control: the page then
//   stays as a card, and the agent can neither read nor use it any more;
// - an agent reaches only its own cards: never the user's, never another chat's.
const web = require('./previewbrowser');

const TYPES = ['url', 'back', 'forward', 'reload'];
const MODES = ['outline', 'text'];
const BUTTONS = ['left', 'right', 'middle'];
/** The longest outline or text an agent gets back; the rest is cut with a note. */
const MAX_TEXT = 80000;

/**
 * The agent session of a chat's pages, as the editor's browser knows it: the pages' owner and the
 * only audience that can see them (VS Code keeps one in-memory session for each).
 */
const sessionOf = (chatId) => `faustian-chat-${String(chatId || '').replace(/[^A-Za-z0-9_.-]/g, '').slice(0, 80)}`;

/** The address an agent may open, normalized; null for anything but http(s). */
function agentAddress(url) {
  if (!web.isWebAddress(url)) { return null; }
  try { return new URL(url).href; } catch { return null; }
}

/** Text cut to what an agent gets back. */
const cut = (s) => {
  const text = String(s || '');
  return text.length > MAX_TEXT ? `${text.slice(0, MAX_TEXT)}\n… (cut: ${text.length - MAX_TEXT} more characters)` : text;
};

/** The element a click or typing is for: its ref from the outline, or a selector. */
const target = (args) => (args.ref ? `aria-ref=${args.ref}` : args.selector || '');

/**
 * What is wrong with an agent's call before anything is done, or ''.
 * @param {string} op the Link operation (browser.open, browser.click…)
 * @param {object} args its arguments, already checked against the ops table's types
 */
function problem(op, args) {
  if (op === 'browser.open') { return agentAddress(args.url) ? '' : 'Only http and https addresses can be opened (localhost works).'; }
  if (op === 'browser.navigate') {
    const type = args.type || 'url';
    if (!TYPES.includes(type)) { return 'type must be url, back, forward or reload.'; }
    if (type === 'url' && !agentAddress(args.url)) { return 'type url needs an http or https address in url.'; }
  }
  if (op === 'browser.read' && args.mode && !MODES.includes(args.mode)) { return 'mode must be outline or text.'; }
  if (op === 'browser.click') {
    if (!target(args)) { return 'click_element needs a ref (from read_page) or a selector.'; }
    if (args.button && !BUTTONS.includes(args.button)) { return 'button must be left, right or middle.'; }
  }
  if (op === 'browser.type' && !args.text && !args.key) { return 'type_in_page needs text or key.'; }
  return '';
}

/**
 * The step the editor's browser takes for an agent's call: `{op, url?, args?}`, as the frame script
 * checks it (only plain values, of the sizes it allows).
 */
function stepOf(op, args) {
  switch (op) {
    case 'browser.navigate': {
      const type = args.type || 'url';
      return type === 'url' ? { op: 'go', url: agentAddress(args.url) } : { op: type };
    }
    case 'browser.read': return { op: args.mode === 'text' ? 'text' : 'read' };
    case 'browser.screenshot': return { op: 'shot', args: { fullPage: !!args.fullPage } };
    case 'browser.click': return { op: 'click', args: { selector: target(args), button: args.button || 'left', dbl: !!args.dblClick } };
    case 'browser.type': {
      const sel = target(args);
      return { op: 'type', args: { ...(sel ? { selector: sel } : {}), ...(args.key ? { key: String(args.key) } : { text: String(args.text) }), submit: !!args.submit } };
    }
    case 'browser.close': return { op: 'close' };
    default: return null;
  }
}

/**
 * @param {{
 *   cards: import('./previewbrowser').BrowserCards,
 *   enabled: () => boolean,
 *   bridge: () => Promise<string>,
 *   relay: (step: object, timeout?: number) => Promise<{ok: boolean, data?: any, error?: string}>,
 *   shown: (chat: {id: string}, key: string) => void,
 *   changed: (chat: {id: string}) => void,
 *   log?: (...a: any[]) => void,
 * }} host
 *   `bridge` makes sure the preview page and the editor's browser are there ('' or why not); `relay`
 *   hands a step to the editor's browser; `shown` shows a card the agent opened when its chat is in
 *   front; `changed` redraws the chat's cards.
 */
function create(host) {
  const log = host.log || (() => {});

  /** One of the chat's own agent cards, or why the agent cannot use it. */
  function own(chat, id) {
    const card = host.cards.list(chat).find((c) => c.id === id);
    if (!card || !card.agent) { return { error: `No page ${String(id).slice(0, 64)} of yours in your chat's preview. Open one with open_browser_page, or see list_browser_pages.` }; }
    if (card.stopped) { return { error: 'The user stopped your control of this page: you can no longer read or use it. Open a new page if you still need one.' }; }
    return { card };
  }

  /** What the editor's browser answered, with the card's address and title kept. */
  function settle(chat, card, answer) {
    const d = answer.data || {};
    if (card && (d.url || d.title)) { host.cards.update(chat.id, card.id, d.url, d.title); host.changed(chat); }
    return d;
  }

  async function step(chat, card, s, timeout) {
    const why = await host.bridge();
    if (why) { return { ok: false, error: why }; }
    return host.relay({ ...s, id: card.id, session: sessionOf(chat.id), ...(card.stopped ? { released: true } : {}) }, timeout);
  }

  async function open(chat, args) {
    const url = agentAddress(args.url);
    const cards = host.cards.list(chat);
    const same = !args.newPage && cards.find((c) => c.agent && !c.stopped && c.url === url);
    const key = same ? web.keyOf(same.id) : host.cards.add(chat, url, undefined, { agent: true, fresh: true });
    if (!key) { return { ok: false, error: `Your chat's preview has ${web.MAX_CARDS} pages already. Close one of yours with close_browser_page (or ask the user to close a card).` }; }
    const card = host.cards.find(chat.id, web.idOf(key));
    host.changed(chat);
    const answer = await step(chat, card, { op: 'open', url }, 60000);
    if (!answer.ok) {
      if (!same) { host.cards.remove(chat.id, card.id); host.changed(chat); }
      return answer;
    }
    const d = settle(chat, card, answer);
    host.shown(chat, key);
    log('agent page opened', { chat: chat.id, page: card.id, host: (() => { try { return new URL(url).host; } catch { return ''; } })() });
    return { ok: true, data: { page: card.id, url: d.url || url, title: d.title || '', outline: cut(d.summary), note: 'The page shows in your chat\'s preview, marked as yours; the user can stop your control.' } };
  }

  /**
   * An agent's call.
   * @param {{id: string, sessionId?: string}} chat the calling agent's chat
   * @param {string} op
   * @param {object} args
   */
  async function run(chat, op, args) {
    if (!host.enabled()) { return { ok: false, error: 'The user turned off agents\' use of the browser (faustian.browser.agents).' }; }
    const no = problem(op, args || {});
    if (no) { return { ok: false, error: no }; }
    if (op === 'browser.open') { return open(chat, args); }
    if (op === 'browser.list') {
      return { ok: true, data: { pages: host.cards.list(chat).filter((c) => c.agent).map((c) => ({ page: c.id, url: c.url, title: c.title, controlled: !c.stopped })) } };
    }
    const s = stepOf(op, args);
    if (!s) { return { ok: false, error: `not built yet: ${op}` }; }
    const mine = own(chat, args.page);
    if (mine.error) { return { ok: false, error: mine.error }; }
    const { card } = mine;
    const answer = await step(chat, card, s, op === 'browser.read' || op === 'browser.screenshot' ? 30000 : 60000);
    if (!answer.ok) { return answer; }
    if (op === 'browser.close') {
      host.cards.remove(chat.id, card.id);
      host.changed(chat);
      return { ok: true, data: { page: card.id, closed: true } };
    }
    const d = settle(chat, card, answer);
    const base = { page: card.id, url: d.url || card.url, title: d.title || card.title };
    if (op === 'browser.screenshot') { return { ok: true, data: { ...base, image: { mimeType: 'image/jpeg', data: String(d.data || '') } } }; }
    if (op === 'browser.read' && s.op === 'text') { return { ok: true, data: { ...base, text: cut(d.text) } }; }
    return { ok: true, data: { ...base, outline: cut(d.summary) } };
  }

  /**
   * The user stopped the agent's control of a card: the card stays, the agent loses the page (the
   * editor's browser no longer lets the agent's session see it).
   */
  async function stop(chat, id) {
    const card = host.cards.find(chat.id, id);
    if (!card || !card.agent || card.stopped) { return false; }
    host.cards.stop(chat.id, id);
    host.changed(chat);
    const why = await host.bridge();
    if (!why) {
      const answer = await host.relay({ op: 'release', id, session: sessionOf(chat.id) }, 10000);
      if (!answer.ok) { log('agent page release failed', { error: String(answer.error || '').slice(0, 200) }); }
    }
    log('agent page taken back', { chat: chat.id, page: id });
    return true;
  }

  return { run, stop };
}

module.exports = { create, problem, stepOf, sessionOf, agentAddress, target, MAX_TEXT };
