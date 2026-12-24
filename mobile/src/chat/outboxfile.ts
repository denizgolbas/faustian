// Where the outbox (outbox.ts) is kept between runs of the app: one file in the app's own
// documents folder, which no other app reads. Only messages not yet sent are in it.
import { File, Paths } from 'expo-file-system';
import type { OutboxStore } from './outbox';

export function outboxFile(): OutboxStore {
  const file = new File(Paths.document, 'outbox.json');
  return {
    read: async () => (file.exists ? file.text() : null),
    write: async (text) => { if (!file.exists) { file.create(); } await file.write(text); },
  };
}
