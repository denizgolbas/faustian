// Messages written while the computer could not be reached: they wait here, show in their chat as
// "waiting" with Undo, and go out in order once the connection is back (10-telefon, 10g). They are
// kept on the phone too (setOutboxStore: a file of the app's own, chat/outboxfile.ts), so a message
// written before the app was closed still goes. Each has an id of its own, sent with it (`cid`):
// the computer takes a message once however often it comes (a reply lost with its connection).
import { useEffect, useSyncExternalStore } from 'react';
import { newCid, type ChatSummary } from '../link/connection';
import { useLink } from '../state';

/** A message waiting; `session` is the agent's session id, to find its chat again under a new key. `id` goes as its `cid`. */
export interface Waiting { id: string; fp: string; chat: string; text: string; at: number; session?: string }

/** Where the waiting messages are kept between runs of the app. */
export interface OutboxStore { read(): Promise<string | null>; write(text: string): Promise<void> }

/** Messages kept longer than this are not sent any more: what was meant then may be wrong now. */
export const KEEP_FOR = 7 * 24 * 3600 * 1000;

let list: Waiting[] = [];
const listeners = new Set<() => void>();
let store: OutboxStore | null = null;
let writing: Promise<void> = Promise.resolve();
const changed = () => {
  for (const fn of listeners) { fn(); }
  const s = store;
  // Written in turn, each time the whole list as it is then.
  if (s) { const text = JSON.stringify(list); writing = writing.then(() => s.write(text)).catch(() => {}); }
};

/** What a store gave back, as waiting messages (anything damaged or too old left out). */
function parse(text: string | null): Waiting[] {
  try {
    const data = JSON.parse(text || '[]');
    const old = Date.now() - KEEP_FOR;
    return (Array.isArray(data) ? data : []).filter((w) => w && typeof w.id === 'string' && typeof w.fp === 'string' && typeof w.chat === 'string' && typeof w.text === 'string' && Number(w.at) > old)
      .map((w) => ({ id: w.id, fp: w.fp, chat: w.chat, text: w.text, at: Number(w.at), ...(typeof w.session === 'string' && w.session ? { session: w.session } : {}) }));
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
  /** `id`: the message's own id, when it was already sent with one (it went out, its answer did not come). */
  add(fp: string, chat: string, text: string, session = '', id = newCid()): Waiting {
    const w: Waiting = { id, fp, chat, text, at: Date.now(), ...(session ? { session } : {}) };
    list = [...list.filter((x) => x.id !== id), w];
    changed();
    return w;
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

type Poster = { request(m: { t: string; [k: string]: unknown }, timeout?: number): Promise<{ ok: boolean }> };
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
      const to = chatNow(w, chats);
      const r = to ? await conn.request({ t: 'post', cid: w.id, chat: to, msg: { type: 'send', text: w.text } }, 15000) : { ok: false };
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
