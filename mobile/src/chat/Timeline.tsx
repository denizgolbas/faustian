// One component per item kind of a chat's snapshot, drawn natively (extension/media/chat.js and
// media/steps.js are the reference). Boxes the user opens stay open while the item changes.
import { memo, useState, type ReactNode } from 'react';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import { T } from '../theme';
import { Markdown, MONO } from './Markdown';
import { W } from '../i18n';
import { diffBox, say, TOOL_NAMES, toolView, type Item, type Meta, type StepState, type Tool, type Words } from './model';

/** Longest text shown in a box; the rest is cut, as the chat screen does. */
const BOX_MAX = 8000;
const cut = (s: string) => (s.length > BOX_MAX ? s.slice(0, BOX_MAX) + '\n…' : s);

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
    default: return <Text style={t.notice}>{String(item.text || '')}</Text>;
  }
});

function UserItem({ item, locale }: { item: Item; locale: string }) {
  const time = item.time ? new Date(item.time).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' }) : '';
  return (
    <View style={{ alignItems: 'flex-end', gap: 4 }}>
      <Text style={t.meta}>{[item.label, time].filter(Boolean).join(' · ')}</Text>
      <Pressable onLongPress={() => copy(String(item.text || ''))} delayLongPress={450} style={t.bubble}>
        <Text selectable style={t.body}>{String(item.text || '')}</Text>
      </Pressable>
    </View>
  );
}

/** A line that opens to show its body (a thought, MCP reasons, a summary). */
function Fold({ label, body, dim, children }: { label: string; body?: string; dim?: boolean; children?: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <View>
      <Pressable accessibilityRole="button" accessibilityState={{ expanded: open }} onPress={() => setOpen(!open)} style={{ flexDirection: 'row', gap: 6, alignItems: 'center' }}>
        <Text style={[t.small, { color: dim ? T.dim : T.muted }]}>{open ? '▾' : '▸'}</Text>
        <Text style={[t.small, { color: dim ? T.dim : T.muted, flexShrink: 1 }]}>{label}</Text>
      </Pressable>
      {open ? <View style={{ marginTop: 6, marginLeft: 14 }}>{children ?? <Text selectable style={[t.small, { color: T.muted }]}>{body}</Text>}</View> : null}
    </View>
  );
}

const STATE_COLOR: Record<StepState, string> = { ok: T.ok, bad: T.bad, run: T.warn };

/** The card of a step: a coloured edge by state, a head line, and what opens under it. */
function Step({ state, head, children, onPress }: { state: StepState; head: ReactNode; children?: ReactNode; onPress?(): void }) {
  return (
    <Pressable disabled={!onPress} onPress={onPress} style={[t.step, { borderLeftColor: STATE_COLOR[state] }]}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' }}>{head}</View>
      {children}
    </Pressable>
  );
}

function ToolItem({ tool, w, onOpenFile }: { tool: Tool; w: Words; onOpenFile?(path: string): void }) {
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
          style={[t.target, v.isFile && { fontFamily: MONO, fontSize: 13 }, canOpen && { textDecorationLine: 'underline' }]}
          numberOfLines={open ? undefined : 1}
          accessibilityRole={canOpen ? 'link' : undefined}
          onPress={canOpen ? () => onOpenFile!(v.path) : undefined}
        >
          {v.target}
        </Text>
        {v.state === 'bad' ? <Text style={t.fail}>{say(w, 'failed')}</Text> : null}
        {v.body ? <Text style={[t.small, { marginLeft: 'auto', color: T.dim }]}>{open ? '▾' : '▸'}</Text> : null}
      </>}
    >
      {open && v.body === 'io' ? <Io rows={[['IN', tool.input], ['OUT', tool.output]]} /> : null}
      {open && v.body === 'out' ? <Io rows={[['OUT', tool.output]]} /> : null}
      {open && v.body === 'diffs' ? tool.diffs.map((d, i) => <DiffView key={i} diff={d} w={w} />) : null}
    </Step>
  );
}

function Io({ rows }: { rows: [string, string | undefined][] }) {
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

function DiffView({ diff, w }: { diff: Tool['diffs'][number]; w: Words }) {
  const box = diffBox(diff);
  return (
    <View style={[t.io, { marginTop: 8, padding: 0, overflow: 'hidden' }]}>
      <View style={{ flexDirection: 'row', gap: 8, padding: 8, backgroundColor: T.card }}>
        <Text style={[t.mono, { flexShrink: 1 }]} numberOfLines={1}>{box.name}</Text>
        <Text style={[t.mono, { color: T.ok }]}>+{box.added}</Text>
        <Text style={[t.mono, { color: T.bad }]}>−{box.removed}</Text>
      </View>
      {box.lines ? (
        <ScrollView horizontal>
          <View style={{ paddingVertical: 4 }}>
            {box.lines.slice(0, 400).map((l, i) => (
              <Text
                key={i}
                style={[t.mono, { paddingHorizontal: 8 }, l.mark === '+' && { backgroundColor: 'rgba(76,195,138,0.14)' }, l.mark === '-' && { backgroundColor: 'rgba(255,95,87,0.14)' }, l.mark === '⋯' && { color: T.dim }]}
              >
                {l.mark === '⋯' ? '⋯' : `${l.mark} ${l.text}`}
              </Text>
            ))}
          </View>
        </ScrollView>
      ) : <Text style={[t.small, { padding: 8, color: T.muted }]}>{say(w, 'diffTooLong')}</Text>}
    </View>
  );
}

function SubagentItem({ item, w, onOpenFile }: { item: Item; w: Words; onOpenFile?(path: string): void }) {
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
      {runningNow && !open ? tools.slice(-3).map((tl) => { const v = toolView(tl); return <Text key={tl.id} style={[t.small, { color: T.muted, marginTop: 4 }]} numberOfLines={1}>{say(w, v.verb)} {v.target}</Text>; }) : null}
      {open ? (
        <View style={{ gap: 8, marginTop: 8 }}>
          {item.prompt ? <View><Text style={t.ioLabel}>{say(w, 'subTask')}</Text><Text selectable style={[t.small, { color: T.text }]}>{String(item.prompt)}</Text></View> : null}
          {tools.map((tl) => <ToolItem key={tl.id} tool={tl} w={w} onOpenFile={onOpenFile} />)}
          {item.report ? <View><Text style={t.ioLabel}>{say(w, 'subResult')}</Text><Markdown text={String(item.report)} /></View> : null}
        </View>
      ) : null}
    </Step>
  );
}

function McpItem({ item, w }: { item: Item; w: Words }) {
  const all = [...(item.failed || []).map((x: any) => ({ ...x, auth: false })), ...(item.auth || []).map((x: any) => ({ ...x, auth: true }))];
  if (!all.length) { return null; }
  const label = all.length === 1 ? say(w, 'mcpLine1', all[0].name) : say(w, 'mcpLine', all.length, all.map((x) => x.name).join(', '));
  return (
    <Fold label={label}>
      {all.map((x) => <Text key={x.name} style={[t.small, { color: T.muted }]}><Text style={{ fontWeight: '600', color: T.text }}>{x.name}</Text>: {x.auth ? say(w, 'mcpNeedsSignIn') : x.why || say(w, 'mcpNoStart')}</Text>)}
    </Fold>
  );
}

/**
 * An MCP server asks to sign in. The app does not sign in (App Store 3.1, see the plan): the
 * question is answered on the computer, and the card says so.
 */
function SigninItem({ item, w }: { item: Item; w: Words }) {
  const states: Record<string, string> = { waiting: say(w, 'mcpSignInWaiting'), done: say(w, 'mcpSignInDone'), skipped: say(w, 'mcpSignInSkipped') };
  const state: StepState = item.state === 'done' ? 'ok' : item.state === 'skipped' ? 'ok' : 'run';
  return (
    <Step state={state} head={<><Text style={t.verb}>{say(w, 'mcpSignInTitle')}</Text><Text style={t.target}>{String(item.server || '')}</Text></>}>
      <Text style={[t.small, { color: T.muted, marginTop: 6 }]}>{say(w, 'mcpSignInText', String(item.server || ''))}</Text>
      <Text style={[t.small, { color: item.state === 'ask' ? T.warn : T.muted, marginTop: 6 }]}>{item.state === 'ask' ? W.signInOnComputer : states[item.state] || ''}</Text>
    </Step>
  );
}

function CompactionItem({ item, w }: { item: Item; w: Words }) {
  if (item.status === 'in_progress') { return <Text style={[t.notice, { color: T.warn }]}>✱ {say(w, 'compacting')}</Text>; }
  const label = item.status === 'completed' ? say(w, 'compacted') : item.status === 'failed' ? say(w, 'compactFailed', String(item.error || '')) : say(w, 'compactCancelled');
  return item.summary ? <Fold label={label} body={String(item.summary)} /> : <Text style={t.notice}>{label}</Text>;
}

function PlanItem({ item, w }: { item: Item; w: Words }) {
  const entries: { text: string; done: boolean }[] = Array.isArray(item.entries) ? item.entries : [];
  return (
    <View style={t.plan}>
      <Text style={t.verb}>{say(w, 'plan')}</Text>
      {entries.map((e, i) => <Text key={i} style={[t.small, { color: e.done ? T.dim : T.text, marginTop: 4, textDecorationLine: e.done ? 'line-through' : 'none' }]}>{e.done ? '✓' : '○'} {e.text}</Text>)}
    </View>
  );
}

/** A permission question in the timeline; while it waits, its buttons answer it. */
export function PermissionCard({ item, w, onDecide, big }: { item: Item; w: Words; onDecide?(item: string, option: string): void; big?: boolean }) {
  const options: { id: string; label: string; kind: string }[] = Array.isArray(item.options) ? item.options : [];
  return (
    <Step state={item.decision ? 'ok' : 'run'} head={<><Text style={t.verb}>{say(w, 'permission')}</Text><Text style={t.target} numberOfLines={big ? 3 : 2}>{String(item.title || '')}</Text></>}>
      {item.detail ? <View style={[t.io, { marginTop: 8 }]}><ScrollView horizontal><Text selectable style={t.mono} numberOfLines={big ? 14 : 6}>{cut(String(item.detail))}</Text></ScrollView></View> : null}
      {item.decision
        ? <Text style={[t.small, { color: T.muted, marginTop: 8 }]}>{say(w, 'decision', String(item.decision))}</Text>
        : (
          <View style={{ gap: 8, marginTop: 10 }}>
            {options.map((o) => (
              <Pressable
                key={o.id}
                testID={`${big ? 'sheet' : 'card'}-option-${o.id}`}
                accessibilityRole="button"
                disabled={!onDecide}
                onPress={() => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); onDecide?.(item.id, o.id); }}
                style={({ pressed }) => [t.choice, o.kind === 'allow_once' && t.choicePrimary, /reject/.test(o.kind) && { borderColor: 'rgba(255,95,87,0.5)' }, (pressed || !onDecide) && { opacity: 0.6 }, big && { minHeight: 50 }]}
              >
                <Text style={[t.choiceText, o.kind === 'allow_once' && { color: '#fff' }, /reject/.test(o.kind) && { color: T.bad }]}>{o.label}</Text>
              </Pressable>
            ))}
          </View>
        )}
    </Step>
  );
}

/** Under the last item: the agent at work, or a new chat's first words. */
export function Tail({ meta, items, w }: { meta: Meta | null; items: Item[]; w: Words }) {
  if (!meta) { return null; }
  const isBusy = ['starting', 'running', 'permission'].includes(meta.state);
  if (!items.length && !isBusy) {
    return <Text style={[t.notice, { textAlign: 'center', marginTop: 24 }]}><Text style={{ fontWeight: '700', color: T.text }}>{meta.nickname}</Text>{'\n'}{say(w, 'ready', TOOL_NAMES[meta.account.tool] || meta.account.tool, meta.account.label)}</Text>;
  }
  if (!isBusy) { return null; }
  const key = meta.waking ? 'waking' : meta.state === 'starting' ? 'starting' : meta.state === 'permission' ? 'waiting' : 'working';
  const subs = items.filter((i) => i.kind === 'subagent' && i.state === 'running').length;
  return (
    <Text style={[t.notice, { color: meta.state === 'permission' ? T.warn : T.emberHi }]} accessibilityLiveRegion="polite">
      ✱ {say(w, key, meta.nickname)}{subs ? ' · ' + (subs === 1 ? say(w, 'subRunning1') : say(w, 'subRunning', subs)) : ''}
    </Text>
  );
}

const t = StyleSheet.create({
  body: { color: T.text, fontSize: 16, lineHeight: 23 },
  small: { fontSize: 13.5, lineHeight: 19 },
  meta: { color: T.dim, fontSize: 12 },
  bubble: { maxWidth: '88%', backgroundColor: T.card, borderRadius: 16, borderBottomRightRadius: 4, paddingHorizontal: 13, paddingVertical: 10, borderWidth: 1, borderColor: T.line },
  notice: { color: T.muted, fontSize: 13.5, lineHeight: 19 },
  step: { backgroundColor: T.raise, borderRadius: 10, borderWidth: 1, borderColor: T.line, borderLeftWidth: 3, padding: 10 },
  verb: { color: T.text, fontSize: 13.5, fontWeight: '700' },
  target: { color: T.muted, fontSize: 13.5, flexShrink: 1 },
  tag: { color: T.muted, fontSize: 11.5, borderWidth: 1, borderColor: T.line2, borderRadius: 8, paddingHorizontal: 6, paddingVertical: 1 },
  fail: { color: T.bad, fontSize: 12, fontWeight: '600' },
  io: { backgroundColor: T.bg, borderRadius: 8, borderWidth: 1, borderColor: T.line, padding: 8 },
  ioLabel: { color: T.dim, fontSize: 11, fontWeight: '700', letterSpacing: 0.6, marginBottom: 4 },
  mono: { fontFamily: MONO, fontSize: 12.5, lineHeight: 18, color: T.text },
  plan: { backgroundColor: T.raise, borderRadius: 10, borderWidth: 1, borderColor: T.line, padding: 10 },
  choice: { minHeight: 44, borderRadius: 11, borderWidth: 1, borderColor: T.line2, backgroundColor: T.card, alignItems: 'center', justifyContent: 'center', paddingHorizontal: 12 },
  choicePrimary: { backgroundColor: T.ember, borderColor: T.ember },
  choiceText: { color: T.text, fontSize: 15, fontWeight: '600' },
});
