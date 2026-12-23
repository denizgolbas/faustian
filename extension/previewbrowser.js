// The preview panel's browser cards: each chat keeps its own list of web pages beside it, shown by
// the editor's integrated browser (build/frame/faustian-browser.js lays the page over the card).
// This file keeps the lists, turns what is typed in an address bar into an address, and names the
// screenshots a card puts into the chat. A chat's cards are kept across restarts by its agent
// session, so a reopened chat finds its pages again (their sign-ins live in the browser's session).
const crypto = require('crypto');

/** The cards one chat may have, and how many chats' cards are kept across restarts. */
const MAX_CARDS = 8;
const MAX_KEPT = 40;
const MAX_URL = 4096;
const STORE_KEY = 'faustian.previewBrowsers';
const SEARCH = {
  google: (q) => `https://www.google.com/search?q=${encodeURIComponent(q).replace(/%20/g, '+')}`,
  bing: (q) => `https://www.bing.com/search?q=${encodeURIComponent(q).replace(/%20/g, '+')}`,
  duckduckgo: (q) => `https://duckduckgo.com/?q=${encodeURIComponent(q).replace(/%20/g, '+')}`,
  yahoo: (q) => `https://search.yahoo.com/search?p=${encodeURIComponent(q).replace(/%20/g, '+')}`,
};

/** A card's key in the preview's strip, beside files (paths), `sim:`, `run:` and `dk:` keys. */
const keyOf = (id) => `web:${id}`;
const isKey = (key) => /^web:[A-Za-z0-9-]{8,64}$/.test(String(key || ''));
const idOf = (key) => (isKey(key) ? String(key).slice(4) : null);
/** A new card's id (also its page's id in the editor's browser). */
const newId = () => `fb-${crypto.randomBytes(10).toString('hex')}`;

/** True for an address a card may show. */
function isWebAddress(u) {
  if (typeof u !== 'string' || !u || u.length > MAX_URL) { return false; }
  try { const p = new URL(u); return (p.protocol === 'http:' || p.protocol === 'https:') && !!p.hostname; } catch { return false; }
}

/**
 * What is typed into a card's address bar, as an address: a full address as it is; a host, an IP
 * address or localhost (with a port or a path) gets http:// for this computer and its network,
 * https:// otherwise; anything else is searched for.
 * @param {string} input
 * @param {string} [engine] The editor's search engine setting (workbench.browser.searchEngine).
 * @returns {string|null} null for nothing typed or an address of another kind (file:, javascript:…).
 */
function toAddress(input, engine) {
  const text = String(input || '').trim();
  if (!text) { return null; }
  if (/^[a-z][a-z0-9+.-]*:\/\//i.test(text)) { return isWebAddress(text) ? new URL(text).href : null; }
  if (/^(javascript|data|file|vscode|about|blob|chrome|view-source):/i.test(text)) { return null; }
  if (!/\s/.test(text)) {
    const host = text.split(/[/?#]/)[0];
    const name = host.replace(/:\d{1,5}$/, '');
    const local = /^(localhost|127(\.\d{1,3}){3}|0\.0\.0\.0|\[::1\]|10(\.\d{1,3}){3}|192\.168(\.\d{1,3}){2}|172\.(1[6-9]|2\d|3[01])(\.\d{1,3}){2}|[\w-]+\.local)$/i.test(name);
    const looksLikeHost = local || /^([a-z0-9-]+\.)+[a-z][a-z0-9-]{1,62}$/i.test(name) || /^(\d{1,3}\.){3}\d{1,3}$/.test(name);
    if (looksLikeHost) {
      const url = `${local ? 'http' : 'https'}://${text}`;
      if (isWebAddress(url)) { return new URL(url).href; }
    }
  }
  return (SEARCH[engine] || SEARCH.google)(text);
}

/** A screenshot's file name: the page's title (or host) and the time. */
function shotName(title, url, date = new Date()) {
  let host = '';
  try { host = new URL(url).host; } catch { /* none */ }
  const two = (n) => String(n).padStart(2, '0');
  const stamp = `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}-${two(date.getHours())}${two(date.getMinutes())}${two(date.getSeconds())}`;
  const base = String(title || host || 'page').replace(/[^\p{L}\p{N}._-]+/gu, '-').replace(/^[-.]+|-+$/g, '').slice(0, 50) || 'page';
  return `${base}-${stamp}.png`;
}

/**
 * A card as kept: its id, address and title, cut to size; an agent's card (agentbrowser.js) says so,
 * and whether the user stopped the agent's control of it.
 */
const clean = (c) => ({ id: String(c.id), url: isWebAddress(c.url) ? c.url : '', title: String(c.title || '').slice(0, 200), ...(c.agent ? { agent: true } : {}), ...(c.agent && c.stopped ? { stopped: true } : {}) });

/**
 * The cards of every chat, in memory by the chat's id, and kept across restarts by its agent session.
 * @param {{ get(key: string): any, update(key: string, value: any): any }} [memento] where to keep them
 */
class BrowserCards {
  constructor(memento) {
    this.memento = memento || null;
    /** @type {Map<string, {id: string, url: string, title: string}[]>} */
    this.byChat = new Map();
    /** The agent session of each chat, for keeping its cards. */
    this.sessions = new Map();
  }

  kept() {
    const v = this.memento ? this.memento.get(STORE_KEY) : null;
    return v && typeof v === 'object' && !Array.isArray(v) ? v : {};
  }

  /**
   * A chat's cards. A chat that has none yet gets those kept for its agent session (a chat reopened
   * after a restart).
   * @param {{ id: string, sessionId?: string }} chat
   */
  list(chat) {
    if (!chat || !chat.id) { return []; }
    if (chat.sessionId) { this.sessions.set(chat.id, chat.sessionId); }
    let cards = this.byChat.get(chat.id);
    if ((!cards || !cards.length) && chat.sessionId) {
      const kept = this.kept()[chat.sessionId];
      if (Array.isArray(kept) && kept.length) { cards = kept.filter((c) => c && /^[A-Za-z0-9-]{8,64}$/.test(String(c.id))).map(clean).slice(0, MAX_CARDS); this.byChat.set(chat.id, cards); }
    }
    return cards || [];
  }

  save(chatId) {
    const sessionId = this.sessions.get(chatId);
    if (!this.memento || !sessionId) { return; }
    const all = { ...this.kept() };
    delete all[sessionId];
    const cards = (this.byChat.get(chatId) || []).filter((c) => c.url).map(clean);
    if (cards.length) { all[sessionId] = cards; }
    // The chats used last are kept (an object keeps the order things were put in).
    const keys = Object.keys(all);
    for (const k of keys.slice(0, Math.max(0, keys.length - MAX_KEPT))) { delete all[k]; }
    this.memento.update(STORE_KEY, all);
  }

  /**
   * Adds a card (blank, or with an address); with `url` already shown in a card, that card is used.
   * The user's cards and an agent's (`opts.agent`) are never used for each other.
   * With `opts.fresh`, a new card even when one shows the address.
   * @returns {string|null} The card's key; null when the chat has as many cards as it may.
   */
  add(chat, url, id, opts = {}) {
    const cards = [...this.list(chat)];
    const address = isWebAddress(url) ? url : '';
    const agent = !!opts.agent;
    if (address && !id && !opts.fresh) {
      const same = cards.find((c) => c.url === address && !!c.agent === agent && !c.stopped);
      if (same) { return keyOf(same.id); }
    }
    if (cards.length >= MAX_CARDS) { return null; }
    const card = { id: id && /^[A-Za-z0-9-]{8,64}$/.test(id) ? id : newId(), url: address, title: '', ...(agent ? { agent: true } : {}) };
    cards.push(card);
    this.byChat.set(chat.id, cards);
    this.save(chat.id);
    return keyOf(card.id);
  }

  /** What a card's page reported: its address and title. @returns {boolean} true when it changed. */
  update(chatId, id, url, title) {
    const cards = this.byChat.get(chatId) || [];
    const card = cards.find((c) => c.id === id);
    if (!card) { return false; }
    const next = { url: isWebAddress(url) ? url : card.url, title: String(title || '').slice(0, 200) };
    if (next.url === card.url && next.title === card.title) { return false; }
    Object.assign(card, next);
    this.save(chatId);
    return true;
  }

  remove(chatId, id) {
    const cards = this.byChat.get(chatId) || [];
    if (!cards.some((c) => c.id === id)) { return false; }
    this.byChat.set(chatId, cards.filter((c) => c.id !== id));
    this.save(chatId);
    return true;
  }

  /** The card of a chat with this id. */
  find(chatId, id) { return (this.byChat.get(chatId) || []).find((c) => c.id === id) || null; }

  /** The chat a card belongs to (among the chats whose cards are loaded), or null. */
  chatOf(id) {
    for (const [chatId, cards] of this.byChat) { if (cards.some((c) => c.id === id)) { return chatId; } }
    return null;
  }

  /** The user stopped an agent's control of its card. @returns {boolean} true when it changed. */
  stop(chatId, id) {
    const card = this.find(chatId, id);
    if (!card || !card.agent || card.stopped) { return false; }
    card.stopped = true;
    this.save(chatId);
    return true;
  }
}

module.exports = { BrowserCards, toAddress, isWebAddress, shotName, keyOf, idOf, isKey, newId, MAX_CARDS, MAX_KEPT, STORE_KEY };
