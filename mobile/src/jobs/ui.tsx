// The drawn phone screens' small parts (docs/plans/redesign/telefon.css): titles, labels, grouped
// rows, cards, tags, bars, toggles and segments. Local to these screens until the shared ones
// (src/ui.tsx) take them over.
import type { ReactNode } from 'react';
import { Image, Pressable, StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';
import { router } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { D } from '../theme';
import { upper } from './words';

const LOGOS: Record<string, number> = {
  claude: require('../../assets/tools/claude.png'),
  codex: require('../../assets/tools/codex.png'),
  gemini: require('../../assets/tools/gemini.png'),
  antigravity: require('../../assets/tools/antigravity.png'),
  grok: require('../../assets/tools/grok.png'),
  opencode: require('../../assets/tools/opencode.png'),
  deepseek: require('../../assets/tools/deepseek.png'),
};

/** A tool's logo, or a small dot in the account's colour for a tool without one. */
export function ToolLogo({ tool, size = 14, color }: { tool: string; size?: number; color?: string }) {
  const src = LOGOS[tool];
  if (src) { return <Image source={src} style={{ width: size, height: size }} />; }
  return <View style={{ width: size * 0.7, height: size * 0.7, borderRadius: size, backgroundColor: color || D.tx3 }} />;
}

/** The screen under the status bar: the native header is hidden, the drawings draw their own. */
export function Screen({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const insets = useSafeAreaInsets();
  return <View style={[{ flex: 1, backgroundColor: D.bg0, paddingTop: insets.top }, style]}>{children}</View>;
}

/** A tab's big title ("İşler"), with something on its right. */
export function BigTitle({ title, right }: { title: string; right?: ReactNode }) {
  return (
    <View style={u.ttl}>
      <Text style={u.h2} accessibilityRole="header">{title}</Text>
      {right}
    </View>
  );
}

/** A detail screen's title with the ‹ back mark, and something on its right. */
export function BackTitle({ title, right, size = 21 }: { title: string; right?: ReactNode; size?: number }) {
  return (
    <View style={[u.ttl, { paddingBottom: 8 }]}>
      <Pressable accessibilityRole="button" accessibilityLabel="‹" hitSlop={14} onPress={() => (router.canGoBack() ? router.back() : router.replace('/'))}>
        <Text style={u.back}>‹</Text>
      </Pressable>
      <Text style={[u.h2, { fontSize: size, letterSpacing: -0.4 }]} numberOfLines={1} accessibilityRole="header">{title}</Text>
      {right}
    </View>
  );
}

/** A section's label in capitals ("BUGÜN"). */
export function Label({ children, style }: { children: string; style?: StyleProp<ViewStyle> }) {
  return <View style={[u.lbl, style]}><Text style={u.lblText}>{upper(children)}</Text></View>;
}

/** A card's own small heading ("SORMADAN YAPABİLİR"). */
export function H4({ children }: { children: string }) {
  return <Text style={u.h4}>{upper(children)}</Text>;
}

/** Rows in one rounded box. */
export function Group({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  return <View style={[u.grp, style]}>{children}</View>;
}

/** A row of a group: an icon box, a line and a smaller one under it, and its right side. */
export function Item({ icon, iconTone, title, sub, subColor, right, onPress, last, testID, dim }: {
  icon?: ReactNode; iconTone?: 'plain' | 'ember'; title: string; sub?: string; subColor?: string; right?: ReactNode; onPress?: () => void; last?: boolean; testID?: string; dim?: boolean;
}) {
  return (
    <Pressable testID={testID} accessibilityRole={onPress ? 'button' : undefined} disabled={!onPress} onPress={onPress} style={({ pressed }) => [u.mi, last && { borderBottomWidth: 0 }, pressed && { backgroundColor: D.bg3 }]}>
      {icon !== undefined ? <View style={[u.ic, iconTone === 'ember' ? { backgroundColor: D.emberSoft } : { backgroundColor: D.bg3 }]}>{typeof icon === 'string' ? <Text style={[u.icText, iconTone === 'ember' && { color: D.ember }]}>{icon}</Text> : icon}</View> : null}
      <View style={{ flex: 1, opacity: dim ? 0.5 : 1 }}>
        <Text style={u.miTitle} numberOfLines={1}>{title}</Text>
        {sub ? <Text style={[u.miSub, subColor ? { color: subColor } : null]} numberOfLines={2}>{sub}</Text> : null}
      </View>
      {right}
    </Pressable>
  );
}

/** The › at a row's end. */
export const Chevron = () => <Text style={u.chev}>›</Text>;

/** A rounded card. */
export function Card({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  return <View style={[u.card, style]}>{children}</View>;
}

export type Tone = 'run' | 'wait' | 'err' | 'ember' | 'info' | 'pink' | 'lilac' | 'plain';
const TONES: Record<Tone, [string, string]> = {
  run: [D.ok, D.okSoft], wait: [D.wait, D.waitSoft], err: [D.err, D.errSoft], ember: [D.ember, D.emberSoft],
  info: [D.info, D.infoSoft], pink: [D.pink, D.pinkSoft], lilac: [D.lilac, D.lilacSoft], plain: [D.tx3, D.bg3],
};

/** A small tag in capitals ("BAĞLI", "EN BOŞ"). */
export function Tag({ text, tone = 'run', size = 10 }: { text: string; tone?: Tone; size?: number }) {
  const [fg, bg] = TONES[tone];
  return <View style={[u.tag, { backgroundColor: bg }]}><Text style={[u.tagText, { color: fg, fontSize: size }]}>{upper(text)}</Text></View>;
}

/** A thin bar filled to a share. */
export function Bar({ percent, color, height = 5, style }: { percent: number; color: string; height?: number; style?: StyleProp<ViewStyle> }) {
  return (
    <View style={[{ height, borderRadius: height, backgroundColor: D.bg4, overflow: 'hidden' }, style]}>
      <View style={{ width: `${Math.max(0, Math.min(100, percent))}%`, height: '100%', borderRadius: height, backgroundColor: color }} />
    </View>
  );
}

/** An on/off switch as the drawings draw it. */
export function Toggle({ on, onPress, disabled, testID }: { on: boolean; onPress?: () => void; disabled?: boolean; testID?: string }) {
  return (
    <Pressable testID={testID} accessibilityRole="switch" accessibilityState={{ checked: on, disabled: !!disabled }} disabled={disabled || !onPress} onPress={onPress} hitSlop={8}
      style={[u.tg, on && { backgroundColor: D.ok }, disabled && { opacity: 0.45 }]}>
      <View style={[u.knob, on ? { right: 2, backgroundColor: '#fff' } : { left: 2 }]} />
    </Pressable>
  );
}

/** Choices side by side in one box ("Bugün · 7 gün · 30 gün"). */
export function Segments<K extends string>({ items, value, onChange, style }: { items: { key: K; label: string }[]; value: K; onChange(k: K): void; style?: StyleProp<ViewStyle> }) {
  return (
    <View style={[u.seg, style]}>
      {items.map((it) => (
        <Pressable key={it.key} accessibilityRole="button" accessibilityState={{ selected: it.key === value }} onPress={() => onChange(it.key)} style={[u.segItem, it.key === value && { backgroundColor: D.bg4 }]}>
          <Text style={[u.segText, it.key === value && { color: D.tx }]}>{it.label}</Text>
        </Pressable>
      ))}
    </View>
  );
}

/** A plain line of text where a part has nothing to show yet, or cannot. */
export function Note({ children, style }: { children: string; style?: StyleProp<ViewStyle> }) {
  return <View style={[{ paddingHorizontal: 18, paddingVertical: 8 }, style]}><Text style={u.note}>{children}</Text></View>;
}

export const u = StyleSheet.create({
  ttl: { flexDirection: 'row', alignItems: 'center', gap: 8, paddingTop: 6, paddingHorizontal: 16, paddingBottom: 10 },
  h2: { flex: 1, color: D.tx, fontSize: 26, fontWeight: '700', letterSpacing: -0.65 },
  back: { color: D.ember, fontSize: 26, lineHeight: 28, marginTop: -2, paddingRight: 4 },
  lbl: { paddingTop: 8, paddingHorizontal: 18, paddingBottom: 6, flexDirection: 'row', alignItems: 'center', gap: 6 },
  lblText: { color: D.tx3, fontSize: 11, fontWeight: '600', letterSpacing: 0.66 },
  h4: { color: D.tx3, fontSize: 10.5, fontWeight: '700', letterSpacing: 0.63, marginBottom: 8 },
  grp: { marginHorizontal: 12, marginBottom: 10, borderRadius: 16, backgroundColor: D.bg2, borderWidth: 1, borderColor: D.line, overflow: 'hidden' },
  mi: { flexDirection: 'row', alignItems: 'center', gap: 10, paddingVertical: 10, paddingHorizontal: 12, borderBottomWidth: 1, borderBottomColor: D.line3 },
  ic: { width: 30, height: 30, borderRadius: 9, alignItems: 'center', justifyContent: 'center' },
  icText: { color: D.tx, fontSize: 14 },
  miTitle: { color: D.tx, fontSize: 13.5 },
  miSub: { color: D.tx3, fontSize: 11.5, marginTop: 2 },
  chev: { color: D.tx3, fontSize: 15 },
  card: { marginHorizontal: 12, marginBottom: 8, borderRadius: 18, backgroundColor: D.bg2, borderWidth: 1, borderColor: D.line, paddingVertical: 12, paddingHorizontal: 13 },
  tag: { borderRadius: 5, paddingHorizontal: 6, paddingVertical: 1.5, alignSelf: 'center' },
  tagText: { fontWeight: '700', letterSpacing: 0.3 },
  tg: { width: 40, height: 24, borderRadius: 12, backgroundColor: D.bg4 },
  knob: { position: 'absolute', top: 2, width: 20, height: 20, borderRadius: 10, backgroundColor: D.toggleOff },
  seg: { flexDirection: 'row', marginHorizontal: 14, marginBottom: 10, padding: 3, borderRadius: 11, backgroundColor: D.bg2, borderWidth: 1, borderColor: D.line },
  segItem: { flex: 1, alignItems: 'center', paddingVertical: 6, borderRadius: 8 },
  segText: { color: D.tx2, fontSize: 12.5 },
  note: { color: D.tx3, fontSize: 12, lineHeight: 17 },
  mono: { fontFamily: D.mono },
});
