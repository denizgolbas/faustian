// The accounts on a computer and their limits, as the editor's accounts panel shows them
// (extension/usage.js reads them; remote/client.js answers `accounts` with usage.js shownStatus).
// No screen here, so the tests can run it in Node.

export interface UsageWindow {
  /** `win5h`, `winWeek`, `winWeekOpus`, `winWeekSonnet`: the app's words name them. */
  name: string;
  /** The model or surface the limit applies to, when it is not the account's overall limit. */
  group?: string;
  percent: number;
  /** When the window starts again, ms since 1970; 0 when the tool does not say. */
  resetsAt: number;
}

export interface AccountUsage {
  id: string;
  tool: string;
  toolName: string;
  label: string;
  color: string;
  signedIn: boolean;
  plan: string;
  /** Why there is no fresh reading (usage.js notes: `usageLimited`, `signInExpired`, ...); '' when there is. */
  note: string;
  updatedAt: number;
  usage: UsageWindow[];
}

const str = (v: unknown, max = 80) => (typeof v === 'string' ? v.slice(0, max) : '');
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);

/**
 * The computer's answer to `accounts`, checked. A computer whose Faustian is older sends accounts
 * without their limits: those are left out, so nothing is shown rather than empty bars.
 */
export function accountsOf(data: unknown): AccountUsage[] {
  if (!Array.isArray(data)) { return []; }
  return data
    .filter((a) => a && typeof a === 'object' && Array.isArray(a.usage))
    .slice(0, 30)
    .map((a) => ({
      id: str(a.id), tool: str(a.tool), toolName: str(a.toolName), label: str(a.label), color: str(a.color, 30),
      signedIn: a.signedIn !== false, plan: str(a.plan), note: str(a.note, 40), updatedAt: num(a.updatedAt),
      usage: a.usage.slice(0, 8).filter((w: any) => w && typeof w.name === 'string').map((w: any) => ({
        name: str(w.name, 40), ...(w.group ? { group: str(w.group) } : {}), percent: Math.max(0, num(w.percent)), resetsAt: num(w.resetsAt),
      })),
    }));
}

/** Green, then amber from 60%, red from 80%: the accounts panel's colours (media/side.js). */
export const levelOf = (percent: number): 'ok' | 'warn' | 'bad' => (percent >= 80 ? 'bad' : percent >= 60 ? 'warn' : 'ok');

/** "today 14:30", "tomorrow 09:00" or "Friday 09:00". */
export function resetText(ms: number, words: { today: string; tomorrow: string }, locale: string, now = new Date()): string {
  const d = new Date(ms);
  const time = d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((day(d) - day(now)) / 86400000);
  return `${days === 0 ? words.today : days === 1 ? words.tomorrow : d.toLocaleDateString(locale, { weekday: 'long' })} ${time}`;
}
