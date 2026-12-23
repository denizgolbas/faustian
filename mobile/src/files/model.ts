// What the computer sends for a chat's previews (`previews` and `file`: extension/remote/
// phonefiles.js and files.js), and what the app shows of it. No screen here, so the tests run in Node.

/** A file of the chat's list. */
export interface FileCard {
  path: string;
  name: string;
  /** The folder, with the home folder as `~`. */
  where: string;
  kind: string;
  /** `chat`: the agent touched it or pointed at it. `recent`: a recent picture or document of the folder. */
  source?: string;
}

export function cardsOf(data: unknown): FileCard[] {
  const files = data && typeof data === 'object' && Array.isArray((data as any).files) ? (data as any).files : [];
  return files
    .filter((f: any) => f && typeof f.path === 'string' && f.path)
    .map((f: any) => ({ path: f.path, name: String(f.name || f.path.split('/').pop() || ''), where: String(f.where || ''), kind: String(f.kind || 'text'), source: typeof f.source === 'string' ? f.source : undefined }));
}

export interface Sheet { name: string; rows: string[][]; total?: number }

/** What the viewer draws for a file. */
export type FileView =
  | { kind: 'text'; name: string; lines: string[]; cut?: { shown: number; total: number } }
  | { kind: 'markdown'; name: string; text: string; cut?: { shown: number; total: number } }
  | { kind: 'image'; name: string; uri: string }
  | { kind: 'table'; name: string; sheets: Sheet[] }
  | { kind: 'message'; name: string; why: 'tooBig' | 'binary' | 'pdf' | 'denied' | 'outside' | 'missing' | 'notFile' | 'bad' | 'other' | 'offline'; limit?: number };

const REFUSALS = ['denied', 'outside', 'missing', 'notFile', 'bad'];
/** Pictures the phone's own image view draws; an SVG is text, and is shown as its source. */
const DRAWN = /^image\/(png|jpe?g|gif|webp|bmp|heic|avif)$/i;

/** A `file` reply as the viewer's content. Nothing of it is run: text is text, a picture is a picture. */
export function fileView(reply: { ok: boolean; data?: any; error?: string; code?: string }, name = ''): FileView {
  if (!reply.ok || !reply.data) {
    const why = String(reply.code || reply.error || '');
    return { kind: 'message', name, why: why === 'offline' || why === 'timeout' ? 'offline' : REFUSALS.includes(why) ? (why as any) : 'other' };
  }
  const d = reply.data;
  const title = String(d.name || name);
  if (d.kind === 'tooBig') { return { kind: 'message', name: title, why: 'tooBig', limit: Number(d.limit) || 0 }; }
  if (d.kind === 'binary') { return { kind: 'message', name: title, why: 'binary' }; }
  if (d.kind === 'pdf') { return { kind: 'message', name: title, why: 'pdf' }; }
  if (d.kind === 'image') {
    const mime = String(d.mime || '');
    if (!DRAWN.test(mime) || typeof d.data !== 'string') { return { kind: 'message', name: title, why: 'binary' }; }
    return { kind: 'image', name: title, uri: `data:${mime};base64,${d.data}` };
  }
  if (d.table && Array.isArray(d.table.sheets)) {
    const sheets: Sheet[] = d.table.sheets.map((s: any) => ({ name: String((s && s.name) || ''), rows: (Array.isArray(s && s.rows) ? s.rows : []).map((r: any) => (Array.isArray(r) ? r.map((c) => (c === null || c === undefined ? '' : String(c))) : [])), total: Number(s && s.total) || undefined }));
    return { kind: 'table', name: title, sheets };
  }
  const text = typeof d.text === 'string' ? d.text : '';
  const cut = d.cut && typeof d.cut === 'object' ? { shown: Number(d.cut.shown) || 0, total: Number(d.cut.total) || 0 } : undefined;
  if (d.kind === 'markdown') { return { kind: 'markdown', name: title, text, cut }; }
  return { kind: 'text', name: title, lines: text.split('\n'), cut };
}

/** A folder to start an agent in, as `folders` answers (extension/remote/client.js). */
export interface FolderList {
  path: string;
  display: string;
  parent: string | null;
  folders: { name: string; path: string }[];
  projects: { name: string; path: string; display: string }[];
}

export function foldersOf(data: unknown): FolderList | null {
  if (!data || typeof data !== 'object' || typeof (data as any).path !== 'string') { return null; }
  const d = data as any;
  const named = (list: any) => (Array.isArray(list) ? list.filter((f: any) => f && typeof f.path === 'string' && f.path) : []);
  return {
    path: d.path,
    display: String(d.display || d.path),
    parent: typeof d.parent === 'string' && d.parent ? d.parent : null,
    folders: named(d.folders).map((f: any) => ({ name: String(f.name || f.path), path: f.path })),
    projects: named(d.projects).map((p: any) => ({ name: String(p.name || p.path), path: p.path, display: String(p.display || p.path) })),
  };
}
