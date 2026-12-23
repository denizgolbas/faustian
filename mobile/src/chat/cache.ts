// The chats opened in the app, kept in memory while it runs (never stored): opening one again shows
// it at once, and what the computer sends then goes on top of it (model.ts apply keeps the earlier
// items a chat's end does not bring). Only the chats opened last are kept, and when one is read
// back, only its last items. No screen here, so the tests run it in Node.
import type { Chat, Item } from './model';

export const MOST_CHATS = 6;
export const MOST_ITEMS = 400;

const kept = new Map<string, Chat>();

/** A chat's key here: the computer's too, as two computers may give the same key. */
export const cacheKey = (computer: string, chat: string) => `${computer}|${chat}`;

/** Keeps the chat as it is now. Cheap: called on every round of a streaming answer. */
export function keep(key: string, chat: Chat) {
  kept.delete(key);
  kept.set(key, chat);
  while (kept.size > MOST_CHATS) { kept.delete(kept.keys().next().value as string); }
}

/** The chat kept for `key`, with its last MOST_ITEMS items at most; null when none is. */
export function cached(key: string): Chat | null {
  const c = kept.get(key);
  if (!c || !c.meta) { return null; }
  if (c.items.size <= MOST_ITEMS) { return c; }
  const items = new Map<string, Item>();
  for (const id of c.order.slice(-MOST_ITEMS)) { const it = c.items.get(id); if (it) { items.set(id, it); } }
  return { ...c, items };
}

export function forgetCached() { kept.clear(); }
