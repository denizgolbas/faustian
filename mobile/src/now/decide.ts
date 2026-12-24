// Answering a permission from Şimdi with a moment to undo it: the answer waits a few seconds
// (its card is gone, a toast says what was done, with Undo), then goes to the computer. Undo
// brings the card back and nothing is sent. An answer from the permission sheet goes at once.
import { useEffect, useSyncExternalStore } from 'react';
import { Alert } from 'react-native';
import * as Haptics from 'expo-haptics';
import { useLink } from '../state';
import { B } from '../b/words';

export interface Pending { chat: string; item: string; option: string; allow: boolean; name: string; at: number }

const UNDO_MS = 4000;
let pending: Pending[] = [];
const timers = new Map<string, ReturnType<typeof setTimeout>>();
const listeners = new Set<() => void>();
const changed = () => { for (const fn of listeners) { fn(); } };
const subscribe = (fn: () => void) => { listeners.add(fn); return () => { listeners.delete(fn); }; };
const get = () => pending;

type Poster = { requestOnce(m: { t: string; [k: string]: unknown }, timeout?: number): Promise<{ ok: boolean; error?: string }> } | null;

/** Sends a permission answer to the computer; says so when it did not get there. */
export function postDecision(conn: Poster, chat: string, item: string, option: string): Promise<boolean> {
  return post(conn, chat, { type: 'decide', item, option });
}

/** Sends a chat a message (an answer, a restart); says so when it did not get there. */
export async function post(conn: Poster, chat: string, msg: Record<string, unknown>): Promise<boolean> {
  const r = conn ? await conn.requestOnce({ t: 'post', chat, msg }, 15000) : null;
  if (!r || !r.ok) {
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Error).catch(() => {});
    Alert.alert(B.now.notSent, r?.error && r.error !== 'timeout' ? r.error : undefined);
    return false;
  }
  return true;
}

/** How many answers wait for their moment to undo (their cards are gone already). */
export function usePendingCount(): number {
  return useSyncExternalStore(subscribe, get, get).length;
}

/** The answers waiting for their moment to undo; and the functions to answer, undo and send now. */
export function useDecisions() {
  const { connection } = useLink();
  const list = useSyncExternalStore(subscribe, get, get);
  const send = (key: string) => {
    const d = pending.find((x) => x.chat === key);
    clearTimeout(timers.get(key));
    timers.delete(key);
    if (!d) { return; }
    pending = pending.filter((x) => x !== d);
    changed();
    postDecision(connection, d.chat, d.item, d.option);
  };
  // Leaving Şimdi sends what waits at once.
  useEffect(() => () => { for (const d of [...pending]) { send(d.chat); } }, []); // eslint-disable-line react-hooks/exhaustive-deps
  return {
    pending: list,
    decide(d: Omit<Pending, 'at'>) {
      Haptics.notificationAsync(d.allow ? Haptics.NotificationFeedbackType.Success : Haptics.NotificationFeedbackType.Warning).catch(() => {});
      pending = [...pending.filter((x) => x.chat !== d.chat), { ...d, at: Date.now() }];
      changed();
      clearTimeout(timers.get(d.chat));
      timers.set(d.chat, setTimeout(() => send(d.chat), UNDO_MS));
    },
    undo(chat: string) {
      clearTimeout(timers.get(chat));
      timers.delete(chat);
      pending = pending.filter((x) => x.chat !== chat);
      Haptics.selectionAsync().catch(() => {});
      changed();
    },
  };
}
