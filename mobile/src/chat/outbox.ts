// Messages written while the computer could not be reached: they wait here, show in their chat as
// "waiting" with Undo, and go out in order once the connection is back (10-telefon, 10g). Kept
// only while the app runs; nothing is written to the phone.
import { useEffect, useSyncExternalStore } from 'react';
import { useLink } from '../state';

export interface Waiting { id: string; fp: string; chat: string; text: string; at: number }

let list: Waiting[] = [];
const listeners = new Set<() => void>();
const changed = () => { for (const fn of listeners) { fn(); } };
let next = 1;

export const outbox = {
  all: () => list,
  add(fp: string, chat: string, text: string): Waiting {
    const w = { id: `w${next++}`, fp, chat, text, at: Date.now() };
    list = [...list, w];
    changed();
    return w;
  },
  remove(id: string) {
    const before = list.length;
    list = list.filter((w) => w.id !== id);
    if (list.length !== before) { changed(); }
  },
  subscribe(fn: () => void) { listeners.add(fn); return () => { listeners.delete(fn); }; },
  /** Only for the tests. */
  clear() { list = []; changed(); },
};

/** The waiting messages, of one chat or of one computer. */
export function useOutbox(filter: { chat?: string; fp?: string }): Waiting[] {
  const all = useSyncExternalStore(outbox.subscribe, outbox.all, outbox.all);
  return all.filter((w) => (!filter.chat || w.chat === filter.chat) && (!filter.fp || w.fp === filter.fp));
}

type Poster = { request(m: { t: string; [k: string]: unknown }, timeout?: number): Promise<{ ok: boolean }> };
let flushing = false;

/**
 * Sends a computer's waiting messages, oldest first, one at a time; stops at the first that does
 * not go (it stays for the next time). One flush runs at a time.
 */
export async function flush(conn: Poster, fp: string): Promise<void> {
  if (flushing) { return; }
  flushing = true;
  try {
    for (let w = list.find((x) => x.fp === fp); w; w = list.find((x) => x.fp === fp)) {
      const r = await conn.request({ t: 'post', chat: w.chat, msg: { type: 'send', text: w.text } }, 15000);
      if (!r.ok) { return; }
      outbox.remove(w.id);
    }
  } finally {
    flushing = false;
  }
}

/** Sends the connected computer's waiting messages once it is online. Mounted once, at the app's root. */
export function OutboxSender() {
  const { connection, status } = useLink();
  const all = useSyncExternalStore(outbox.subscribe, outbox.all, outbox.all);
  const fp = connection?.computer.fp || '';
  const due = status === 'online' ? all.filter((w) => w.fp === fp).length : 0;
  useEffect(() => {
    if (due && connection) { flush(connection, fp); }
  }, [due, connection, fp]);
  return null;
}
