// Where the outbox (outbox.ts) is kept between runs of the app: one file in the app's own caches
// folder, which no other app reads and which is left out of backups (iCloud, Android's). Only
// messages not yet sent are in it, at most STORE_MOST of them. The system may empty the folder when
// the phone is short of space: then what waited is lost, as before the outbox was kept.
import { File, Paths } from 'expo-file-system';
import type { OutboxStore } from './outbox';

export function outboxFile(): OutboxStore {
  const file = new File(Paths.cache, 'outbox.json');
  return {
    read: async () => (file.exists ? file.text() : null),
    write: async (text) => { if (!file.exists) { file.create(); } await file.write(text); },
  };
}
