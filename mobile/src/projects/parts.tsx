// Direction B's parts for the project screens (b.css): Card, Button, Avatar, Section, Row, Group and
// Bar with the names and props the shared set in src/b/ is to have, kept here until it lands; then
// these become re-exports. Plus the parts only these screens draw: the glass round button, the
// pill, the progress ring, the step segments, the top bar and the action bar at the bottom.
import { Children, createContext, isValidElement, useContext, useEffect, useState, type ReactNode } from 'react';
import { ActionSheetIOS, ActivityIndicator, Alert, Image, Keyboard, Platform, Pressable, StyleSheet, Text, View, type StyleProp, type ViewStyle } from 'react-native';
import { router } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { EMBER, HEIGHT, RADIUS, SPACE, TYPE, usePalette, type Palette } from '../b/tokens';
import { Icon, type IconName } from './icons';

// ------------------------------------------------------------------ colours

const rgb = (hex: string): [number, number, number] | null => {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) { return null; }
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};

/** A colour at an opacity: `alpha('#ff6a3d', 0.2)`. */
export function alpha(hex: string, a: number): string {
  const c = rgb(hex);
  return c ? `rgba(${c[0]},${c[1]},${c[2]},${a})` : hex;
}

/** `t` of a colour over a solid ground (b.css color-mix). */
export function mix(hex: string, ground: string, t: number): string {
  const a = rgb(hex);
  const b = rgb(ground);
  if (!a || !b) { return ground; }
  const v = (i: number) => Math.round(a[i] * t + b[i] * (1 - t));
  return `rgb(${v(0)},${v(1)},${v(2)})`;
}

/** The account colour of B's four nearest an account's own colour (by hue), in this theme. */
export function accent(hex: string | null | undefined, pal: Palette): string {
  const c = rgb(hex || '');
  if (!c) { return pal.accounts.violet; }
  const [r, g, b] = c.map((x) => x / 255);
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  let h = 0;
  if (d) { h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4; }
  h = (h * 60 + 360) % 360;
  const hues: [keyof Palette['accounts'], number][] = [['violet', 258], ['teal', 172], ['blue', 217], ['pink', 330]];
  const dist = (x: number) => Math.min(Math.abs(x - h), 360 - Math.abs(x - h));
  return pal.accounts[hues.reduce((a, x) => (dist(x[1]) < dist(a[1]) ? x : a))[0]];
}

// ------------------------------------------------------------------ the shared set's names

/** A raised surface (.card): radius 26, padding 20, a hairline and a soft shadow. */
export function Card({ children, onPress, onLongPress, padding = SPACE.cardPad, style, testID }: {
  children: ReactNode; tone?: 'hero' | 'err'; onPress?: () => void; onLongPress?: () => void; padding?: number; style?: StyleProp<ViewStyle>; testID?: string;
}) {
  const pal = usePalette();
  const look = [k.card, { padding, backgroundColor: pal.s1, borderColor: pal.hair, shadowOpacity: pal.dark ? 0.5 : 0.1 }, style];
  if (!onPress) { return <View style={look} testID={testID}>{children}</View>; }
  return <Pressable testID={testID} accessibilityRole="button" onPress={onPress} onLongPress={onLongPress} style={({ pressed }) => [look, pressed && { opacity: 0.86 }]}>{children}</Pressable>;
}

export type ButtonKind = 'primary' | 'plain' | 'ghost' | 'line' | 'danger';
export type ButtonSize = 'md' | 'wide' | 'sm';

/** A button (.btn): 52 tall; 'wide' is a sheet's 56, 'sm' 44. Ember only for `primary`. */
export function Button({ title, onPress, kind = 'plain', size = 'md', icon, disabled, loading, style, testID }: {
  title: string; onPress?: () => void; kind?: ButtonKind; size?: ButtonSize; icon?: IconName; disabled?: boolean; loading?: boolean; style?: StyleProp<ViewStyle>; testID?: string;
}) {
  const pal = usePalette();
  const h = size === 'wide' ? HEIGHT.sheetButton : size === 'sm' ? HEIGHT.buttonSm : HEIGHT.button;
  const r = size === 'wide' ? 19 : size === 'sm' ? RADIUS.buttonSm : RADIUS.button;
  const pri = kind === 'primary';
  const color = pri ? EMBER.on : kind === 'danger' ? pal.err : kind === 'ghost' ? pal.tx2 : pal.tx;
  return (
    <Pressable
      testID={testID}
      accessibilityRole="button"
      accessibilityState={{ disabled: !!disabled || !!loading }}
      disabled={disabled || loading}
      onPress={onPress}
      style={({ pressed }) => [
        k.btn,
        { height: h, borderRadius: r, paddingHorizontal: size === 'sm' ? 18 : 20, backgroundColor: pri ? EMBER.base : kind === 'ghost' || kind === 'line' ? 'transparent' : pal.s3 },
        kind === 'line' && { borderWidth: 1.5, borderColor: pal.hair2 },
        pri && { backgroundImage: `linear-gradient(180deg, ${EMBER.hi}, ${EMBER.base})` },
        pri && k.ember,
        (pressed || disabled) && { opacity: disabled ? 0.45 : 0.85 },
        style,
      ]}
    >
      {loading ? <ActivityIndicator color={color} /> : (
        <>
          {icon ? <Icon name={icon} color={color} size={20} /> : null}
          <Text style={[k.btnText, { color, fontSize: size === 'sm' ? 16 : 17 }]} numberOfLines={1}>{title}</Text>
        </>
      )}
    </Pressable>
  );
}

const TOOLS: Record<string, number> = {
  claude: require('../../assets/tools/claude.png'),
  codex: require('../../assets/tools/codex.png'),
  gemini: require('../../assets/tools/gemini.png'),
  antigravity: require('../../assets/tools/antigravity.png'),
  deepseek: require('../../assets/tools/deepseek.png'),
  grok: require('../../assets/tools/grok.png'),
  opencode: require('../../assets/tools/opencode.png'),
};
const AV = { s: { box: 32, r: 11, font: 15, badge: 16, pad: 2.5, off: 4 }, m: { box: 44, r: 15, font: 19, badge: 21, pad: 3.5, off: 5 }, l: { box: 56, r: 19, font: 24, badge: 24, pad: 3.5, off: 5 } };

/**
 * An agent (.av): one initial in its account colour on a tinted squircle, its tool's logo as a
 * badge. `color` is the account's own colour; it is drawn as the nearest of B's four. `ring` is
 * the colour of the gap around it in a stack.
 */
export function Avatar({ name, color, tool, size = 'm', ring }: { name: string; color?: string | null; tool?: string | null; size?: 's' | 'm' | 'l'; ring?: string }) {
  const pal = usePalette();
  const d = AV[size];
  const c = accent(color, pal);
  const logo = tool ? TOOLS[tool] : undefined;
  return (
    <View style={[{ width: d.box, height: d.box, borderRadius: d.r, backgroundColor: mix(c, pal.s2, 0.17), borderWidth: 1, borderColor: alpha(c, 0.28), alignItems: 'center', justifyContent: 'center' }, ring ? { borderWidth: 2.5, borderColor: ring, width: d.box + 5, height: d.box + 5, borderRadius: d.r + 2.5 } : null]}>
      <Text allowFontScaling={false} style={{ color: c, fontSize: d.font, fontWeight: '700', fontFamily: TYPE.d1.fontFamily }}>{(String(name || '?').trim()[0] || '?').toLocaleUpperCase('tr-TR')}</Text>
      {logo ? (
        <View style={{ position: 'absolute', right: -d.off, bottom: -d.off, width: d.badge, height: d.badge, borderRadius: size === 's' ? 6 : 8, padding: d.pad, backgroundColor: pal.dark ? '#101013' : '#ffffff', borderWidth: 2, borderColor: pal.s1 }}>
          <Image source={logo} style={{ width: '100%', height: '100%' }} resizeMode="contain" />
        </View>
      ) : null}
    </View>
  );
}

/**
 * A section's heading (.sh): 20 pt rounded, a small action on the right. `right` (this folder's
 * own) puts something else there: the review's counts.
 */
export function Section({ title, action, right, style }: { title: string; action?: { title: string; onPress: () => void }; right?: ReactNode; style?: StyleProp<ViewStyle> }) {
  const pal = usePalette();
  return (
    <View style={[k.sh, style]}>
      <Text style={[TYPE.section, { color: pal.tx }]} accessibilityRole="header">{title}</Text>
      {action ? <Pressable hitSlop={12} accessibilityRole="button" onPress={action.onPress}><Text style={[k.shRight, { color: pal.tx2 }]}>{action.title}</Text></Pressable> : right}
    </View>
  );
}

/** What a row needs from its group: whether a line goes above it, and where the line starts. */
const GroupCtx = createContext<{ first: boolean; inset: number }>({ first: true, inset: 62 });

/** A grouped list (.list): radius 22, rows split by hairlines; `flat` rows' lines start at the left. */
export function Group({ children, flat, style }: { children: ReactNode; header?: string; footer?: string; flat?: boolean; style?: StyleProp<ViewStyle> }) {
  const pal = usePalette();
  const rows = Children.toArray(children).filter(isValidElement);
  return (
    <View style={[k.group, { backgroundColor: pal.s1, borderColor: pal.hair }, style]}>
      {rows.map((row, i) => <GroupCtx.Provider key={row.key ?? i} value={{ first: i === 0, inset: flat ? 16 : 62 }}>{row}</GroupCtx.Provider>)}
    </View>
  );
}

/**
 * A row of a group with room for what these screens say (a criterion and its evidence, a file and
 * its counts): the title and second line wrap to two lines, the second line may take a colour.
 */
export function ItemRow({ leading, title, sub, subColor, titleColor, right, onPress, chevron, testID }: {
  leading?: ReactNode; title: string; sub?: string; subColor?: string; titleColor?: string; right?: ReactNode; onPress?: () => void; chevron?: boolean; testID?: string;
}) {
  const pal = usePalette();
  const place = useContext(GroupCtx);
  const body = (
    <>
      {place.first ? null : <View style={[k.hair, { left: place.inset, backgroundColor: pal.hair }]} />}
      {leading}
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={[TYPE.co, { color: titleColor || pal.tx }]} numberOfLines={2}>{title}</Text>
        {sub ? <Text style={[k.rowSub, { color: subColor || pal.tx3 }]} numberOfLines={2}>{sub}</Text> : null}
      </View>
      {right}
      {chevron ? <Icon name="chev-r" color={pal.tx3} size={18} /> : null}
    </>
  );
  if (!onPress) { return <View style={k.row} testID={testID}>{body}</View>; }
  return <Pressable testID={testID} accessibilityRole="button" onPress={onPress} style={({ pressed }) => [k.row, pressed && { backgroundColor: pal.hair }]}>{body}</Pressable>;
}

/** A progress bar (.bar): `value` 0 to 1; it fills the width it is given. */
export function Bar({ value, color, thin }: { value: number; color?: string; thin?: boolean }) {
  const pal = usePalette();
  const h = thin ? 5 : 8;
  return (
    <View style={{ height: h, borderRadius: h / 2, backgroundColor: pal.s3, overflow: 'hidden' }}>
      <View style={{ width: `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`, height: h, borderRadius: h / 2, backgroundColor: color || pal.ok }} />
    </View>
  );
}

// ------------------------------------------------------------------ parts of these screens

/** The round glass button of the top bars (.gb). */
export function GlassButton({ icon, onPress, label, testID }: { icon: IconName; onPress?: () => void; label: string; testID?: string }) {
  const pal = usePalette();
  return (
    <Pressable testID={testID} accessibilityRole="button" accessibilityLabel={label} hitSlop={6} onPress={onPress}
      style={({ pressed }) => [k.gb, { backgroundColor: pal.dark ? '#1c1c20' : '#ffffff', borderColor: pal.glassLine }, pressed && { opacity: 0.7 }]}>
      <Icon name={icon} color={pal.tx} size={icon === 'search' ? 20 : 24} />
    </Pressable>
  );
}

/** A small rounded label (.pill): `tone` wait, ok, err or plain. */
export function Pill({ text, tone = 'plain', icon }: { text: string; icon?: IconName; tone?: 'wait' | 'err' | 'ok' | 'plain' }) {
  const pal = usePalette();
  const c = tone === 'wait' ? pal.wait : tone === 'ok' ? pal.ok : tone === 'err' ? pal.err : pal.tx2;
  const bg = tone === 'plain' ? pal.s3 : alpha(tone === 'wait' ? (pal.dark ? '#ffb547' : '#c77a00') : c, pal.dark ? 0.14 : 0.1);
  return (
    <View style={[k.pill, { backgroundColor: bg }]}>
      {icon ? <Icon name={icon} color={c} size={16} /> : null}
      <Text style={[k.pillText, { color: c }]} numberOfLines={1}>{text}</Text>
    </View>
  );
}

/** A progress ring (.ring), `value` 0 to 1, drawn with two clipped half rings. */
export function Ring({ value, size = 72, width = 8, children }: { value: number; size?: number; width?: number; children?: ReactNode }) {
  const pal = usePalette();
  const deg = Math.max(0, Math.min(1, value)) * 360;
  const half = (side: 'l' | 'r') => {
    const rot = side === 'r' ? -135 + Math.min(deg, 180) : 45 + Math.max(0, deg - 180);
    return (
      <View style={{ position: 'absolute', top: 0, left: side === 'r' ? size / 2 : 0, width: size / 2, height: size, overflow: 'hidden' }}>
        <View style={{ position: 'absolute', top: 0, left: side === 'r' ? -size / 2 : 0, width: size, height: size, borderRadius: size / 2, borderWidth: width, borderColor: 'transparent', borderTopColor: pal.ok, borderRightColor: pal.ok, transform: [{ rotate: `${rot}deg` }] }} />
      </View>
    );
  };
  return (
    <View style={{ width: size, height: size }}>
      <View style={{ position: 'absolute', inset: 0, borderRadius: size / 2, borderWidth: width, borderColor: pal.s3 }} />
      {deg > 0 ? half('r') : null}
      {deg > 180 ? half('l') : null}
      <View style={[StyleSheet.absoluteFill, { alignItems: 'center', justifyContent: 'center' }]}>{children}</View>
    </View>
  );
}

/** The segments of a project's steps (.segs): one per step, each filled by how much of it is done. */
export function Segs({ parts, dim }: { parts: number[]; dim?: boolean }) {
  const pal = usePalette();
  const c = dim ? alpha(pal.ok, 0.75) : pal.ok;
  return (
    <View style={{ flex: 1, flexDirection: 'row', gap: 4 }}>
      {parts.map((v, i) => (
        <View key={i} style={{ flex: 1, height: 6, borderRadius: 3, backgroundColor: pal.s3, overflow: 'hidden' }}>
          <View style={{ width: `${Math.round(Math.max(0, Math.min(1, v)) * 100)}%`, height: 6, borderRadius: 3, backgroundColor: c }} />
        </View>
      ))}
    </View>
  );
}

/** A pushed screen's top bar (.nav): back, a title in the middle (or nothing), a right button. */
export function Nav({ title, sub, right }: { title?: string; sub?: string; right?: ReactNode }) {
  const pal = usePalette();
  return (
    <View style={k.nav}>
      <GlassButton icon="chev-l" label="Back" testID="nav-back" onPress={() => (router.canGoBack() ? router.back() : router.replace('/projeler'))} />
      <View style={{ flex: 1, minWidth: 0, alignItems: 'center' }}>
        {title ? <Text style={[TYPE.hl, { color: pal.tx, lineHeight: 21 }]} numberOfLines={1}>{title}</Text> : null}
        {sub ? <Text style={[TYPE.fn, { color: pal.tx2, marginTop: 1 }]} numberOfLines={1}>{sub}</Text> : null}
      </View>
      {right || <View style={{ width: 44 }} />}
    </View>
  );
}

/** The glass bar at the bottom of a screen with its choices (.actbar): a line saying what happens, then buttons. */
export function ActionBar({ note, children }: { note?: string; children: ReactNode }) {
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const kb = useKeyboardHeight();
  return (
    <View style={[k.actbar, { bottom: kb ? kb + 8 : Math.max(insets.bottom - 8, 12), backgroundColor: pal.dark ? 'rgba(28,28,32,0.94)' : 'rgba(255,255,255,0.95)', borderColor: pal.glassLine, shadowOpacity: pal.dark ? 0.6 : 0.2 }]}>
      {note ? <Text style={[k.actNote, { color: pal.tx2 }]}>{note}</Text> : null}
      <View style={{ flexDirection: 'row', gap: 10 }}>{children}</View>
    </View>
  );
}

/** The keyboard's height while it is up, else 0, so a bar at the bottom can sit above it. */
function useKeyboardHeight(): number {
  const [h, setH] = useState(0);
  useEffect(() => {
    const show = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillShow' : 'keyboardDidShow', (e) => setH(e.endCoordinates.height));
    const hide = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillHide' : 'keyboardDidHide', () => setH(0));
    return () => { show.remove(); hide.remove(); };
  }, []);
  return h;
}

/** A quiet, centred note for a screen with nothing to show, with an optional button. */
export function Empty({ title, text, action }: { title: string; text?: string; action?: ReactNode }) {
  const pal = usePalette();
  return (
    <View style={{ paddingHorizontal: 12, paddingTop: 40, alignItems: 'center', gap: 8 }}>
      <Text style={[TYPE.hl, { color: pal.tx, textAlign: 'center' }]}>{title}</Text>
      {text ? <Text style={[TYPE.sub, { color: pal.tx2, textAlign: 'center' }]}>{text}</Text> : null}
      {action ? <View style={{ marginTop: 12, alignSelf: 'stretch' }}>{action}</View> : null}
    </View>
  );
}

/** The bottom fade that lets the list pass under a floating bar (.fade). */
export function Fade({ height = 150 }: { height?: number }) {
  const pal = usePalette();
  return <View pointerEvents="none" style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height, backgroundImage: `linear-gradient(180deg, ${alpha(pal.bg, 0)}, ${pal.bg} 48%)` }} />;
}

export const k = StyleSheet.create({
  card: { borderRadius: RADIUS.card, padding: SPACE.cardPad, borderWidth: 1, shadowColor: '#000', shadowRadius: 18, shadowOffset: { width: 0, height: 12 }, elevation: 3 },
  btn: { flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8 },
  btnText: { fontWeight: '600', letterSpacing: -0.2 },
  ember: { borderWidth: 1, borderColor: 'rgba(255,106,61,0.5)', shadowColor: EMBER.base, shadowOpacity: 0.55, shadowRadius: 14, shadowOffset: { width: 0, height: 8 } },
  sh: { flexDirection: 'row', alignItems: 'baseline', justifyContent: 'space-between', marginTop: SPACE.sectionTop, marginBottom: 12, marginHorizontal: 4 },
  shRight: { fontSize: 16, fontWeight: '500' },
  group: { borderRadius: RADIUS.group, borderWidth: 1, overflow: 'hidden' },
  row: { minHeight: 56, paddingVertical: 10, paddingHorizontal: 16, flexDirection: 'row', alignItems: 'center', gap: 14 },
  rowSub: { fontSize: 14, lineHeight: 18, marginTop: 2 },
  hair: { position: 'absolute', top: 0, right: 0, height: StyleSheet.hairlineWidth * 2 },
  gb: { width: 44, height: 44, borderRadius: 22, alignItems: 'center', justifyContent: 'center', borderWidth: 1 },
  pill: { flexDirection: 'row', alignItems: 'center', gap: 6, height: 30, paddingHorizontal: 12, borderRadius: 15 },
  pillText: { fontSize: 14, fontWeight: '500' },
  nav: { height: 56, flexDirection: 'row', alignItems: 'center', gap: 10, paddingHorizontal: 16 },
  actbar: { position: 'absolute', left: 12, right: 12, padding: 14, borderRadius: 30, borderWidth: 1, shadowColor: '#000', shadowRadius: 20, shadowOffset: { width: 0, height: 12 } },
  actNote: { textAlign: 'center', fontSize: 14, lineHeight: 18, marginTop: 2, marginBottom: 12 },
});

/** A short menu of choices: the iOS action sheet, an alert elsewhere. The last choice is Cancel. */
export function menu(title: string | undefined, choices: { title: string; run(): void; destructive?: boolean }[], cancel: string) {
  if (Platform.OS === 'ios') {
    ActionSheetIOS.showActionSheetWithOptions(
      { title, options: [...choices.map((c) => c.title), cancel], cancelButtonIndex: choices.length, destructiveButtonIndex: choices.findIndex((c) => c.destructive) },
      (i) => { if (i < choices.length) { choices[i].run(); } },
    );
    return;
  }
  Alert.alert(title || '', undefined, [...choices.map((c) => ({ text: c.title, onPress: c.run, style: c.destructive ? 'destructive' as const : 'default' as const })), { text: cancel, style: 'cancel' as const }]);
}

/** Opens a chat of the computer by its summary. */
export function openChat(chat: { key: string; nickname?: string }) {
  router.push({ pathname: '/chat/[key]', params: { key: chat.key, title: chat.nickname || '' } });
}
