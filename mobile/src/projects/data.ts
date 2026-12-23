// The projects of the computer being looked at, kept while the app runs: read with the hub's
// projects operations (`{ t: 'op' }`, extension/remote/projects.js PHONE_OPS), and read again when
// the hub says a project changed. One store per connection, shared by every project screen.
import { useEffect, useState, useSyncExternalStore } from 'react';
import type { ChatSummary, Connection, Reply } from '../link/connection';
import { useLink } from '../state';
import { indexProject, projectOf, type Indexed } from './model';

export interface Account { id: string; tool: string; toolName: string; label: string; color: string; group: string; used: number }

/** The accounts as the computer answers `accounts`, with the fullest limit as `used`. */
export function accountsFrom(data: unknown): Account[] {
  if (!Array.isArray(data)) { return []; }
  return data.filter((a) => a && typeof a.id === 'string' && a.id).slice(0, 30).map((a) => ({
    id: a.id, tool: String(a.tool || ''), toolName: String(a.toolName || a.tool || ''), label: String(a.label || ''), color: String(a.color || ''), group: String(a.group || ''),
    used: Math.max(0, ...(Array.isArray(a.usage) ? a.usage : []).map((w: any) => Number(w && w.percent) || 0)),
  }));
}

export type LoadState = 'loading' | 'ok' | 'failed' | 'unsupported' | 'offline';

interface Snapshot { projects: Indexed[]; accounts: Account[]; state: LoadState }

class Store {
  snap: Snapshot = { projects: [], accounts: [], state: 'loading' };
  private listeners = new Set<() => void>();
  private timers = new Map<string, ReturnType<typeof setTimeout>>();
  private stop: (() => void) | null = null;
  private loading = false;

  constructor(private conn: Connection) {}

  subscribe = (fn: () => void) => {
    this.listeners.add(fn);
    if (!this.stop) { this.stop = this.conn.on('projectChanged', (m) => this.changed(String(m.id || ''), !!m.gone)); }
    return () => {
      this.listeners.delete(fn);
      if (!this.listeners.size && this.stop) { this.stop(); this.stop = null; }
    };
  };

  get = () => this.snap;

  private set(next: Partial<Snapshot>) { this.snap = { ...this.snap, ...next }; for (const fn of this.listeners) { fn(); } }

  op(name: string, args: Record<string, unknown> = {}, timeout = 60000): Promise<Reply> {
    return this.conn.request({ t: 'op', name, args }, timeout);
  }

  async load() {
    if (this.loading) { return; }
    if (this.conn.status !== 'online') { if (!this.snap.projects.length) { this.set({ state: 'offline' }); } return; }
    if (!this.conn.features.includes('projects')) { this.set({ state: 'unsupported' }); return; }
    this.loading = true;
    try {
      const [list, acc] = await Promise.all([this.op('project.list', {}, 20000), this.conn.request({ t: 'accounts' }, 15000)]);
      if (list.ok && Array.isArray(list.data)) {
        const projects = list.data.map(projectOf).filter((p: unknown): p is NonNullable<ReturnType<typeof projectOf>> => !!p).map(indexProject);
        this.set({ projects, accounts: acc.ok ? accountsFrom(acc.data) : this.snap.accounts, state: 'ok' });
      } else if (!this.snap.projects.length) {
        this.set({ state: 'failed' });
      }
    } finally { this.loading = false; }
  }

  /** A project changed on the computer: read again a moment later (changes come in bursts). */
  private changed(id: string, gone: boolean) {
    if (!id) { return; }
    if (gone) { this.set({ projects: this.snap.projects.filter((p) => p.id !== id) }); return; }
    clearTimeout(this.timers.get(id));
    this.timers.set(id, setTimeout(async () => {
      this.timers.delete(id);
      const r = await this.op('project.snapshot', { project: id }, 20000);
      const p = r.ok ? projectOf(r.data) : null;
      if (!p) { return; }
      const P = indexProject(p);
      const has = this.snap.projects.some((x) => x.id === id);
      this.set({ projects: has ? this.snap.projects.map((x) => (x.id === id ? P : x)) : [...this.snap.projects, P] });
    }, 250));
  }
}

const stores = new WeakMap<Connection, Store>();
function storeOf(conn: Connection): Store {
  let s = stores.get(conn);
  if (!s) { s = new Store(conn); stores.set(conn, s); }
  return s;
}

const EMPTY: Snapshot = { projects: [], accounts: [], state: 'offline' };
const none = () => () => {};

/**
 * The projects of the computer being looked at. `op` runs a hub operation; the change it makes
 * comes back by itself (`projectChanged`).
 */
export function useProjects() {
  const { connection, status, chats } = useLink();
  const store = connection ? storeOf(connection) : null;
  const snap = useSyncExternalStore(store ? store.subscribe : none, store ? store.get : () => EMPTY);
  useEffect(() => { if (store && status === 'online') { store.load(); } }, [store, status]);
  return {
    ...snap,
    state: !connection ? 'offline' as LoadState : snap.state === 'ok' || status === 'online' ? snap.state : snap.projects.length ? 'ok' as LoadState : 'offline' as LoadState,
    status,
    chats,
    connection,
    op: (name: string, args: Record<string, unknown> = {}) => (store ? store.op(name, args) : Promise.resolve({ ok: false, error: 'offline' } as Reply)),
    refresh: () => store?.load(),
  };
}

/** One project by its id, from the store. */
export function useProject(id: string | undefined) {
  const all = useProjects();
  return { ...all, P: all.projects.find((p) => p.id === id) || null };
}

/** The open chat on the computer that an item's chat is (its session id), or null. */
export const chatOf = (chats: ChatSummary[], sessionId: string | undefined) => (sessionId ? chats.find((c) => c.sessionId === sessionId) || null : null);

/** "Opus · High": the chat's model and effort, as its options name them now. */
export function modelOf(chat: ChatSummary | null): string {
  const opts = chat && Array.isArray(chat.options) ? (chat.options as any[]) : [];
  const pick = (cat: string) => { const o = opts.find((x) => x && (x.category === cat || x.id === cat)); return o ? String(o.currentName || o.current || '') : ''; };
  return [pick('model'), pick('thought_level')].filter(Boolean).join(' · ');
}

/** A value read once from the computer (an item's log, its diff), read again when `key` changes. */
export function useRead<T>(read: (() => Promise<Reply>) | null, key: string, pick: (data: any) => T): { data: T | null; failed: string } {
  const [got, setGot] = useState<{ key: string; data: T | null; failed: string }>({ key: '', data: null, failed: '' });
  useEffect(() => {
    if (!read) { return; }
    let gone = false;
    read().then((r) => { if (!gone) { setGot({ key, data: r.ok ? pick(r.data) : null, failed: r.ok ? '' : String(r.error || 'failed') }); } });
    return () => { gone = true; };
    // `read` and `pick` are made anew each time; the key says when to read again.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, !!read]);
  return got.key === key ? got : { data: got.data, failed: '' };
}

/** How an item's agent is drawn: its name, its account's colour and its tool, from the open chat or the account. */
export function agentLook(c: { sessionId: string; nickname: string; account: string } | null, chats: ChatSummary[], accounts: Account[]): { name: string; color: string; tool: string; chat: ChatSummary | null; account: Account | null } {
  const chat = c ? chatOf(chats, c.sessionId) : null;
  const account = c ? accounts.find((a) => a.id === c.account) || null : null;
  return {
    name: c?.nickname || chat?.nickname || '?',
    color: String(chat?.color || account?.color || ''),
    tool: String(chat?.tool || account?.tool || ''),
    chat,
    account,
  };
}

/** "Claude Kişisel": an account's tool and label, as the accounts list names it. */
export const accountName = (a: Account | null, chat: ChatSummary | null) => [a?.toolName || chat?.toolName || '', a?.label || chat?.accountLabel || ''].filter(Boolean).join(' ');

/** The time now, for "12 dk önce", moved on once a minute. */
export function useNow(): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 60000); return () => clearInterval(t); }, []);
  return now;
}
