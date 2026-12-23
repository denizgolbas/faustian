// Small shared pieces of the screens.
import type { ReactNode } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, Text, View, type ViewStyle } from 'react-native';
import { LOCALE } from './i18n';
import { C, T, tint, z } from './theme';

export function Button({ title, onPress, kind = 'primary', disabled, testID }: { title: string; onPress(): void; kind?: 'primary' | 'plain' | 'danger'; disabled?: boolean; testID?: string }) {
  return (
    <Pressable
      accessibilityRole="button"
      testID={testID}
      onPress={onPress}
      disabled={disabled}
      style={({ pressed }) => [s.button, kind === 'primary' ? s.primary : kind === 'danger' ? s.danger : s.plain, (pressed || disabled) && { opacity: 0.6 }]}
    >
      <Text style={[s.buttonText, kind === 'primary' && { color: '#fff' }, kind === 'danger' && { color: T.bad }]}>{title}</Text>
    </Pressable>
  );
}

export function Center({ children, style }: { children: ReactNode; style?: ViewStyle }) {
  return <View style={[s.center, style]}>{children}</View>;
}

export function Spinner({ label }: { label?: string }) {
  return (
    <Center>
      <ActivityIndicator color={T.emberHi} />
      {label ? <Text style={[s.note, { marginTop: 12 }]}>{label}</Text> : null}
    </Center>
  );
}

export function Dot({ color }: { color: string }) {
  return <View style={[s.dot, { backgroundColor: color }]} />;
}

export const stateColor = (state: string) => (state === 'permission' ? T.warn : state === 'running' || state === 'starting' ? T.ok : state === 'error' ? T.bad : T.dim);

export const s = StyleSheet.create({
  screen: { flex: 1, backgroundColor: T.bg },
  center: { flex: 1, alignItems: 'center', justifyContent: 'center', padding: 24, backgroundColor: T.bg },
  title: { color: T.text, fontSize: 26, fontWeight: '700', textAlign: 'center' },
  h2: { color: T.text, fontSize: 20, fontWeight: '700' },
  body: { color: T.text, fontSize: 16, lineHeight: 23 },
  note: { color: T.muted, fontSize: 14, lineHeight: 20, textAlign: 'center' },
  button: { minHeight: 50, borderRadius: 14, paddingHorizontal: 18, alignItems: 'center', justifyContent: 'center', alignSelf: 'stretch', marginTop: 12 },
  primary: { backgroundColor: T.ember },
  plain: { borderWidth: 1, borderColor: T.line2, backgroundColor: T.card },
  danger: { borderWidth: 1, borderColor: T.line2 },
  buttonText: { color: T.text, fontSize: 16, fontWeight: '600' },
  dot: { width: 9, height: 9, borderRadius: 5 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16, paddingVertical: 14, borderBottomWidth: StyleSheet.hairlineWidth, borderBottomColor: T.line2 },
  input: { alignSelf: 'stretch', minHeight: 48, borderRadius: 12, borderWidth: 1, borderColor: T.line2, backgroundColor: T.raise, color: T.text, paddingHorizontal: 14, fontSize: 15, marginTop: 12 },
  code: { color: T.text, fontSize: 44, fontWeight: '700', letterSpacing: 6, marginVertical: 18, fontVariant: ['tabular-nums'] },
});

// ---- The redesign's shared parts (docs/plans/redesign/telefon.css, faustian.css) ----

/** Two letters for an agent's square: the first letters of two words, or the first two letters. */
export function initials(name: string): string {
  const words = String(name || '').trim().split(/\s+/).filter(Boolean);
  if (!words.length) { return '?'; }
  const two = words.length > 1 ? words[0][0] + words[1][0] : words[0].slice(0, 2);
  return two.toLocaleUpperCase(LOCALE);
}

/** Each tool's mark on an agent's square, drawn as a letter or sign in the tool's colour. */
const TOOL_MARK: Record<string, [string, string]> = {
  claude: ['✳', '#d97757'], codex: ['◎', '#e8e8ee'], gemini: ['✦', '#4f8cfa'], antigravity: ['Λ', '#6ea8fe'],
  grok: ['ⵣ', '#c2c8d0'], opencode: ['▣', '#fab283'], deepseek: ['◗', '#4d6bfe'],
};

const AV = { md: { box: 34, r: 10, font: 12, tool: 16 }, sm: { box: 26, r: 8, font: 10.5, tool: 13 }, xs: { box: 20, r: 6, font: 9, tool: 0 } };

/** An agent's square (.av): its initials in its account colour, its tool's mark at the corner. */
export function Avatar({ name, color, tool, size = 'md' }: { name: string; color?: string | null; tool?: string; size?: keyof typeof AV }) {
  const d = AV[size];
  const c = color || C.violet;
  const mark = tool && d.tool ? TOOL_MARK[tool] : undefined;
  return (
    <View style={{ width: z(d.box), height: z(d.box), borderRadius: z(d.r), backgroundColor: tint(c, 0.16), borderWidth: 1, borderColor: tint(c, 0.35), alignItems: 'center', justifyContent: 'center' }}>
      <Text style={{ color: c, fontSize: z(d.font), fontWeight: '600' }} allowFontScaling={false}>{initials(name)}</Text>
      {mark ? (
        <View style={{ position: 'absolute', right: -z(d.tool / 4), bottom: -z(d.tool / 4), width: z(d.tool), height: z(d.tool), borderRadius: z(5), backgroundColor: C.bg1, borderWidth: 2, borderColor: C.bg1, alignItems: 'center', justifyContent: 'center' }}>
          <Text style={{ color: mark[1], fontSize: z(d.tool * 0.62), lineHeight: z(d.tool * 0.8) }} allowFontScaling={false}>{mark[0]}</Text>
        </View>
      ) : null}
    </View>
  );
}

export type Tone = 'run' | 'wait' | 'idle' | 'ember' | 'err' | 'info' | 'lilac' | 'sand';
const TONE: Record<Tone, [string, string]> = {
  run: [C.ok, C.okSoft], wait: [C.wait, C.waitSoft], idle: [C.tx3, C.bg3], ember: [C.ember, C.emberSoft], err: [C.err, C.errSoft],
  info: [C.seq, 'rgba(110,168,254,0.13)'], lilac: [C.lilac, C.lilacTag], sand: [C.sand, C.sandSoft],
};

/** A small upper-case word on a tinted ground (.tag, .st, .g-via). */
export function Tag({ text, tone, small }: { text: string; tone: Tone; small?: boolean }) {
  const [fg, bg] = TONE[tone];
  return <Text allowFontScaling={false} style={{ color: fg, backgroundColor: bg, fontSize: z(small ? 9 : 10.5), fontWeight: small ? '700' : '600', letterSpacing: 0.3, paddingHorizontal: z(small ? 5 : 6), paddingVertical: z(1), borderRadius: z(small ? 4 : 5), overflow: 'hidden' }}>{text.toLocaleUpperCase(LOCALE)}</Text>;
}

/** A state's dot (.dot): green with a glow while working, amber while waiting, grey, red. */
export function StateDot({ tone, size = 7 }: { tone: 'run' | 'wait' | 'idle' | 'err'; size?: number }) {
  const color = tone === 'run' ? C.ok : tone === 'wait' ? C.wait : tone === 'err' ? C.err : C.idle;
  const glow = tone === 'run' || tone === 'wait';
  return (
    <View style={{ width: z(size), height: z(size), borderRadius: z(size), backgroundColor: color, ...(glow ? { shadowColor: color, shadowOpacity: 0.8, shadowRadius: 5, shadowOffset: { width: 0, height: 0 } } : {}) }} />
  );
}

/** A screen's big title (.ttl h2), with what goes at its right. */
export function ScreenTitle({ title, right, size = 26 }: { title: string; right?: ReactNode; size?: number }) {
  return (
    <View style={u.ttl}>
      <Text accessibilityRole="header" style={[u.ttlText, { fontSize: z(size) }]} numberOfLines={1}>{title}</Text>
      {right}
    </View>
  );
}

/** A section's upper-case label (.lbl), with an amber count or a plain one. */
export function SectionLabel({ text, count, plainCount, color }: { text: string; count?: number; plainCount?: number; color?: string }) {
  return (
    <View style={u.lbl}>
      <Text style={[u.lblText, color ? { color } : null]}>{text.toLocaleUpperCase(LOCALE)}{plainCount !== undefined ? ` · ${plainCount}` : ''}</Text>
      {count ? <Text style={u.lblCount}>{count}</Text> : null}
    </View>
  );
}

/** The drawings' big button (.bigbtn): ember for the one primary action, grey for the others. */
export function BigButton({ title, onPress, primary, testID, disabled, style }: { title: string; onPress(): void; primary?: boolean; testID?: string; disabled?: boolean; style?: ViewStyle }) {
  return (
    <Pressable testID={testID} accessibilityRole="button" disabled={disabled} onPress={onPress} style={({ pressed }) => [u.big, primary ? u.bigP : null, (pressed || disabled) && { opacity: 0.7 }, style]}>
      <Text style={[u.bigText, primary && { color: C.emberInk }]}>{title}</Text>
    </Pressable>
  );
}

/** Two answers side by side (.bb, .acts3): the second is the primary one. */
export function ActionPair({ left, right, height = 38 }: { left: { title: string; onPress(): void; testID?: string }; right: { title: string; onPress(): void; testID?: string }; height?: number }) {
  return (
    <View style={u.pair}>
      {[left, right].map((a, i) => (
        <Pressable key={i} testID={a.testID} accessibilityRole="button" onPress={a.onPress} style={({ pressed }) => [u.pairBtn, { height: z(height) }, i === 1 && u.bigP, pressed && { opacity: 0.7 }]}>
          <Text style={[u.pairText, i === 1 && { color: C.emberInk }]} numberOfLines={1}>{a.title}</Text>
        </Pressable>
      ))}
    </View>
  );
}

/** A rounded group of rows (.grp2). */
export function Group({ children, style }: { children: ReactNode; style?: ViewStyle }) {
  return <View style={[u.group, style]}>{children}</View>;
}

/** A row of a group (.rowi): a sign, a title with a line under it, and what goes at its right. */
export function GroupRow({ icon, title, sub, right, onPress, last, testID }: { icon?: ReactNode; title: ReactNode; sub?: ReactNode; right?: ReactNode; onPress?(): void; last?: boolean; testID?: string }) {
  return (
    <Pressable testID={testID} disabled={!onPress} accessibilityRole={onPress ? 'button' : undefined} onPress={onPress} style={({ pressed }) => [u.row, last && { borderBottomWidth: 0 }, pressed && { backgroundColor: C.bg3 }]}>
      {typeof icon === 'string' ? <Text style={u.rowIcon}>{icon}</Text> : icon}
      <View style={{ flex: 1, minWidth: 0 }}>
        {typeof title === 'string' ? <Text style={u.rowTitle} numberOfLines={1}>{title}</Text> : title}
        {typeof sub === 'string' ? <Text style={u.rowSub} numberOfLines={1}>{sub}</Text> : sub}
      </View>
      {right === undefined && onPress ? <Text style={u.chev}>›</Text> : right}
    </Pressable>
  );
}

/** A thin strip over a list or a composer (.offbar, .queued, .g-strip): lilac, or amber while reconnecting. */
export function Strip({ children, tone = 'lilac', icon, onPress, testID }: { children: ReactNode; tone?: 'lilac' | 'wait'; icon?: string; onPress?(): void; testID?: string }) {
  const wait = tone === 'wait';
  return (
    <Pressable testID={testID} disabled={!onPress} onPress={onPress} accessibilityRole={onPress ? 'button' : undefined} style={[u.strip, wait ? u.stripWait : null]}>
      {wait ? <View style={u.stripDot} /> : <Text style={{ color: C.lilac, fontSize: z(12) }}>{icon || '⇄'}</Text>}
      <Text style={[u.stripText, wait && { color: C.wait }]}>{children}</Text>
      {onPress ? <Text style={u.chev}>›</Text> : null}
    </Pressable>
  );
}

/** What went wrong or is full, and what to do in one tap (.state): red, amber or lilac. */
export function StateCard({ tone, icon, title, text, left, right, testID }: { tone: 'err' | 'wait' | 'lilac'; icon: string; title: string; text?: string; left?: { title: string; onPress(): void }; right?: { title: string; onPress(): void }; testID?: string }) {
  const [fg, bg] = TONE[tone];
  const line = tone === 'err' ? C.errLine : tone === 'wait' ? 'rgba(255,181,71,0.3)' : 'rgba(196,181,253,0.3)';
  return (
    <View testID={testID} style={[u.state, { borderColor: line }]}>
      <View style={{ flexDirection: 'row', gap: z(10), alignItems: 'flex-start' }}>
        <View style={[u.stateIc, { backgroundColor: bg }]}><Text style={{ color: fg, fontSize: z(15), fontWeight: '600' }}>{icon}</Text></View>
        <View style={{ flex: 1 }}>
          <Text style={u.stateTitle}>{title}</Text>
          {text ? <Text style={u.stateText}>{text}</Text> : null}
        </View>
      </View>
      {left && right ? <View style={{ marginTop: z(10) }}><ActionPair left={left} right={right} height={36} /></View> : null}
      {!left && right ? <View style={{ marginTop: z(10) }}><BigButton primary title={right.title} onPress={right.onPress} style={{ height: z(36) }} /></View> : null}
    </View>
  );
}

const u = StyleSheet.create({
  ttl: { flexDirection: 'row', alignItems: 'center', gap: z(8), paddingHorizontal: z(16), paddingTop: z(6), paddingBottom: z(10) },
  ttlText: { flex: 1, color: C.tx, fontWeight: '700', letterSpacing: -0.6 },
  lbl: { flexDirection: 'row', alignItems: 'center', gap: z(6), paddingHorizontal: z(18), paddingTop: z(8), paddingBottom: z(6) },
  lblText: { color: C.tx3, fontSize: z(11), fontWeight: '600', letterSpacing: 0.8 },
  lblCount: { color: C.waitInk, backgroundColor: C.wait, fontSize: z(10), fontWeight: '700', borderRadius: z(8), overflow: 'hidden', paddingHorizontal: z(5), minWidth: z(15), textAlign: 'center' },
  big: { height: z(44), borderRadius: z(14), alignItems: 'center', justifyContent: 'center', backgroundColor: C.bg3, borderWidth: 1, borderColor: C.line2, paddingHorizontal: z(12) },
  bigP: { backgroundColor: C.emberBtn, borderColor: 'transparent' },
  bigText: { color: C.tx, fontSize: z(14.5), fontWeight: '600' },
  pair: { flexDirection: 'row', gap: z(6) },
  pairBtn: { flex: 1, borderRadius: z(12), alignItems: 'center', justifyContent: 'center', backgroundColor: C.bg3, borderWidth: 1, borderColor: C.line2, paddingHorizontal: z(6) },
  pairText: { color: C.tx, fontSize: z(13.5), fontWeight: '600' },
  group: { marginHorizontal: z(12), marginBottom: z(10), borderRadius: z(16), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line, overflow: 'hidden' },
  row: { flexDirection: 'row', alignItems: 'center', gap: z(10), paddingHorizontal: z(12), paddingVertical: z(10), borderBottomWidth: 1, borderBottomColor: C.hair },
  rowIcon: { color: C.tx2, fontSize: z(13), width: z(14), textAlign: 'center' },
  rowTitle: { color: C.tx, fontSize: z(13.5) },
  rowSub: { color: C.tx3, fontSize: z(11.5), marginTop: z(1) },
  chev: { color: C.tx3, fontSize: z(16) },
  strip: { flexDirection: 'row', alignItems: 'center', gap: z(8), marginHorizontal: z(12), marginBottom: z(8), paddingHorizontal: z(11), paddingVertical: z(8), borderRadius: z(12), backgroundColor: C.lilacSoft, borderWidth: 1, borderColor: C.lilacLine },
  stripWait: { marginHorizontal: z(10), minHeight: z(28), paddingVertical: z(5), borderRadius: z(10), backgroundColor: 'rgba(255,181,71,0.08)', borderColor: 'rgba(255,181,71,0.22)' },
  stripDot: { width: z(6), height: z(6), borderRadius: z(3), backgroundColor: C.wait, shadowColor: C.wait, shadowOpacity: 0.9, shadowRadius: 4, shadowOffset: { width: 0, height: 0 } },
  stripText: { flex: 1, color: C.tx2, fontSize: z(12), lineHeight: z(16.5) },
  state: { marginHorizontal: z(12), marginBottom: z(8), borderRadius: z(18), padding: z(12), borderWidth: 1, backgroundColor: C.bg2 },
  stateIc: { width: z(32), height: z(32), borderRadius: z(10), alignItems: 'center', justifyContent: 'center' },
  stateTitle: { color: C.tx, fontSize: z(13.5), fontWeight: '600' },
  stateText: { color: C.tx2, fontSize: z(12), lineHeight: z(17.5), marginTop: z(2) },
});
