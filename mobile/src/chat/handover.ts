// Handing a chat over to another account from the phone: a new chat in the same folder starts from
// the transcript, as the editor's "Hand this chat to another account → With the transcript" does
// (extension.js transcriptOf, handOverTranscript). No screen here, so the tests run it in Node.
import type { Item } from './model';

/** The chat's words, user's and agent's, cut to 14 000 characters as the editor cuts them, and the files changed. */
export function transcriptOf(items: Item[]): string {
  const lines: string[] = [];
  const files = new Set<string>();
  for (const item of items) {
    if (item.kind === 'user' && !item.label) { lines.push(`USER: ${String(item.text || '').slice(0, 2000)}`); }
    else if (item.kind === 'agent') { lines.push(`AGENT: ${String(item.text || '').slice(0, 2000)}`); }
    else if (item.kind === 'tool' && item.toolKind === 'edit') { for (const d of Array.isArray(item.diffs) ? item.diffs : []) { if (d && d.path) { files.add(String(d.path)); } } }
  }
  let text = lines.join('\n\n');
  const limit = 14000;
  if (text.length > limit) { text = `${text.slice(0, 3000)}\n\n[…]\n\n${text.slice(-(limit - 3000))}`; }
  return text + (files.size ? `\n\nFILES CHANGED:\n${[...files].map((f) => `- ${f}`).join('\n')}` : '');
}

export interface HandoverAccount { id: string; tool: string; toolName: string; label: string; color: string; signedIn: boolean; usage: { percent: number }[] }

/** The accounts a chat may go to: signed in, not full, not the chat's own. */
export const handoverTargets = <A extends HandoverAccount>(list: A[], own: string | undefined): A[] =>
  list.filter((a) => a.id !== own && a.signedIn && !a.usage.some((w) => w.percent >= 100));
