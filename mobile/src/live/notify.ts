// Local notifications, posted by the app itself while it is in the background and its link to the
// computer is still alive (remote push needs a relay: docs/plans/phone-push.md). In the foreground
// nothing pops up: Şimdi and the live strip already show it. A permission's notification carries
// Allow and Deny; both open the app, which sends the answer once the computer is reachable.
import * as Notifications from 'expo-notifications';
import type { NotifyEvent } from './model';
import { L } from './words';

/** The category of a permission's notification (no ":" or "-" in it, as expo-notifications asks). */
export const PERM_CATEGORY = 'faustianPerm';
export const ACTION = { allow: 'allow', deny: 'deny', open: 'open' } as const;

let ready: Promise<void> | null = null;

/** Sets the foreground behaviour and the Allow / Deny category, once. */
export function setupNotifications(): Promise<void> {
  if (ready) { return ready; }
  Notifications.setNotificationHandler({
    handleNotification: async () => ({ shouldShowBanner: false, shouldShowList: true, shouldPlaySound: false, shouldSetBadge: false }),
  });
  ready = Notifications.setNotificationCategoryAsync(PERM_CATEGORY, [
    // Allow asks for the passcode or Face ID when the phone is locked (design B's lock screen).
    { identifier: ACTION.allow, buttonTitle: L.notify.allow, options: { opensAppToForeground: true, isAuthenticationRequired: true, isDestructive: false } },
    { identifier: ACTION.deny, buttonTitle: L.notify.deny, options: { opensAppToForeground: true, isDestructive: true, isAuthenticationRequired: false } },
    { identifier: ACTION.open, buttonTitle: L.notify.open, options: { opensAppToForeground: true, isDestructive: false, isAuthenticationRequired: false } },
  ]).then(() => {}, () => {});
  return ready;
}

/** The data a notification carries back when it is tapped or answered; `fp` is the computer the chat is on. */
export interface NotifyData { chat: string; url: string; fp: string; item?: string; allow?: string; deny?: string }

export async function postNotification(e: NotifyEvent, fp: string): Promise<void> {
  await setupNotifications();
  const data: NotifyData = { chat: e.chat, url: e.url, fp, ...(e.answer || {}) };
  await Notifications.scheduleNotificationAsync({
    // The same id replaces the older notification for this chat and kind.
    identifier: e.id.replace(/\n/g, ':'),
    content: {
      title: e.title,
      body: e.body,
      data: data as unknown as Record<string, unknown>,
      threadIdentifier: e.chat,
      interruptionLevel: e.timeSensitive ? 'timeSensitive' : 'active',
      ...(e.answer ? { categoryIdentifier: PERM_CATEGORY } : {}),
    },
    trigger: null,
  }).catch(() => {});
}

/** May the app post notifications? (Asked once, after the first pairing: app/notify.tsx.) */
export async function allowed(): Promise<boolean> {
  try { return (await Notifications.getPermissionsAsync()).granted; } catch { return false; }
}

/** Takes away the notifications of a chat that no longer waits (answered on the computer, say). */
export async function dismissFor(chat: string): Promise<void> {
  try {
    const shown = await Notifications.getPresentedNotificationsAsync();
    for (const n of shown) {
      const d = n.request.content.data as Partial<NotifyData> | undefined;
      if (d && d.chat === chat && d.item) { await Notifications.dismissNotificationAsync(n.request.identifier); }
    }
  } catch { /* nothing shown */ }
}
