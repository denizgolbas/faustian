// The app's state: the paired computers (kept in the Keychain / Keystore), the connection to the
// one being looked at, its chats, and the updates of a followed chat. One connection at a time, as
// on the phone page; switching computers closes the old one.
import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from 'react';
import { AppState, Platform } from 'react-native';
import Constants from 'expo-constants';
import * as Network from 'expo-network';
import { Connection, type ChatSummary, type ClientInfo, type Computer, type Status } from './link/connection';
import { setupNative } from './link/native';
import * as store from './store/computers';

export const CLIENT: ClientInfo = {
  kind: 'app',
  os: Platform.OS === 'ios' ? 'ios' : Platform.OS === 'android' ? 'android' : 'other',
  version: String(Constants.expoConfig?.version || ''),
};

/** The name the computer shows for this phone when it asks to approve it. */
export function deviceName(): string {
  const generic = Platform.OS === 'ios' ? 'iPhone' : 'Android';
  return String(Constants.deviceName || generic).slice(0, 60);
}

type UpdateListener = (msg: any) => void;

interface LinkState {
  loaded: boolean;
  computers: Computer[];
  current: Computer | null;
  status: Status;
  via: 'wifi' | 'tunnel' | undefined;
  chats: ChatSummary[];
  connection: Connection | null;
  select(fp: string): void;
  addPaired(computer: Computer, connection: Connection): Promise<void>;
  forget(fp: string): Promise<void>;
  retry(): void;
  /** Hears a followed chat's updates; returns the function that stops hearing them. */
  onUpdate(chat: string, fn: UpdateListener): () => void;
  /**
   * Follows a chat for one screen: the computer sends it whole, then its changes. Several screens
   * may follow the same chat (Şimdi's waiting card and the chat itself); it is unfollowed when the
   * last one lets go. Returns the function that lets go.
   */
  follow(chat: string): () => void;
}

const Ctx = createContext<LinkState | null>(null);

export function LinkProvider({ children }: { children: ReactNode }) {
  const [loaded, setLoaded] = useState(false);
  const [saved, setSaved] = useState<store.Saved>({ computers: [], current: null });
  const [status, setStatus] = useState<Status>('offline');
  const [via, setVia] = useState<'wifi' | 'tunnel' | undefined>(undefined);
  const [chats, setChats] = useState<ChatSummary[]>([]);
  const [connection, setConnection] = useState<Connection | null>(null);
  const listeners = useRef(new Map<string, Set<UpdateListener>>());
  /** Grows when the computer started this phone's session anew: what was followed is followed again. */
  const [epoch, setEpoch] = useState(0);
  const savedRef = useRef(saved);

  const persist = useCallback(async (next: store.Saved) => {
    setSaved(next);
    savedRef.current = next;
    await store.save(next);
  }, []);

  const handlersFor = useCallback((fp: string) => {
    let readyBefore = false;
    return {
      status: (s: Status, v?: 'wifi' | 'tunnel') => { setStatus(s); setVia(v); },
      // A session carried on still has its chats followed; a new one (the computer restarted, or the
      // phone was away too long) follows nothing, and the screens ask again.
      ready: (r: { resumed: boolean }) => { if (readyBefore && !r.resumed) { setEpoch((e) => e + 1); } readyBefore = true; },
      chats: (list: ChatSummary[]) => setChats(list),
      update: (chat: string, msg: any) => { for (const fn of listeners.current.get(chat) || []) { fn(msg); } },
      changed: (c: Computer) => {
        const cur = savedRef.current;
        if (!cur.computers.some((x) => x.fp === fp)) { return; }
        persist({ ...cur, computers: cur.computers.map((x) => (x.fp === fp ? c : x)) });
      },
    };
  }, [persist]);

  useEffect(() => {
    const native = setupNative();
    if (__DEV__) { console.log(`crypto: ${native.crypto}`); }
    store.load().then((s) => { setSaved(s); savedRef.current = s; setLoaded(true); });
  }, []);

  // The connection follows the computer being looked at.
  const currentFp = saved.current;
  const adopted = useRef<Connection | null>(null);
  useEffect(() => {
    if (!loaded) { return; }
    const computer = savedRef.current.computers.find((c) => c.fp === currentFp);
    if (!computer) { setConnection(null); setChats([]); setStatus('offline'); return; }
    // A connection made by pairing is already up: it is used as it is.
    let conn = adopted.current && adopted.current.computer.fp === currentFp ? adopted.current : null;
    adopted.current = null;
    if (conn) {
      conn.handlers = handlersFor(computer.fp);
      setStatus(conn.status); setVia(conn.via); setChats(conn.chats);
    } else {
      conn = new Connection(computer, CLIENT, handlersFor(computer.fp));
      setChats([]);
      conn.connect();
    }
    setConnection(conn);
    const c = conn;
    return () => { c.close(); };
  }, [loaded, currentFp, handlersFor]);

  // Back in the foreground: a connection that died while the app slept is noticed and made again.
  useEffect(() => {
    const sub = AppState.addEventListener('change', (s) => { if (s === 'active') { connection?.wake(); } });
    return () => sub.remove();
  }, [connection]);

  // Wi-Fi to mobile data, a new Wi-Fi, the network back: a new connection at once, over whichever
  // of the computer's addresses answers now (connection.ts netChanged), with no wait.
  useEffect(() => {
    if (!connection) { return; }
    const sub = Network.addNetworkStateListener((s) => connection.netChanged(s.isConnected !== false));
    return () => sub.remove();
  }, [connection]);

  const select = useCallback((fp: string) => {
    if (fp !== savedRef.current.current) { persist({ ...savedRef.current, current: fp }); }
  }, [persist]);
  const addPaired = useCallback(async (computer: Computer, conn: Connection) => {
    adopted.current = conn;
    const others = savedRef.current.computers.filter((c) => c.fp !== computer.fp);
    // The connection already got the computer's name and addresses: keep its copy.
    await persist({ computers: [...others, conn.computer], current: computer.fp });
  }, [persist]);
  const forget = useCallback(async (fp: string) => {
    const cur = savedRef.current;
    const computers = cur.computers.filter((c) => c.fp !== fp);
    await persist({ computers, current: cur.current === fp ? computers[0]?.fp ?? null : cur.current });
  }, [persist]);
  const retry = useCallback(() => { connection?.connect(); }, [connection]);
  const onUpdate = useCallback((chat: string, fn: UpdateListener) => {
    const set = listeners.current.get(chat) || new Set();
    set.add(fn);
    listeners.current.set(chat, set);
    return () => { set.delete(fn); if (!set.size) { listeners.current.delete(chat); } };
  }, []);

  const follows = useRef(new Map<string, number>());
  // A new connection follows nothing yet: the screens ask again. A new session of the same
  // connection (epoch) keeps the counts: each screen lets go and follows again, so they stay right.
  useEffect(() => { follows.current = new Map(); }, [connection]);
  const follow = useCallback((chat: string) => {
    const conn = connection;
    follows.current.set(chat, (follows.current.get(chat) || 0) + 1);
    conn?.request({ t: 'follow', chat });
    let done = false;
    return () => {
      if (done) { return; }
      done = true;
      const n = (follows.current.get(chat) || 1) - 1;
      if (n > 0) { follows.current.set(chat, n); return; }
      follows.current.delete(chat);
      conn?.send({ t: 'unfollow', chat });
    };
  }, [connection, epoch]); // eslint-disable-line react-hooks/exhaustive-deps

  // The React Compiler memoizes this object (Expo's default); a manual useMemo is not needed.
  const value: LinkState = {
    loaded,
    computers: saved.computers,
    current: saved.computers.find((c) => c.fp === saved.current) || null,
    status,
    via,
    chats,
    connection,
    select,
    addPaired,
    forget,
    retry,
    onUpdate,
    follow,
  };

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
}

export function useLink(): LinkState {
  const v = useContext(Ctx);
  if (!v) { throw new Error('useLink outside LinkProvider'); }
  return v;
}
