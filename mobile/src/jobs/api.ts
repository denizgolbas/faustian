// What the jobs, accounts and history screens ask the computer, and keep fresh while they are seen:
// `job` (jobs/service.js through remote/hub.js), `accounts` and `history`.
import { useCallback, useEffect, useRef, useState } from 'react';
import { useFocusEffect } from 'expo-router';
import type { Connection, Reply } from '../link/connection';
import { useLink } from '../state';
import { accountsFrom, historyFrom, jobsFrom, runsFrom, type Account, type History, type JobSummary, type RunLine } from './model';

/** A job operation (jobs.list, jobs.get, jobs.run…) as the phone may ask for it. */
export const jobOp = (conn: Connection, op: string, args: Record<string, unknown> = {}, timeout = 15000): Promise<Reply> => conn.request({ t: 'job', op, args }, timeout);

/** An error to show: the computer's words, or none for "offline" and "timeout" (the screen says those). */
export const errorOf = (r: Reply) => (r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : '');
/** An older computer's hub does not know the call. */
export const unknownCall = (r: Reply) => !r.ok && r.error === 'unknown request';

/**
 * Calls `read` when the screen is shown and the computer online, then every `every` ms while it
 * stays shown; gives a function that reads again at once.
 */
export function useFresh(read: (conn: Connection, alive: () => boolean) => Promise<void>, every: number, deps: unknown[] = []) {
  const { connection, status } = useLink();
  const tick = useRef(0);
  const [focused, setFocused] = useState(false);
  useFocusEffect(useCallback(() => { setFocused(true); return () => setFocused(false); }, []));
  const [again, setAgain] = useState(0);
  useEffect(() => {
    if (!connection || status !== 'online' || !focused) { return; }
    const counter = tick;
    const mine = ++counter.current;
    const alive = () => mine === counter.current;
    read(connection, alive);
    const timer = setInterval(() => read(connection, alive), every);
    return () => { clearInterval(timer); counter.current++; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [connection, status, focused, again, every, ...deps]);
  return useCallback(() => setAgain((n) => n + 1), []);
}

/** The computer's accounts with their limits and groups. */
export function useAccounts() {
  const [accounts, setAccounts] = useState<Account[] | null>(null);
  const [error, setError] = useState('');
  const refresh = useFresh(async (conn, alive) => {
    const r = await conn.request({ t: 'accounts' }, 15000);
    if (!alive()) { return; }
    if (r.ok) { setAccounts(accountsFrom(r.data)); setError(''); } else if (!accounts) { setError(errorOf(r)); }
  }, 60000);
  return { accounts, error, refresh };
}

/** How many jobs' next runs are read (jobs.get each): the hub takes 30 requests in 10 seconds from a phone. */
const DETAILS = 8;

/** The jobs, their recent runs and the runs still to come, kept fresh every 30 seconds. */
export function useJobs() {
  const [jobs, setJobs] = useState<JobSummary[] | null>(null);
  const [runs, setRuns] = useState<RunLine[]>([]);
  const [upcoming, setUpcoming] = useState<Map<string, number[]>>(new Map());
  const [old, setOld] = useState(false);
  const [error, setError] = useState('');
  const refresh = useFresh(async (conn, alive) => {
    const [list, history] = await Promise.all([jobOp(conn, 'jobs.list'), jobOp(conn, 'jobs.history', { limit: 120 })]);
    if (!alive()) { return; }
    if (unknownCall(list)) { setOld(true); return; }
    if (!list.ok) { setError(errorOf(list)); return; }
    const got = jobsFrom(list.data);
    setJobs(got);
    setError('');
    if (history.ok) { setRuns(runsFrom(history.data)); }
    const next = new Map<string, number[]>();
    const wanted = got.filter((j) => j.next).slice(0, DETAILS);
    const details = await Promise.all(wanted.map((j) => jobOp(conn, 'jobs.get', { job: j.id })));
    if (!alive()) { return; }
    details.forEach((d, i) => { if (d.ok && d.data && Array.isArray(d.data.nextRuns)) { next.set(wanted[i].id, d.data.nextRuns.filter((t: unknown) => typeof t === 'number')); } });
    setUpcoming(next);
  }, 30000);
  return { jobs, runs, upcoming, old, error, refresh };
}

/** One job: its definition, next runs and runs. */
export function useJob(id: string) {
  const [job, setJob] = useState<any>(null);
  const [runs, setRuns] = useState<RunLine[] | null>(null);
  const [error, setError] = useState('');
  const refresh = useFresh(async (conn, alive) => {
    const [got, history] = await Promise.all([jobOp(conn, 'jobs.get', { job: id }), jobOp(conn, 'jobs.history', { job: id, limit: 30 })]);
    if (!alive()) { return; }
    if (got.ok) { setJob(got.data); setError(''); } else { setError(errorOf(got) || 'offline'); }
    if (history.ok) { setRuns(runsFrom(history.data)); }
  }, 15000, [id]);
  return { job, runs, error, refresh };
}

/** What was spent over the last 1, 7 or 30 days. */
export function useHistory(days: number) {
  const [history, setHistory] = useState<History | null>(null);
  const [old, setOld] = useState(false);
  useFresh(async (conn, alive) => {
    const r = await conn.request({ t: 'history', days }, 15000);
    if (!alive()) { return; }
    if (unknownCall(r)) { setOld(true); return; }
    if (r.ok) { setHistory(historyFrom(r.data)); }
  }, 120000, [days]);
  return { history, old };
}
