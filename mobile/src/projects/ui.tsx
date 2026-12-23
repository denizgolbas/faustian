// The small parts of the project screens, as the drawings draw them (telefon.css, 10b, 10c, 10d):
// the header with its back arrow, the segmented control, status tags, Sırayla / Birlikte chips, the
// progress ring and bar, agent badges, cards and the big buttons. Local to the project screens
// until the shared ones (src/ui.tsx) have them.
import type { ReactNode } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, Text, View, type StyleProp, type TextStyle, type ViewStyle } from 'react-native';
import { router } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import type { StateKind } from './model';
import { C, MONO, PC, tint, z } from './theme';
import { PW } from './words';

export function Screen({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const insets = useSafeAreaInsets();
  return <View style={[{ flex: 1, backgroundColor: C.bg0, paddingTop: insets.top }, style]}>{children}</View>;
}

/** `‹ Title  [right]`: the drawings' header (.ttl with .back). */
export function Header({ title, right, small, onBack, testID }: { title?: string; right?: ReactNode; small?: boolean; onBack?: () => void; testID?: string }) {
  return (
    <View style={u.head}>
      <Pressable testID={testID || 'back'} accessibilityRole="button" accessibilityLabel="‹" hitSlop={12} onPress={onBack || (() => (router.canGoBack() ? router.back() : router.replace('/projeler')))}>
        <Text style={u.back}>‹</Text>
      </Pressable>
      <Text style={[u.headTitle, small && { fontSize: z(20) }]} numberOfLines={1}>{title || ''}</Text>
      {right}
    </View>
  );
}

/** The segmented control (.seg2). */
export function Seg<K extends string>({ items, on, onPick, style }: { items: { key: K; label: string }[]; on: K; onPick(k: K): void; style?: StyleProp<ViewStyle> }) {
  return (
    <View style={[u.seg, style]}>
      {items.map((it) => (
        <Pressable key={it.key} testID={`seg-${it.key}`} accessibilityRole="tab" accessibilityState={{ selected: on === it.key }} style={[u.segItem, on === it.key && u.segOn]} onPress={() => onPick(it.key)}>
          <Text style={[u.segText, on === it.key && { color: C.tx }]} numberOfLines={1}>{it.label}</Text>
        </Pressable>
      ))}
    </View>
  );
}

const TAG: Record<StateKind, { fg: string; bg: string; line?: string }> = {
  run: { fg: C.ok, bg: C.okSoft },
  you: { fg: C.wait, bg: C.waitSoft },
  rev: { fg: PC.revText, bg: PC.revSoft },
  ok: { fg: C.okInk, bg: C.ok },
  todo: { fg: C.tx3, bg: C.bg3 },
  lock: { fg: C.tx3, bg: 'transparent', line: C.line2 },
  drop: { fg: C.tx3, bg: C.bg3 },
  draft: { fg: C.wait, bg: C.waitSoft },
};

/** A status tag (.st): KABUL, ÇALIŞIYOR, İNCELEME, SENİ BEKLİYOR, SIRADA… */
export function Tag({ kind, text, long }: { kind: StateKind; text?: string; long?: boolean }) {
  const t = TAG[kind];
  return (
    <View style={[u.tag, { backgroundColor: t.bg }, t.line ? { borderWidth: 1, borderColor: t.line } : null]}>
      <Text style={[u.tagText, { color: t.fg }]} numberOfLines={1}>{text ?? (long ? PW.stateLong[kind] : PW.state[kind])}</Text>
    </View>
  );
}

/** A small tag of any colour: ember for a handover, amber for a change in a draft. */
export function SoftTag({ text, color, bg, style }: { text: string; color: string; bg: string; style?: StyleProp<ViewStyle> }) {
  return <View style={[u.tag, { backgroundColor: bg }, style]}><Text style={[u.tagText, { color }]} numberOfLines={1}>{text}</Text></View>;
}

/** Sırayla / Birlikte (.md2): the arrow alone, or with its word. */
export function Mode({ mode, word }: { mode: 'seq' | 'par'; word?: boolean }) {
  const seq = mode === 'seq';
  return (
    <View style={[u.md, { backgroundColor: seq ? C.seqSoft : C.sandSoft }]}>
      <Text style={[u.mdText, { color: seq ? C.seq : C.sand }]}>{word ? (seq ? PW.seqTag : PW.parTag) : seq ? '→' : '⇉'}</Text>
    </View>
  );
}

/** A progress ring (.mring), drawn as short ticks around a circle, coloured by share. */
export function Ring({ size, stroke, parts, children, track = C.bg4 }: { size: number; stroke: number; parts: { color: string; share: number }[]; children?: ReactNode; track?: string }) {
  const N = 64;
  const w = (Math.PI * (size - stroke)) / N + 1;
  let acc = 0;
  const edges = parts.map((p) => { acc += p.share; return { color: p.color, to: acc }; });
  return (
    <View style={{ width: size, height: size, alignItems: 'center', justifyContent: 'center' }}>
      {Array.from({ length: N }, (_, i) => {
        const at = (i + 0.5) / N;
        const color = edges.find((e) => at <= e.to + 1e-9)?.color || track;
        return (
          <View key={i} style={[StyleSheet.absoluteFill, { transform: [{ rotate: `${(i / N) * 360}deg` }] }]} pointerEvents="none">
            <View style={{ position: 'absolute', top: 0, left: (size - w) / 2, width: w, height: stroke, backgroundColor: color }} />
          </View>
        );
      })}
      {children}
    </View>
  );
}

/** A bar of parts (.ru2): accepted, in review, at work, waiting for you, to do. */
export function Bar({ sh, height = z(5), style }: { sh: { n: number; ok: number; rv: number; rn: number; yu: number; td: number }; height?: number; style?: StyleProp<ViewStyle> }) {
  const parts: [number, string][] = [[sh.ok, PC.barOk], [sh.rv, PC.barReview], [sh.rn, PC.barRun], [sh.yu, PC.barYou], [sh.td, PC.barTodo]];
  return (
    <View style={[{ flexDirection: 'row', height, borderRadius: height / 2, overflow: 'hidden', gap: 1.5 }, style]}>
      {sh.n ? parts.filter(([n]) => n > 0).map(([n, color], i) => <View key={i} style={{ flex: n, backgroundColor: color }} />) : <View style={{ flex: 1, backgroundColor: PC.barTodo }} />}
    </View>
  );
}

/** An agent's badge (.av): its initials on its colour. */
export function Badge({ text, color, size = z(16) }: { text: string; color: string; size?: number }) {
  return (
    <View style={{ width: size, height: size, borderRadius: size * 0.3, backgroundColor: tint(color, 0.16), borderWidth: 1, borderColor: tint(color, 0.45), alignItems: 'center', justifyContent: 'center' }}>
      <Text style={{ color, fontSize: size * 0.44, fontWeight: '700' }} numberOfLines={1}>{text}</Text>
    </View>
  );
}

const TOOL_MARK: Record<string, string> = { claude: '✳', codex: '◎', gemini: '✦', antigravity: '◆', grok: '✕', opencode: '◇', deepseek: '◈' };
/** A tool's mark in its colour, where the drawings put the tool's logo. */
export function ToolMark({ tool, color, size = z(12) }: { tool: string; color?: string; size?: number }) {
  return <Text style={{ color: color || C.violet, fontSize: size, lineHeight: size * 1.15, fontWeight: '700' }}>{TOOL_MARK[tool] || '●'}</Text>;
}

/** A group's tag (.grp / .gt): İŞ, KİŞİSEL. */
export function GroupTag({ name }: { name: string }) {
  if (!name) { return null; }
  return <View style={[u.md, { backgroundColor: PC.revSoft }]}><Text style={[u.mdText, { color: C.seq }]}>{name.toLocaleUpperCase('tr-TR')}</Text></View>;
}

export function Card({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  return <View style={[u.card, style]}>{children}</View>;
}

/** A card's small heading (.h4). */
export function H4({ children, note }: { children: ReactNode; note?: string }) {
  return (
    <View style={u.h4Row}>
      <Text style={u.h4}>{children}</Text>
      {note ? <Text style={u.h4Note}>{note}</Text> : null}
    </View>
  );
}

/** The big buttons (.bigbtn), the primary one in ember. */
export function Big({ title, onPress, primary, disabled, busy, testID, style }: { title: string; onPress(): void; primary?: boolean; disabled?: boolean; busy?: boolean; testID?: string; style?: StyleProp<ViewStyle> }) {
  return (
    <Pressable testID={testID} accessibilityRole="button" disabled={disabled || busy} onPress={onPress} style={({ pressed }) => [u.big, primary ? u.bigP : null, (pressed || disabled) && { opacity: 0.6 }, style]}>
      {busy ? <ActivityIndicator color={primary ? C.emberInk : C.tx} /> : <Text style={[u.bigText, primary && { color: C.emberInk }]} numberOfLines={1}>{title}</Text>}
    </Pressable>
  );
}

/** A plain note in the middle of a screen. */
export function Note({ text, children }: { text: string; children?: ReactNode }) {
  return (
    <View style={{ padding: z(24), alignItems: 'center' }}>
      <Text style={{ color: C.tx2, fontSize: z(13), lineHeight: z(19), textAlign: 'center' }}>{text}</Text>
      {children}
    </View>
  );
}

/** A criterion's box: ✓ met, ! not yet, an empty one when nobody said. */
export function Check({ met }: { met: boolean | null }) {
  const [fg, bg, ch] = met === true ? [C.ok, 'rgba(61,220,151,0.15)', '✓'] : met === false ? [C.wait, 'rgba(255,181,71,0.15)', '!'] : [C.tx3, C.bg3, ''];
  return <View style={[u.ck, { backgroundColor: bg }]}><Text style={{ color: fg, fontSize: z(10), fontWeight: '700' }}>{ch}</Text></View>;
}

export const mono: TextStyle = { fontFamily: MONO };

export const u = StyleSheet.create({
  head: { flexDirection: 'row', alignItems: 'center', gap: z(8), paddingHorizontal: z(16), paddingTop: z(6), paddingBottom: z(8) },
  back: { color: C.ember, fontSize: z(26), lineHeight: z(28), marginTop: -z(3) },
  headTitle: { flex: 1, color: C.tx, fontSize: z(21), fontWeight: '700', letterSpacing: -0.4 },
  seg: { flexDirection: 'row', marginHorizontal: z(14), marginBottom: z(10), padding: 3, borderRadius: z(11), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line },
  segItem: { flex: 1, alignItems: 'center', paddingVertical: z(5), borderRadius: z(8) },
  segOn: { backgroundColor: C.bg4 },
  segText: { color: C.tx2, fontSize: z(12.5) },
  tag: { paddingHorizontal: z(6), paddingVertical: 1.5, borderRadius: z(5), alignSelf: 'center' },
  tagText: { fontSize: z(10), fontWeight: '700', letterSpacing: 0.2 },
  md: { paddingHorizontal: z(5), borderRadius: z(4), paddingVertical: 1 },
  mdText: { fontSize: z(9.5), fontWeight: '700' },
  card: { marginHorizontal: z(12), marginBottom: z(8), borderRadius: z(18), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line, paddingVertical: z(12), paddingHorizontal: z(13) },
  h4Row: { flexDirection: 'row', alignItems: 'center', gap: z(6), marginBottom: z(8) },
  h4: { color: C.tx3, fontSize: z(10.5), fontWeight: '700', letterSpacing: 0.6, textTransform: 'uppercase' },
  h4Note: { color: C.tx3, fontSize: z(10.5) },
  big: { height: z(44), borderRadius: z(14), alignItems: 'center', justifyContent: 'center', backgroundColor: C.bg3, borderWidth: 1, borderColor: C.line2, paddingHorizontal: z(10) },
  bigP: { backgroundColor: C.ember, borderColor: 'transparent' },
  bigText: { color: C.tx, fontSize: z(13), fontWeight: '650' as TextStyle['fontWeight'] },
  ck: { width: z(17), height: z(17), borderRadius: z(5), alignItems: 'center', justifyContent: 'center', marginTop: 1 },
});
