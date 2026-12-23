// Shows in the editor what an agent changed: the changed lines carry the agent's colour and, after
// the last of them, its name and how long ago; the file gets the agent's initials in the file tree.
// A mark is the changed text itself and is found again in the file each time it is drawn, so it
// follows the lines when others move, and drops out once someone rewrites them. Marks fade after
// an hour.
const vscode = require('vscode');
const fs = require('fs');
const { t } = require('./i18n');

const LIFETIME = 60 * 60 * 1000;
// A block longer than this is a rewritten or new file: only its file is marked, not every line.
const MAX_LINES = 400;

/** fsPath → [{ who, initials, color, time, text }] (text: the changed lines, as written). */
const marks = new Map();
const lineTypes = new Map();
let signType = null;
const changed = new vscode.EventEmitter();
let drawTimer = null;

/** Theme colours a file badge may take (a FileDecoration takes theme colours only), with their dark values. */
const BADGE_COLORS = [['faustian.aViolet', '#a78bfa'], ['faustian.aTeal', '#2dd4bf'], ['faustian.aBlue', '#6ea8fe'], ['faustian.aPink', '#f472b6'], ['faustian.aLime', '#a3e635'], ['faustian.aAmber', '#fbbf24'], ['faustian.ember', '#ff6a3d']];

/** The account colour (theme colour) nearest to an agent's colour, for its file badge. */
function badgeColor(hex) {
  if (!/^#[0-9a-f]{6}$/i.test(hex || '')) { return 'faustian.agentEdit'; }
  const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
  const [r, g, b] = rgb(hex);
  let best = null;
  for (const [id, h] of BADGE_COLORS) { const [x, y, z] = rgb(h); const d = (r - x) ** 2 + (g - y) ** 2 + (b - z) ** 2; if (!best || d < best[1]) { best = [id, d]; } }
  return best[0];
}

function initials(name) {
  const words = String(name || '').trim().split(/\s+/).filter(Boolean);
  return words.slice(0, 2).map((w) => w[0].toLocaleUpperCase('tr')).join('') || '•';
}

/** The lines of `newText` that are not in `oldText`, trimmed of the lines both share at the start and end. */
function changedBlock(oldText, newText) {
  const a = oldText.split('\n');
  const b = newText.split('\n');
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) { start++; }
  let end = 0;
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) { end++; }
  return b.slice(start, b.length - end).join('\n');
}

/** Called when an agent's edit of `file` has finished. `diffs`: what the tool reported. */
function noteEdit(file, diffs, agent) {
  const list = (marks.get(file) || []).filter((m) => Date.now() - m.time < LIFETIME);
  const color = /^#[0-9a-f]{6}$/i.test(agent.color || '') ? agent.color : '#ff6a3d';
  const topic = String(agent.topic || '').replace(/\s+/g, ' ').trim();
  const base = { who: agent.name, initials: initials(agent.name), color, time: Date.now(), topic: topic.length > 48 ? `${topic.slice(0, 47)}…` : topic };
  let added = false;
  for (const d of diffs || []) {
    if (d.path && d.path !== file && !file.endsWith(d.path)) { continue; }
    const text = changedBlock(d.oldText || '', d.newText || '');
    if (!text.trim() || text.split('\n').length > MAX_LINES) { continue; }
    // The same lines changed again: only the newest mark is kept.
    for (let i = list.length - 1; i >= 0; i--) { if (list[i].text === text || text.includes(list[i].text)) { list.splice(i, 1); } }
    list.push({ ...base, text });
    added = true;
  }
  // A new file or one rewritten whole still gets its badge in the file tree.
  if (!added) { list.push({ ...base, text: '' }); }
  marks.set(file, list);
  changed.fire(vscode.Uri.file(file));
  scheduleDraw();
}

function lineType(color) {
  if (!lineTypes.has(color)) {
    lineTypes.set(color, vscode.window.createTextEditorDecorationType({
      isWholeLine: true,
      backgroundColor: `${color}14`,
      borderWidth: '0 0 0 3px',
      borderStyle: 'solid',
      borderColor: color,
      overviewRulerColor: `${color}b0`,
      overviewRulerLane: vscode.OverviewRulerLane.Left,
    }));
  }
  return lineTypes.get(color);
}

function ago(time) {
  const minutes = Math.floor((Date.now() - time) / 60000);
  if (minutes < 1) { return t('markNow'); }
  if (minutes < 60) { return t('markMinutes', minutes); }
  return t('markHours', Math.floor(minutes / 60));
}

function live(file) {
  const list = (marks.get(file) || []).filter((m) => Date.now() - m.time < LIFETIME);
  if (list.length) { marks.set(file, list); } else { marks.delete(file); }
  return list;
}

function draw(editor) {
  const file = editor.document.uri.scheme === 'file' ? editor.document.uri.fsPath : null;
  const list = file ? live(file) : [];
  const byColor = new Map();
  const signs = [];
  if (list.length) {
    const text = editor.document.getText();
    for (const mark of list) {
      if (!mark.text) { continue; }
      const at = text.indexOf(mark.text);
      if (at < 0) { continue; }
      const first = editor.document.positionAt(at).line;
      const last = editor.document.positionAt(at + mark.text.length).line;
      const range = new vscode.Range(first, 0, last, 0);
      if (!byColor.has(mark.color)) { byColor.set(mark.color, []); }
      byColor.get(mark.color).push({ range, hoverMessage: t('markHover', mark.who, ago(mark.time)) });
      const end = editor.document.lineAt(last).range.end;
      // As drawn (5-kod): "<agent> · 3 dk önce · “<its task>”", in the agent's colour.
      signs.push({ range: new vscode.Range(end, end), renderOptions: { after: { contentText: `${mark.who} · ${ago(mark.time)}${mark.topic ? ` · “${mark.topic}”` : ''}`, color: `${mark.color}c0` } } });
    }
  }
  for (const color of byColor.keys()) { lineType(color); }
  for (const [color, type] of lineTypes) { editor.setDecorations(type, byColor.get(color) || []); }
  editor.setDecorations(signType, signs);
}

function drawAll() {
  drawTimer = null;
  for (const editor of vscode.window.visibleTextEditors) { draw(editor); }
}

function scheduleDraw() {
  if (!drawTimer) { drawTimer = setTimeout(drawAll, 120); }
}

/** Registers the drawing, the file badges and the clean-up. */
function activate(context) {
  signType = vscode.window.createTextEditorDecorationType({
    after: { margin: '0 0 0 2.5em', color: new vscode.ThemeColor('editorCodeLens.foreground'), fontStyle: 'italic' },
  });
  context.subscriptions.push(
    signType,
    { dispose: () => { for (const type of lineTypes.values()) { type.dispose(); } } },
    vscode.window.onDidChangeVisibleTextEditors(scheduleDraw),
    vscode.workspace.onDidChangeTextDocument((e) => { if (marks.has(e.document.uri.fsPath)) { scheduleDraw(); } }),
    vscode.window.registerFileDecorationProvider({
      onDidChangeFileDecorations: changed.event,
      provideFileDecoration(uri) {
        if (uri.scheme !== 'file' || !fs.existsSync(uri.fsPath)) { return undefined; }
        const list = live(uri.fsPath);
        if (!list.length) { return undefined; }
        const newest = list[list.length - 1];
        return { badge: newest.initials, tooltip: t('markHover', newest.who, ago(newest.time)), color: new vscode.ThemeColor(badgeColor(newest.color)) };
      },
    }),
  );
  // "2 minutes ago" moves on, and marks past their hour go away with their badges.
  const tick = setInterval(() => {
    for (const file of [...marks.keys()]) { if (!live(file).length) { changed.fire(vscode.Uri.file(file)); } }
    scheduleDraw();
  }, 60000);
  context.subscriptions.push({ dispose: () => clearInterval(tick) });
}

module.exports = { activate, noteEdit, changedBlock, badgeColor };
