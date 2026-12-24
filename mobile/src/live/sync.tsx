// Keeps the parts outside the app in step with the computer while the app runs: the Live Activity
// (lock screen and Dynamic Island), the waiting and accounts widgets, and the local notifications
// while the app is in the background with its link still alive. It also answers what was chosen
// on a notification (Allow, Deny, or a tap that opens the chat). Drawn once, under the link.
import { useEffect, useRef, useState } from 'react';
import { AppState, Platform, type AppStateStatus } from 'react-native';
import { router, useRootNavigationState } from 'expo-router';
import * as Notifications from 'expo-notifications';
import type { LiveActivity } from 'expo-widgets';
import { confirmOwner } from '../b/faceid';
import { usePrefs } from '../b/prefs';
import { postDecision } from '../now/decide';
import { useInbox } from '../now/inbox';
import { useProjects } from '../projects/data';
import { useLink } from '../state';
import { IS_TR } from '../jobs/words';
import AccountsWidget from './AccountsWidget';
import FaustianLive, { type LiveProps } from './LiveActivity';
import WaitingWidget from './WaitingWidget';
import { accountsProps, liveProps, notifyEvents, sinceOf, urls, waitingProps, waitingTimeline, type NotifySeen } from './model';
import { ACTION, allowed, dismissFor, postNotification, setupNotifications, type NotifyData } from './notify';
import { L } from './words';
import Background from '../../modules/faustian-background';

const IOS = Platform.OS === 'ios';
/** After this long without an update the activity is drawn as not up to date. */
const STALE_MS = 10 * 60000;

function useAppState(): AppStateStatus {
  const [s, setS] = useState<AppStateStatus>((AppState.currentState || 'active') as AppStateStatus);
  useEffect(() => { const sub = AppState.addEventListener('change', setS); return () => sub.remove(); }, []);
  return s;
}

let activity: LiveActivity<LiveProps> | null = null;

/** Starts, updates or ends the one Live Activity. A new one can be started only in the foreground. */
async function syncActivity(props: LiveProps | null, foreground: boolean) {
  try {
    if (!activity) {
      const all = FaustianLive.getInstances();
      activity = all[0] || null;
      for (const extra of all.slice(1)) { extra.end('immediate').catch(() => {}); }
    }
    if (!props) {
      const done = activity;
      activity = null;
      await done?.end('immediate');
      return;
    }
    const stale = new Date(Date.now() + STALE_MS);
    if (activity) {
      await activity.update(props, stale).catch(() => { activity = null; });
    }
    if (!activity && foreground) { activity = FaustianLive.start(props, urls.now, stale); }
  } catch {
    // Live Activities turned off for the app, or not supported: nothing to show.
    activity = null;
  }
}

export function LiveSync() {
  const link = useLink();
  const prefs = usePrefs();
  const app = useAppState();
  const { cards, accounts } = useInbox(true);
  const { projects } = useProjects();
  const online = link.status === 'online';
  const computer = link.current?.name || '';
  const fp = link.current?.fp || '';

  // The Live Activity: kept while the link is alive; without it, the last one goes stale by itself.
  const live = !link.current ? null : online ? liveProps({ chats: link.chats, cards, projects, computer, words: L, tr: IS_TR }) : undefined;
  const liveKey = JSON.stringify(live);
  useEffect(() => {
    if (!IOS || live === undefined) { return; }
    syncActivity(live, app === 'active');
  }, [liveKey, app]); // eslint-disable-line react-hooks/exhaustive-deps

  // The widgets, from what the computer said last (left as they are while it cannot be reached).
  const waitingKey = online ? JSON.stringify([waitingProps(cards, L, 0), cards.map(sinceOf)]) : '';
  useEffect(() => {
    if (!IOS || !waitingKey) { return; }
    try { WaitingWidget.updateTimeline(waitingTimeline(cards, L)); } catch { /* no widget target */ }
  }, [waitingKey]); // eslint-disable-line react-hooks/exhaustive-deps
  const accountsKey = online && accounts.length ? JSON.stringify(accountsProps(accounts, L, IS_TR)) : '';
  useEffect(() => {
    if (!IOS || !accountsKey) { return; }
    try { AccountsWidget.updateSnapshot(JSON.parse(accountsKey)); } catch { /* no widget target */ }
  }, [accountsKey]);

  // Notifications: what changed in the chats, told only while the app is not on screen.
  // The native part asks iOS for its short background time, so the link outlives leaving the screen.
  useEffect(() => { setupNotifications(); Background?.ready(); }, []);
  const seen = useRef<{ fp: string; seen: NotifySeen | null }>({ fp: '', seen: null });
  const notifyKey = online ? JSON.stringify([fp, link.chats.map((c) => [c.key, c.state]), cards.map((c) => (c.kind === 'perm' || c.kind === 'ask') && c.q ? `${c.key}:${c.q.item.id}` : c.key)]) : '';
  useEffect(() => {
    if (!notifyKey) { return; }
    // Another computer: start again, without telling what already waited there.
    if (seen.current.fp !== fp) { seen.current = { fp, seen: null }; }
    const r = notifyEvents(seen.current.seen, link.chats, cards, prefs.notify, computer, L);
    seen.current.seen = r.seen;
    for (const chat of r.answered) { dismissFor(chat); }
    if (!r.events.length || AppState.currentState === 'active') { return; }
    allowed().then((ok) => { if (ok) { for (const e of r.events) { postNotification(e, fp); } } });
  }, [notifyKey]); // eslint-disable-line react-hooks/exhaustive-deps

  // A notification was tapped or answered: open its chat; Allow and Deny are sent once the
  // computer can be reached (Allow asks for Face ID first when the settings say so).
  const response = Notifications.useLastNotificationResponse();
  const nav = useRootNavigationState();
  const handled = useRef('');
  const todo = useRef<{ fp: string; chat: string; item: string; option: string; allow: boolean } | null>(null);
  const latest = useRef({ link, online, fp, prefs });
  useEffect(() => { latest.current = { link, online, fp, prefs }; });
  /** Sends the answer chosen on a notification, when its computer is the one connected and online. */
  const flush = () => {
    const t = todo.current;
    const now = latest.current;
    if (!t) { return; }
    if (t.fp && t.fp !== now.fp) { now.link.select(t.fp); return; }
    if (!now.online || !now.link.connection) { return; }
    todo.current = null;
    const conn = now.link.connection;
    (async () => {
      if (t.allow && (now.prefs.lockEach || now.prefs.lockOpen) && !(await confirmOwner(L.notify.allow))) { return; }
      await postDecision(conn, t.chat, t.item, t.option);
    })();
  };
  useEffect(() => {
    if (!response || !nav?.key) { return; }
    const id = `${response.notification.request.identifier}|${response.notification.date}|${response.actionIdentifier}`;
    if (handled.current === id) { return; }
    handled.current = id;
    Notifications.clearLastNotificationResponse();
    const d = (response.notification.request.content.data || {}) as Partial<NotifyData>;
    if (!d.chat) { return; }
    const a = response.actionIdentifier;
    const option = a === ACTION.allow ? d.allow : a === ACTION.deny ? d.deny : '';
    if (d.item && option) { todo.current = { fp: d.fp || fp, chat: d.chat, item: d.item, option, allow: a === ACTION.allow }; }
    router.push({ pathname: '/chat/[key]', params: { key: d.chat } });
    flush();
  }, [response, nav?.key]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(flush, [fp, online, link.connection]);

  return null;
}
