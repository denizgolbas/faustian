// Messages written while the computer could not be reached: they wait here, show in their chat as
// "waiting" with Undo, and go out in order once the connection is back (10-telefon, 10g). They are
// kept on the phone too (setOutboxStore: a file of the app's own, chat/outboxfile.ts), so a message
// written before the app was closed still goes. Each has an id of its own, sent with it (`cid`):
// the computer takes a message once however often it comes (a reply lost with its connection).
import { useEffect, useSyncExternalStore } from 'react';
import { newCid, type ChatSummary } from '../link/connection';
import { useLink } from '../state';

/**
 * A message waiting; `session` is the agent's session id, to find its chat again under a new key.
 * `id` goes as its `cid`. `sent`: when it first went to the computer (it may have got there). `stale`:
 * sent once so long ago that the computer no longer remembers its id; sending it again could make
 * it twice, so it goes only when the user says so (outbox.resend).
 */
export interface Waiting { id: string; fp: string; chat: string; text: string; at: number; session?: string; sent?: number; stale?: boolean }

/** Where the waiting messages are kept between runs of the app. */
export interface OutboxStore { read(): Promise<string | null>; write(text: string): Promise<void> }

/** Messages kept longer than this are not sent any more: what was meant then may be wrong now. */
export const KEEP_FOR = 7 * 24 * 3600 * 1000;
/** At most this much of the outbox is written to the phone: the newest messages that fit. */
export const STORE_MOST = 512 * 1024;
/** How long a computer remembers a message's id when it does not say (hub.js CIDS_FOR, before it said). */
const CID_FOR_DEFAULT = 10 * 60 * 1000;
/** A message is not sent again on its own this close to the end of that time. */
const CID_MARGIN = 2 * 60 * 1000;

/** The newest of `all` whose JSON fits in `most` characters. */
export function fitting(all: Waiting[], most = STORE_MOST): Waiting[] {
  const out: Waiting[] = [];
  let size = 2;
  for (let i = all.length - 1; i >= 0; i--) {
    size += JSON.stringify(all[i]).length + 1;
    if (size > most) { break; }
    out.unshift(all[i]);
  }
  return out;
}

let list: Waiting[] = [];
const listeners = new Set<() => void>();
let store: OutboxStore | null = null;
let writing: Promise<void> = Promise.resolve();
const changed = () => {
  for (const fn of listeners) { fn(); }
  const s = store;
  // Written in turn, each time the whole list as it is then.
  if (s) { const text = JSON.stringify(fitting(list)); writing = writing.then(() => s.write(text)).catch(() => {}); }
};

/** What a store gave back, as waiting messages (anything damaged or too old left out). */
function parse(text: string | null): Waiting[] {
  try {
    const data = JSON.parse(text || '[]');
    const old = Date.now() - KEEP_FOR;
    return (Array.isArray(data) ? data : []).filter((w) => w && typeof w.id === 'string' && typeof w.fp === 'string' && typeof w.chat === 'string' && typeof w.text === 'string' && Number(w.at) > old)
      .map((w) => ({ id: w.id, fp: w.fp, chat: w.chat, text: w.text, at: Number(w.at), ...(typeof w.session === 'string' && w.session ? { session: w.session } : {}), ...(Number(w.sent) > 0 ? { sent: Number(w.sent) } : {}), ...(w.stale === true ? { stale: true } : {}) }));
  } catch {
    return [];
  }
}

/**
 * Keeps the waiting messages in `s` from now on, and takes back the ones it has (from the app's
 * last run) before those written since. Resolves once they are read.
 */
export async function setOutboxStore(s: OutboxStore | null): Promise<void> {
  store = s;
  if (!s) { return; }
  let kept: Waiting[] = [];
  try { kept = parse(await s.read()); } catch { /* nothing kept */ }
  const ids = new Set(list.map((w) => w.id));
  list = [...kept.filter((w) => !ids.has(w.id)), ...list];
  changed();
}

export const outbox = {
  all: () => list,
  /** `sent`: when it already went with its id `id` (its answer did not come). */
  add(fp: string, chat: string, text: string, session = '', id = newCid(), sent = 0): Waiting {
    const w: Waiting = { id, fp, chat, text, at: Date.now(), ...(session ? { session } : {}), ...(sent ? { sent } : {}) };
    list = [...list.filter((x) => x.id !== id), w];
    changed();
    return w;
  },
  /** Changes what is known of a message (`sent`, `stale`). */
  mark(id: string, change: Partial<Pick<Waiting, 'sent' | 'stale'>>) {
    if (!list.some((w) => w.id === id)) { return; }
    list = list.map((w) => (w.id === id ? { ...w, ...change } : w));
    changed();
  },
  /** The user says a message that may have gone did not: it goes again, as a new message. */
  resend(id: string) {
    list = list.map((w) => (w.id === id ? { id: newCid(), fp: w.fp, chat: w.chat, text: w.text, at: w.at, ...(w.session ? { session: w.session } : {}) } : w));
    changed();
  },
  remove(id: string) {
    const before = list.length;
    list = list.filter((w) => w.id !== id);
    if (list.length !== before) { changed(); }
  },
  subscribe(fn: () => void) { listeners.add(fn); return () => { listeners.delete(fn); }; },
  /** Resolves once what was changed so far is in the store. */
  saved: () => writing,
  /** Only for the tests. */
  clear() { list = []; changed(); },
};

/** The waiting messages, of one chat or of one computer. */
export function useOutbox(filter: { chat?: string; fp?: string }): Waiting[] {
  const all = useSyncExternalStore(outbox.subscribe, outbox.all, outbox.all);
  return all.filter((w) => (!filter.chat || w.chat === filter.chat) && (!filter.fp || w.fp === filter.fp));
}

type Poster = { request(m: { t: string; [k: string]: unknown }, timeout?: number): Promise<{ ok: boolean; error?: string }>; cidFor?: number };
/** How long a message is waited for: longer than the computer waits for its window (hub.js ask). */
export const POST_TIMEOUT = 25000;
/** The computer's answers that say a message was not taken at all (hub.js REFUSED). */
const REFUSED = new Set(['no such chat', 'not allowed from a phone', 'too many requests', 'gone', 'denied', 'no Faustian window is open', 'no window is open']);
type Listed = Pick<ChatSummary, 'key' | 'id'> & { sessionId?: unknown };
let flushing = false;
let again: { conn: Poster; fp: string; chats: Listed[] } | null = null;

/**
 * The chat a waiting message goes to now. A chat's key is `<window>:<chat>`, and the window's part
 * is new each time the editor window joins the hub again (the computer or Faustian restarted): the
 * same chat is found by its own id, or by its agent's session. The old key while the list does not
 * know better (empty, or the chat still there); null when the chat is gone from a list that has
 * chats.
 */
export function chatNow(w: Pick<Waiting, 'chat' | 'session'>, chats: Listed[]): string | null {
  if (!chats.length || chats.some((c) => c.key === w.chat)) { return w.chat; }
  const id = w.chat.slice(w.chat.indexOf(':') + 1);
  const same = chats.filter((c) => c.id === id);
  const bySession = w.session ? chats.find((c) => c.sessionId === w.session) : undefined;
  if (bySession) { return bySession.key; }
  if (same.length === 1 && (!w.session || !same[0].sessionId)) { return same[0].key; }
  return null;
}

/**
 * Sends a computer's waiting messages, oldest first, one at a time. A chat's messages stay in
 * order: when one does not go, the rest of that chat waits for the next time (other chats go on).
 * One flush runs at a time; one asked for meanwhile (the chats came after the connection) runs
 * when it ends, with what it was given.
 */
export async function flush(conn: Poster, fp: string, chats: Listed[] = []): Promise<void> {
  if (flushing) { again = { conn, fp, chats }; return; }
  flushing = true;
  try {
    const held = new Set<string>();
    for (const w of list.filter((x) => x.fp === fp)) {
      if (held.has(w.chat) || !list.includes(w)) { continue; }
      // One that may have gone, past what the computer remembers of its id: the user decides.
      if (w.stale || (w.sent && Date.now() - w.sent > (conn.cidFor || CID_FOR_DEFAULT) - CID_MARGIN)) {
        if (!w.stale) { outbox.mark(w.id, { stale: true }); }
        held.add(w.chat);
        continue;
      }
      const to = chatNow(w, chats);
      if (to && !w.sent) { outbox.mark(w.id, { sent: Date.now() }); }
      const r = to ? await conn.request({ t: 'post', cid: w.id, chat: to, msg: { type: 'send', text: w.text } }, POST_TIMEOUT) : { ok: false };
      // Refused before anything was done: it did not go, and goes on its own later as before.
      if (!r.ok && REFUSED.has(String(r.error))) { outbox.mark(w.id, { sent: 0 }); }
      if (!r.ok) { held.add(w.chat); continue; }
      outbox.remove(w.id);
    }
  } finally {
    flushing = false;
  }
  const next = again;
  again = null;
  if (next) { await flush(next.conn, next.fp, next.chats); }
}

/** Sends the connected computer's waiting messages once it is online. Mounted once, at the app's root. */
export function OutboxSender() {
  const { connection, status, chats } = useLink();
  const all = useSyncExternalStore(outbox.subscribe, outbox.all, outbox.all);
  const fp = connection?.computer.fp || '';
  const due = status === 'online' ? all.filter((w) => w.fp === fp).length : 0;
  // Tried again when the chats change too: after a restart the window comes back a moment later.
  useEffect(() => {
    if (due && connection) { flush(connection, fp, chats); }
  }, [due, connection, fp, chats]);
  return null;
}
