// Şimdi's live parts: the accounts and their limits, the waiting chats followed for their question,
// and when each computer was last seen.
import { useEffect, useState } from 'react';
import { apply, EMPTY, type Chat } from '../chat/model';
import { accountsOf, type AccountUsage } from '../link/usage';
import { useLink } from '../state';

/** The current computer's accounts, read when connected and once a minute after (as the limits were). */
export function useAccounts(active = true): AccountUsage[] {
  const { connection, status } = useLink();
  // Kept with the connection they came over, so another computer's never show.
  const [got, setGot] = useState<{ from: unknown; list: AccountUsage[] }>({ from: null, list: [] });
  useEffect(() => {
    if (!connection || status !== 'online' || !active) { return; }
    let gone = false;
    const read = async () => {
      const r = await connection.request({ t: 'accounts' }, 15000);
      if (!gone && r.ok) { setGot({ from: connection, list: accountsOf(r.data) }); }
    };
    read();
    const timer = setInterval(read, 60000);
    return () => { gone = true; clearInterval(timer); };
  }, [connection, status, active]);
  return got.from === connection ? got.list : [];
}

/**
 * The given chats, followed while `active` (Şimdi on screen): each comes whole, then its changes,
 * so a waiting card can show the question and answer it.
 */
export function useFollowed(keys: string[], active: boolean): Map<string, Chat> {
  const link = useLink();
  const [chats, setChats] = useState<Map<string, Chat>>(() => new Map());
  const joined = keys.join('\n');
  const { status, onUpdate, follow } = link;
  useEffect(() => {
    if (status !== 'online' || !active || !joined) { return; }
    const stops = joined.split('\n').map((key) => {
      const stop = onUpdate(key, (msg) => setChats((prev) => new Map(prev).set(key, apply(prev.get(key) || EMPTY, msg))));
      const release = follow(key);
      return () => { stop(); release(); };
    });
    return () => { for (const stop of stops) { stop(); } };
  }, [joined, status, active, onUpdate, follow]);
  return chats;
}

/** When each computer was last online, while the app runs: fingerprint -> ms. */
const seen = new Map<string, number>();

/** The current computer's last time online; kept up to date while it is online. */
export function useLastSeen(): number {
  const { current, status } = useLink();
  const fp = current?.fp || '';
  const [, tick] = useState(0);
  useEffect(() => {
    if (!fp || status !== 'online') { return; }
    const mark = () => { seen.set(fp, Date.now()); tick((n) => n + 1); };
    mark();
    const timer = setInterval(mark, 30000);
    return () => { mark(); clearInterval(timer); };
  }, [fp, status]);
  return seen.get(fp) || 0;
}
