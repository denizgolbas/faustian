// A chat's timeline in direction B (02-sohbet.html, chat-dark): the user's bubble, the agent's
// words, the steps between them folded into one row that opens, a short change card, the
// permission question as a card, and the line of what the agent does now. One component per item
// kind of the snapshot (extension/media/chat.js and media/steps.js are the reference). Boxes the
// user opens stay open while the item changes.
import { memo, useState, type ReactNode } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import { DARK, TYPE, usePalette, type Palette } from '../b/tokens';
import { W } from '../i18n';
import { numbered } from '../jobs/model';
import { alpha, Bar, Button, Card, Icon, Pulse, Spin, Txt, type IconName } from '../b';
import { Markdown, MONO } from './Markdown';
import { diffBox, say, TOOL_NAMES, toolView, type Item, type Meta, type StepState, type Tool, type Words } from './model';
import { liveOf, sameRow, stepsText, type Row, type StepIcon } from './rows';
import { CW, IS_TR } from './text';

/** Longest text shown in a box; the rest is cut, as the chat screen does. */
const BOX_MAX = 8000;
const cut = (s: string) => (s.length > BOX_MAX ? s.slice(0, BOX_MAX) + '\n…' : s);

const made = new Map<Palette, ReturnType<typeof stylesOf>>();
/** The timeline's styles in the theme in use, made once per theme. */
function useStyles() {
  const p = usePalette();
  let s = made.get(p);
  if (!s) { s = stylesOf(p); made.set(p, s); }
  return { p, t: s };
}

export interface ItemProps {
  item: Item;
  w: Words;
  locale: string;
  /** Answers a permission question; absent when the chat may only be seen. */
  onDecide?(item: string, option: string): void;
  /** Opens a file a step names, read only; absent where files are not shown. */
  onOpenFile?(path: string): void;
}

const copy = async (text: string) => {
  await Clipboard.setStringAsync(text);
  Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success);
};

export const ItemView = memo(function ItemView({ item, w, locale, onDecide, onOpenFile }: ItemProps) {
  switch (item.kind) {
    case 'user': return <UserItem item={item} locale={locale} />;
    case 'agent':
      return (
        <Pressable onLongPress={() => copy(String(item.text || ''))} delayLongPress={450} accessibilityHint="Long press to copy">
          <Markdown text={String(item.text || '')} />
        </Pressable>
      );
    case 'thought': return <Fold label={say(w, 'thought')} body={String(item.text || '')} dim />;
    case 'tool': return <ToolItem tool={item as unknown as Tool} w={w} onOpenFile={onOpenFile} />;
    case 'subagent': return <SubagentItem item={item} w={w} onOpenFile={onOpenFile} />;
    case 'mcp': return <McpItem item={item} w={w} />;
    case 'signin': return <SigninItem item={item} w={w} />;
    case 'compaction': return <CompactionItem item={item} w={w} />;
    case 'plan': return <PlanItem item={item} w={w} />;
    case 'permission': return <PermissionCard item={item} w={w} onDecide={onDecide} />;
    default: return <Notice text={String(item.text || '')} />;
  }
});

type RowProps = { row: Row; w: Words; locale: string; onDecide?(item: string, option: string): void; onOpenFile?(path: string): void };

/**
 * One row of the timeline (rows.ts): an item, a run of steps, or a change card. Drawn again only
 * when what it shows changed (sameRow), not on every round of a long chat's updates.
 */
export const RowView = memo(function RowView({ row, w, locale, onDecide, onOpenFile }: RowProps) {
  if (row.kind === 'steps') { return <StepsRow row={row} w={w} onOpenFile={onOpenFile} />; }
  if (row.kind === 'diff') { return <DiffCard diffs={row.diffs} w={w} />; }
  return <ItemView item={row.item} w={w} locale={locale} onDecide={onDecide} onOpenFile={onOpenFile} />;
}, (a: RowProps, b: RowProps) => a.w === b.w && a.locale === b.locale && a.onDecide === b.onDecide && a.onOpenFile === b.onOpenFile && sameRow(a.row, b.row));

/** Above the items of a long chat, while the page of items before them comes from the computer. */
export function EarlierRow({ w }: { w: Words }) {
  const p = usePalette();
  return (
    <View testID="chat-earlier-loading" accessibilityRole="progressbar" accessibilityLabel={say(w, 'earlierLoading')} style={{ flexDirection: 'row', justifyContent: 'center', alignItems: 'center', gap: 8, paddingVertical: 6 }}>
      <Spin />
      <Text style={{ color: p.tx2, fontSize: 14 }}>{say(w, 'earlierLoading')}</Text>
    </View>
  );
}

function Notice({ text, color }: { text: string; color?: string }) {
  const { t } = useStyles();
  return <Text style={[t.notice, color ? { color } : null]}>{text}</Text>;
}

function UserItem({ item }: { item: Item; locale: string }) {
  const { t } = useStyles();
  return (
    <View style={{ alignItems: 'flex-end', gap: 4 }}>
      {item.label ? <Text style={t.meta}>{String(item.label)}</Text> : null}
      <Pressable onLongPress={() => copy(String(item.text || ''))} delayLongPress={450} style={t.bubble}>
        <Text selectable style={t.body}>{String(item.text || '')}</Text>
      </Pressable>
    </View>
  );
}

/** A line that opens to show its body (a thought, MCP reasons, a summary). */
function Fold({ label, body, dim, children }: { label: string; body?: string; dim?: boolean; children?: ReactNode }) {
  const { p, t } = useStyles();
  const [open, setOpen] = useState(false);
  return (
    <View>
      <Pressable accessibilityRole="button" accessibilityState={{ expanded: open }} onPress={() => setOpen(!open)} style={{ flexDirection: 'row', gap: 6, alignItems: 'center', minHeight: 28 }}>
        <Icon name={open ? 'chev-d' : 'chev-r'} size={14} color={dim ? p.tx3 : p.tx2} />
        <Text style={[t.small, { color: dim ? p.tx3 : p.tx2, flexShrink: 1 }]}>{label}</Text>
      </Pressable>
      {open ? <View style={{ marginTop: 6, marginLeft: 20 }}>{children ?? <Text selectable style={[t.small, { color: p.tx2 }]}>{body}</Text>}</View> : null}
    </View>
  );
}

const ICON_OF: Record<StepIcon, IconName> = { file: 'file', pen: 'pen', term: 'term', test: 'test', search: 'search', globe: 'globe', spark: 'spark' };

/** The steps between two messages as one row: their icons, one sentence, and the steps when opened. */
function StepsRow({ row, w, onOpenFile }: { row: Extract<Row, { kind: 'steps' }>; w: Words; onOpenFile?(path: string): void }) {
  const { p, t } = useStyles();
  const [open, setOpen] = useState(false);
  const text = stepsText(row.steps, CW, IS_TR);
  return (
    <View>
      <Pressable testID="steps-row" accessibilityRole="button" accessibilityState={{ expanded: open }} accessibilityLabel={text} onPress={() => setOpen(!open)} style={({ pressed }) => [t.steps, pressed && { opacity: 0.8 }]}>
        <View style={{ flexDirection: 'row' }}>
          {row.steps.icons.map((ic, i) => (
            <View key={ic} style={[t.stepIcon, i > 0 && { marginLeft: -6, boxShadow: `0 0 0 2px ${p.s1}` }]}>
              <Icon name={ICON_OF[ic]} size={16} color={p.tx2} />
            </View>
          ))}
        </View>
        <Text style={t.stepsText} numberOfLines={2}>{text}</Text>
        {row.steps.failed ? <Text style={[t.stepsText, { color: p.err, flexShrink: 0 }]}>· {CW.stepFailed.replace('{0}', String(row.steps.failed))}</Text> : null}
        {row.running ? <Pulse /> : <Icon name={open ? 'chev-d' : 'chev-r'} size={16} color={p.tx3} />}
      </Pressable>
      {open ? <View style={t.stepList}>{row.items.map((it) => <ItemView key={it.id} item={it} w={w} locale="" onOpenFile={onOpenFile} />)}</View> : null}
    </View>
  );
}

const STATE_COLOR = (p: Palette): Record<StepState, string> => ({ ok: p.ok, bad: p.err, run: p.wait });

/** A step: a state mark, a head line, and what opens under it. */
function Step({ state, head, children, onPress }: { state: StepState; head: ReactNode; children?: ReactNode; onPress?(): void }) {
  const { p, t } = useStyles();
  return (
    <Pressable disabled={!onPress} onPress={onPress} style={t.step}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, flexWrap: 'wrap' }}>
        <View style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: STATE_COLOR(p)[state] }} />
        {head}
      </View>
      {children}
    </Pressable>
  );
}

function ToolItem({ tool, w, onOpenFile }: { tool: Tool; w: Words; onOpenFile?(path: string): void }) {
  const { p, t } = useStyles();
  const v = toolView(tool);
  const [open, setOpen] = useState(false);
  // A file the step read or changed opens in the app's viewer; a deleted one is not there to open.
  const canOpen = !!onOpenFile && v.isFile && !!v.path && tool.toolKind !== 'delete';
  return (
    <Step
      state={v.state}
      onPress={v.body ? () => setOpen(!open) : undefined}
      head={<>
        <Text style={t.verb}>{say(w, v.verb)}</Text>
        <Text
          style={[t.target, v.isFile && { fontFamily: MONO, fontSize: 13.5 }, canOpen && { textDecorationLine: 'underline' }]}
          numberOfLines={open ? undefined : 1}
          accessibilityRole={canOpen ? 'link' : undefined}
          onPress={canOpen ? () => onOpenFile!(v.path) : undefined}
        >
          {v.target}
        </Text>
        {v.state === 'bad' ? <Text style={t.fail}>{say(w, 'failed')}</Text> : null}
        {v.body ? <View style={{ marginLeft: 'auto' }}><Icon name={open ? 'chev-d' : 'chev-r'} size={14} color={p.tx3} /></View> : null}
      </>}
    >
      {open && v.body === 'io' ? <Io rows={[['IN', tool.input], ['OUT', tool.output]]} /> : null}
      {open && v.body === 'out' ? <Io rows={[['OUT', tool.output]]} /> : null}
      {open && v.body === 'diffs' ? tool.diffs.map((d, i) => <DiffView key={i} diff={d} w={w} />) : null}
    </Step>
  );
}

function Io({ rows }: { rows: [string, string | undefined][] }) {
  const { t } = useStyles();
  return (
    <View style={{ gap: 6, marginTop: 8 }}>
      {rows.filter((r) => r[1]).map(([label, text]) => (
        <View key={label} style={t.io}>
          <Text style={t.ioLabel}>{label}</Text>
          <ScrollView horizontal><Text selectable style={t.mono}>{cut(String(text))}</Text></ScrollView>
        </View>
      ))}
    </View>
  );
}

/** A file's whole change, with two lines of context around each change. */
function DiffView({ diff, w }: { diff: Tool['diffs'][number]; w: Words }) {
  const { p, t } = useStyles();
  const box = diffBox(diff);
  return (
    <View style={[t.io, { marginTop: 8, padding: 0, overflow: 'hidden' }]}>
      <View style={{ flexDirection: 'row', gap: 8, padding: 10 }}>
        <Text style={[t.mono, { flexShrink: 1, flexGrow: 1 }]} numberOfLines={1}>{box.name}</Text>
        <Text style={[t.mono, { color: p.ok }]}>+{box.added}</Text>
        <Text style={[t.mono, { color: p.err }]}>−{box.removed}</Text>
      </View>
      {box.lines ? (
        <ScrollView horizontal>
          <View style={{ paddingBottom: 6 }}>
            {box.lines.slice(0, 400).map((l, i) => (
              <Text key={i} style={[t.mono, { paddingHorizontal: 10 }, l.mark === '+' && { backgroundColor: p.add }, l.mark === '-' && { backgroundColor: p.del }, l.mark === '⋯' && { color: p.tx3 }]}>
                {l.mark === '⋯' ? '⋯' : `${l.mark} ${l.text}`}
              </Text>
            ))}
          </View>
        </ScrollView>
      ) : <Text style={[t.small, { padding: 10, color: p.tx2 }]}>{say(w, 'diffTooLong')}</Text>}
    </View>
  );
}

/**
 * The change a run of steps made, short (02-sohbet.html .diff): the first file with its counts and
 * up to three changed lines; "the whole change" opens every file's lines.
 */
function DiffCard({ diffs, w }: { diffs: Tool['diffs']; w: Words }) {
  const { p, t } = useStyles();
  const [open, setOpen] = useState(false);
  const first = diffs[0];
  const box = diffBox(first);
  const lines = (numbered({ path: first.path, name: box.name, oldText: first.oldText ?? null, newText: first.newText }, 0) || []).filter((l) => l.mark === '+' || l.mark === '-').slice(0, 3);
  return (
    <View style={t.diff} testID="diff-card">
      <View style={t.diffHead}>
        <Icon name="filediff" size={20} color={p.tx2} />
        <Text style={t.diffName} numberOfLines={1}>{box.name}</Text>
        <Text style={[t.count, { color: p.ok }]}>+{box.added}</Text>
        <Text style={[t.count, { color: p.err }]}>−{box.removed}</Text>
      </View>
      {open ? (
        <View style={{ paddingHorizontal: 12, paddingBottom: 12 }}>{diffs.map((d, i) => <DiffView key={i} diff={d} w={w} />)}</View>
      ) : lines.map((l, i) => (
        <View key={i} style={[t.line, { backgroundColor: l.mark === '+' ? p.add : p.del }]}>
          <Text style={t.lineNo}>{l.no ?? ''}</Text>
          <Text style={[t.lineMark, { color: l.mark === '+' ? p.ok : p.err }]}>{l.mark === '+' ? '+' : '−'}</Text>
          <Text style={t.lineText} numberOfLines={1}>{l.text}</Text>
        </View>
      ))}
      <Pressable testID="diff-more" accessibilityRole="button" accessibilityState={{ expanded: open }} onPress={() => setOpen(!open)} style={({ pressed }) => [t.diffMore, pressed && { backgroundColor: p.hair }]}>
        <Text style={t.diffMoreText}>{diffs.length > 1 ? CW.fullDiff.replace('{0}', String(diffs.length)) : CW.fullDiffOne}</Text>
        <Icon name={open ? 'chev-d' : 'chev-r'} size={20} color={p.tx3} />
      </Pressable>
    </View>
  );
}

function SubagentItem({ item, w, onOpenFile }: { item: Item; w: Words; onOpenFile?(path: string): void }) {
  const { p, t } = useStyles();
  const tools: Tool[] = Array.isArray(item.tools) ? item.tools : [];
  const runningNow = item.state === 'running';
  const state: StepState = runningNow ? 'run' : item.stopReason && item.stopReason !== 'end_turn' ? 'bad' : 'ok';
  const [open, setOpen] = useState(false);
  return (
    <Step
      state={state}
      onPress={() => setOpen(!open)}
      head={<>
        <Text style={t.verb}>{say(w, 'vSubagent')}</Text>
        <Text style={t.target} numberOfLines={1}>{String(item.title || item.agentType || '')}</Text>
        {item.title && item.agentType ? <Text style={t.tag}>{String(item.agentType)}</Text> : null}
        {tools.length ? <Text style={t.tag}>{tools.length === 1 ? say(w, 'subTool1') : say(w, 'subTools', tools.length)}</Text> : null}
        {state === 'bad' ? <Text style={t.fail}>{say(w, 'subStopped')}</Text> : null}
      </>}
    >
      {runningNow && !open ? tools.slice(-3).map((tl) => { const v = toolView(tl); return <Text key={tl.id} style={[t.small, { color: p.tx2, marginTop: 4 }]} numberOfLines={1}>{say(w, v.verb)} {v.target}</Text>; }) : null}
      {open ? (
        <View style={{ gap: 8, marginTop: 8 }}>
          {item.prompt ? <View><Text style={t.ioLabel}>{say(w, 'subTask')}</Text><Text selectable style={[t.small, { color: p.tx }]}>{String(item.prompt)}</Text></View> : null}
          {tools.map((tl) => <ToolItem key={tl.id} tool={tl} w={w} onOpenFile={onOpenFile} />)}
          {item.report ? <View><Text style={t.ioLabel}>{say(w, 'subResult')}</Text><Markdown text={String(item.report)} /></View> : null}
        </View>
      ) : null}
    </Step>
  );
}

function McpItem({ item, w }: { item: Item; w: Words }) {
  const { p, t } = useStyles();
  const all = [...(item.failed || []).map((x: any) => ({ ...x, auth: false })), ...(item.auth || []).map((x: any) => ({ ...x, auth: true }))];
  if (!all.length) { return null; }
  const label = all.length === 1 ? say(w, 'mcpLine1', all[0].name) : say(w, 'mcpLine', all.length, all.map((x) => x.name).join(', '));
  return (
    <Fold label={label}>
      {all.map((x) => <Text key={x.name} style={[t.small, { color: p.tx2 }]}><Text style={{ fontWeight: '600', color: p.tx }}>{x.name}</Text>: {x.auth ? say(w, 'mcpNeedsSignIn') : x.why || say(w, 'mcpNoStart')}</Text>)}
    </Fold>
  );
}

/**
 * An MCP server asks to sign in. The app does not sign in (App Store 3.1, see the plan): the
 * question is answered on the computer, and the card says so.
 */
function SigninItem({ item, w }: { item: Item; w: Words }) {
  const { p, t } = useStyles();
  const states: Record<string, string> = { waiting: say(w, 'mcpSignInWaiting'), done: say(w, 'mcpSignInDone'), skipped: say(w, 'mcpSignInSkipped') };
  const state: StepState = item.state === 'done' ? 'ok' : item.state === 'skipped' ? 'ok' : 'run';
  return (
    <Step state={state} head={<><Text style={t.verb}>{say(w, 'mcpSignInTitle')}</Text><Text style={t.target}>{String(item.server || '')}</Text></>}>
      <Text style={[t.small, { color: p.tx2, marginTop: 6 }]}>{say(w, 'mcpSignInText', String(item.server || ''))}</Text>
      <Text style={[t.small, { color: item.state === 'ask' ? p.wait : p.tx2, marginTop: 6 }]}>{item.state === 'ask' ? W.signInOnComputer : states[item.state] || ''}</Text>
    </Step>
  );
}

function CompactionItem({ item, w }: { item: Item; w: Words }) {
  const { p } = useStyles();
  if (item.status === 'in_progress') { return <Notice text={`✱ ${say(w, 'compacting')}`} color={p.wait} />; }
  const label = item.status === 'completed' ? say(w, 'compacted') : item.status === 'failed' ? say(w, 'compactFailed', String(item.error || '')) : say(w, 'compactCancelled');
  return item.summary ? <Fold label={label} body={String(item.summary)} /> : <Notice text={label} />;
}

function PlanItem({ item, w }: { item: Item; w: Words }) {
  const { p, t } = useStyles();
  const entries: { text: string; done: boolean }[] = Array.isArray(item.entries) ? item.entries : [];
  return (
    <View style={t.plan}>
      <Txt v="hl">{say(w, 'plan')}</Txt>
      {entries.map((e, i) => <Text key={i} style={[t.co, { color: e.done ? p.tx3 : p.tx, marginTop: 6, textDecorationLine: e.done ? 'line-through' : 'none' }]}>{e.done ? '✓' : '○'} {e.text}</Text>)}
    </View>
  );
}

/** The question a permission asks, as the drawings word it: run a command, change a file, or go on. */
export function questionOf(item: Item): { question: string; command: string } {
  const kind = String(item.toolKind || '');
  const command = String(item.detail || '').trim();
  if (kind === 'edit' || kind === 'delete' || kind === 'move') { return { question: CW.wantsEdit, command: command || String(item.title || '') }; }
  if (kind === 'execute' || command) { return { question: CW.wantsRun, command: command || String(item.title || '') }; }
  return { question: String(item.title || CW.wantsOther), command: '' };
}

/** The words of a permission option of a known kind ("İzin ver", "Her zaman", "Reddet"), else the agent's. */
export const optionWord = (o: { kind: string; label: string }) => (o.kind === 'allow_once' ? CW.allow : o.kind === 'allow_always' ? CW.always : o.kind === 'reject_once' ? CW.deny : o.label);

/** The command a permission asks to run, in the drawings' block: a "$" and one line that scrolls. */
export function CommandBlock({ command, lines = 1 }: { command: string; lines?: number }) {
  const { p, t } = useStyles();
  return (
    <ScrollView horizontal style={[t.cmd, { backgroundColor: p.dark ? p.s3 : '#f1f0ec' }]} contentContainerStyle={{ paddingVertical: 14, paddingHorizontal: 16, gap: 10 }} showsHorizontalScrollIndicator={false}>
      <Text style={[TYPE.cmd, { color: p.tx3 }]}>$</Text>
      <Text selectable style={[TYPE.cmd, { color: p.tx }]} numberOfLines={lines}>{command}</Text>
    </ScrollView>
  );
}

/**
 * A permission question in the timeline: the question in big words, the command, Deny and Allow
 * (and Always, and any other option the agent gives). A decided one says what was decided.
 */
export function PermissionCard({ item, w, onDecide, big }: { item: Item; w: Words; onDecide?(item: string, option: string): void; big?: boolean }) {
  const { p } = useStyles();
  const options: { id: string; label: string; kind: string }[] = Array.isArray(item.options) ? item.options : [];
  const { question, command } = questionOf(item);
  const decide = (o: { id: string }) => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); onDecide?.(item.id, o.id); };
  const allow = options.find((o) => o.kind === 'allow_once');
  const deny = options.find((o) => o.kind === 'reject_once');
  const rest = options.filter((o) => o !== allow && o !== deny);
  if (item.decision) {
    // The decision is the chosen option's label or id; say it in the app's words.
    const chosen = options.find((o) => o.label === item.decision || o.id === item.decision);
    const said = chosen ? optionWord(chosen) : String(item.decision);
    return (
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}>
        <Icon name="term" size={16} color={p.tx3} />
        <Text style={{ color: p.tx2, fontSize: 15, flexShrink: 1 }} numberOfLines={1}>{command || question}</Text>
        <Text style={{ color: p.tx3, fontSize: 15 }}>{`· ${say(w, 'decision', said)}`}</Text>
      </View>
    );
  }
  const btn = (o: { id: string; label: string; kind: string }, kind: 'primary' | 'plain' | 'danger', flex = true) => (
    <Button key={o.id} testID={`${big ? 'sheet' : 'card'}-option-${o.id}`} title={optionWord(o)} kind={kind} disabled={!onDecide} onPress={() => decide(o)} style={flex ? { flex: 1 } : undefined} />
  );
  return (
    <Card tone="hero">
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        <Icon name="term" size={16} color={p.wait} />
        <Text style={{ color: p.wait, fontSize: 14, lineHeight: 18, fontWeight: '600' }}>{say(w, 'permission')}</Text>
      </View>
      <Txt v="t2" style={{ marginTop: 12 }}>{question}</Txt>
      {command ? <View style={{ marginTop: 12 }}><CommandBlock command={command} lines={big ? 4 : 1} /></View> : null}
      <View style={{ flexDirection: 'row', gap: 10, marginTop: 18 }}>
        {deny ? btn(deny, 'plain') : null}
        {allow ? btn(allow, 'primary') : null}
      </View>
      {rest.length ? <View style={{ gap: 10, marginTop: 10 }}>{rest.map((o) => btn(o, /reject/.test(o.kind) ? 'danger' : 'plain', false))}</View> : null}
    </Card>
  );
}

/** Under the last item: what the agent does now with its progress, or a new chat's first words. */
export function Tail({ meta, items, w }: { meta: Meta | null; items: Item[]; w: Words }) {
  const { p, t } = useStyles();
  if (!meta) { return null; }
  const isBusy = ['starting', 'running', 'permission'].includes(meta.state);
  if (!items.length && !isBusy) {
    return <Text style={[t.notice, { textAlign: 'center', marginTop: 24 }]}><Text style={{ fontWeight: '700', color: p.tx }}>{meta.nickname}</Text>{'\n'}{say(w, 'ready', TOOL_NAMES[meta.account.tool] || meta.account.tool, meta.account.label)}</Text>;
  }
  // Its turn is over but its work is not: sub-tasks still run, it stopped half way, or on the limit.
  const o = meta.outcome;
  if (!isBusy && o && o.text && ['children', 'interrupted', 'limit'].includes(o.key)) {
    const color = o.key === 'children' ? p.ok : o.key === 'limit' ? p.err : p.wait;
    return (
      <View testID={`tail-${o.key}`} style={t.working} accessibilityLiveRegion="polite">
        <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: color }} />
        <Text style={[t.workingText, { color }]} numberOfLines={2}>{o.text}</Text>
      </View>
    );
  }
  if (!isBusy) { return null; }
  if (meta.state === 'permission') {
    return (
      <View style={t.working} accessibilityLiveRegion="polite">
        <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: p.wait, boxShadow: `0 0 0 4px ${alpha(DARK.wait, 0.18)}` }} />
        <Text style={[t.workingText, { color: p.wait }]}>{say(w, 'waiting', meta.nickname)}</Text>
      </View>
    );
  }
  const live = liveOf(items, meta);
  const label = live && live.label ? live.label : meta.waking ? CW.waking : meta.state === 'starting' ? CW.starting : CW.working;
  const subs = items.filter((i) => i.kind === 'subagent' && i.state === 'running').length;
  return (
    <View accessibilityLiveRegion="polite">
      <View style={t.working}>
        <Pulse />
        <Text style={t.workingText} numberOfLines={2}>{label}{subs ? ' · ' + (subs === 1 ? say(w, 'subRunning1') : say(w, 'subRunning', subs)) : ''}</Text>
        {live && live.total ? <Text style={t.workingCount}>{`${live.done} / ${live.total}`}</Text> : null}
      </View>
      {live && live.total
        ? <Bar value={live.done / live.total} thin style={{ marginTop: 12, marginLeft: 22, height: 4 }} />
        : <View style={{ marginTop: 12, marginLeft: 22, height: 4, borderRadius: 2, backgroundImage: `linear-gradient(90deg, ${p.s3}, ${p.ok} 50%, ${p.s3})`, opacity: 0.9 }} />}
    </View>
  );
}

function stylesOf(p: Palette) {
  return StyleSheet.create({
    body: { color: p.tx, fontSize: 17, lineHeight: 24, letterSpacing: -0.17 },
    co: { fontSize: 16, lineHeight: 22 },
    small: { fontSize: 15, lineHeight: 20 },
    meta: { color: p.tx3, fontSize: 13 },
    bubble: { maxWidth: '82%', backgroundColor: p.dark ? p.s3 : '#e9e7e2', borderTopLeftRadius: 24, borderTopRightRadius: 24, borderBottomRightRadius: 8, borderBottomLeftRadius: 24, paddingHorizontal: 16, paddingVertical: 12 },
    notice: { color: p.tx2, fontSize: 15, lineHeight: 20 },
    steps: { flexDirection: 'row', alignItems: 'center', gap: 10, alignSelf: 'flex-start', maxWidth: '100%', paddingVertical: 10, paddingLeft: 10, paddingRight: 14, borderRadius: 16, backgroundColor: p.s1, borderWidth: 1, borderColor: p.hair },
    stepIcon: { width: 28, height: 28, borderRadius: 9, backgroundColor: p.s3, alignItems: 'center', justifyContent: 'center' },
    stepsText: { color: p.tx2, fontSize: 15, fontWeight: '500', flexShrink: 1 },
    stepList: { marginTop: 8, gap: 8 },
    step: { backgroundColor: p.s1, borderRadius: 16, borderWidth: 1, borderColor: p.hair, paddingVertical: 10, paddingHorizontal: 12 },
    verb: { color: p.tx, fontSize: 15, fontWeight: '600' },
    target: { color: p.tx2, fontSize: 15, flexShrink: 1 },
    tag: { color: p.tx2, fontSize: 13, backgroundColor: p.s3, borderRadius: 8, paddingHorizontal: 7, paddingVertical: 1, overflow: 'hidden' },
    fail: { color: p.err, fontSize: 13, fontWeight: '600' },
    io: { backgroundColor: p.dark ? p.bg : '#f1f0ec', borderRadius: 12, borderWidth: 1, borderColor: p.hair, padding: 10 },
    ioLabel: { color: p.tx3, fontSize: 12, fontWeight: '600', marginBottom: 4 },
    mono: { fontFamily: MONO, fontSize: 13.5, lineHeight: 20, color: p.tx },
    plan: { backgroundColor: p.s1, borderRadius: 20, borderWidth: 1, borderColor: p.hair, padding: 16 },
    diff: { borderRadius: 20, backgroundColor: p.s1, borderWidth: 1, borderColor: p.hair, overflow: 'hidden', boxShadow: p.dark ? 'inset 0 1px 0 rgba(255,255,255,0.045)' : 'inset 0 1px 0 rgba(255,255,255,0.9)' },
    diffHead: { flexDirection: 'row', alignItems: 'center', gap: 10, paddingVertical: 13, paddingHorizontal: 16 },
    diffName: { flex: 1, color: p.tx, fontSize: 16, fontWeight: '600' },
    count: { fontSize: 15, fontWeight: '600', fontFamily: TYPE.d1.fontFamily },
    line: { flexDirection: 'row', gap: 12, paddingVertical: 2, paddingHorizontal: 16 },
    lineNo: { width: 26, textAlign: 'right', color: p.tx3, fontFamily: MONO, fontSize: 13.5, lineHeight: 22 },
    lineMark: { width: 10, fontFamily: MONO, fontSize: 13.5, lineHeight: 22 },
    lineText: { flex: 1, color: p.tx, fontFamily: MONO, fontSize: 13.5, lineHeight: 22 },
    diffMore: { flexDirection: 'row', alignItems: 'center', gap: 6, paddingVertical: 12, paddingHorizontal: 16, borderTopWidth: 1, borderTopColor: p.hair },
    diffMoreText: { flex: 1, color: p.tx2, fontSize: 15, fontWeight: '500' },
    working: { flexDirection: 'row', alignItems: 'center', gap: 12 },
    workingText: { flex: 1, color: p.tx, fontSize: 16, fontWeight: '500' },
    workingCount: { color: p.tx2, fontSize: 16, fontWeight: '600', fontFamily: TYPE.d1.fontFamily, fontVariant: ['tabular-nums'] },
    cmd: { borderRadius: 15, flexGrow: 0 },
  });
}
