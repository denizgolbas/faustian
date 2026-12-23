// Direction B's parts for B3's screens (chat, new agent, jobs, accounts): text in the type scale,
// cards, buttons, avatars, grouped lists, section heads, bars, the round glass button, pills and
// dots (b.css). Local until the shared ones of src/b/ land: the names and props are the same, so
// swapping is a change of import path.
import type { ReactNode } from 'react';
import { ActivityIndicator, Image, Pressable, Text, View, type StyleProp, type TextProps, type ViewStyle } from 'react-native';
import * as Haptics from 'expo-haptics';
import { DARK, EMBER, HEIGHT, LIGHT, RADIUS, SPACE, TYPE, usePalette, type Palette } from '../../b/tokens';
import { Icon, type IconName } from './Icon';

// ---- Colour helpers ----

function rgbOf(hex: string): number[] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || ''));
  if (!m) { return null; }
  const n = parseInt(m[1], 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** A #rrggbb colour at an opacity. */
export function alpha(hex: string, a: number): string {
  const p = rgbOf(hex);
  return p ? `rgba(${p[0]},${p[1]},${p[2]},${a})` : hex;
}

/** `color-mix(in srgb, a t, b)`: two #rrggbb colours mixed, `t` of the first. */
export function mix(a: string, b: string, t: number): string {
  const pa = rgbOf(a);
  const pb = rgbOf(b);
  if (!pa || !pb) { return a; }
  return `#${pa.map((v, i) => Math.round(v * t + pb[i] * (1 - t)).toString(16).padStart(2, '0')).join('')}`;
}

/** An account's colour in this theme: the drawings' four take their light values in light; others as given. */
export function accountColor(color: string | null | undefined, p: Palette): string {
  const c = String(color || '').toLowerCase();
  const key = (Object.keys(DARK.accounts) as (keyof Palette['accounts'])[]).find((k) => DARK.accounts[k] === c || LIGHT.accounts[k] === c);
  if (key) { return p.accounts[key]; }
  return /^#[0-9a-f]{6}$/.test(c) ? c : p.accounts.violet;
}

/** Raised surfaces: the 1 pt highlight on top and the soft shadow (b.css --lift, --shadow). */
export const shadowOf = (p: Palette) => (p.dark
  ? 'inset 0 1px 0 rgba(255,255,255,0.045), 0 1px 2px rgba(0,0,0,0.45), 0 18px 36px -18px rgba(0,0,0,0.7)'
  : 'inset 0 1px 0 rgba(255,255,255,0.9), 0 1px 2px rgba(40,30,20,0.06), 0 14px 30px -16px rgba(40,30,20,0.22)');
/** The floating glass parts: highlight and drop shadow. */
export const glassShadowOf = (p: Palette) => (p.dark
  ? 'inset 0 1px 0 rgba(255,255,255,0.045), 0 12px 30px -12px rgba(0,0,0,0.6)'
  : 'inset 0 1px 0 rgba(255,255,255,0.9), 0 10px 30px -14px rgba(40,30,20,0.35)');

// ---- Text ----

export type TypeName = keyof typeof TYPE;
const TRACKS: Partial<Record<TypeName, number>> = { d1: -0.85, t1: -0.56, t2: -0.33, section: -0.3, hl: -0.17, bd: -0.17, co: -0.17, sub: -0.17 };

/** Text in the type scale, in the theme's colours (`sub` in the second, `fn` in the third). */
export function Txt({ v = 'bd', color, style, ...rest }: TextProps & { v?: TypeName; color?: string }) {
  const p = usePalette();
  const fallback = v === 'sub' ? p.tx2 : v === 'fn' ? p.tx3 : p.tx;
  return <Text {...rest} style={[TYPE[v], { color: color || fallback, letterSpacing: TRACKS[v] ?? 0 }, style]} />;
}

// ---- Card ----

export type CardTone = 'hero' | 'err';

/** A raised card, 26 round, 20 inside; `hero` has the faint ember glow of the one that needs you. */
export function Card({ children, tone, onPress, onLongPress, padding = SPACE.cardPad, style, testID }: {
  children: ReactNode; tone?: CardTone; onPress?: () => void; onLongPress?: () => void; padding?: number; style?: StyleProp<ViewStyle>; testID?: string;
}) {
  const p = usePalette();
  const glow = tone === 'hero'
    ? `radial-gradient(130% 90% at 0% 0%, rgba(255,106,61,${p.dark ? 0.13 : 0.1}), transparent 55%)`
    : tone === 'err' ? 'radial-gradient(120% 90% at 0% 0%, rgba(255,107,107,0.12), transparent 60%)' : undefined;
  const border = tone === 'hero' ? `rgba(255,106,61,${p.dark ? 0.22 : 0.25})` : tone === 'err' ? 'rgba(255,107,107,0.28)' : p.hair;
  const box: ViewStyle = { backgroundColor: p.s1, borderRadius: RADIUS.card, borderWidth: 1, borderColor: border, padding, boxShadow: shadowOf(p), ...(glow ? { backgroundImage: glow } : null) };
  if (!onPress && !onLongPress) { return <View testID={testID} style={[box, style]}>{children}</View>; }
  return <Pressable testID={testID} onPress={onPress} onLongPress={onLongPress} accessibilityRole="button" style={({ pressed }) => [box, style, pressed && { opacity: 0.85 }]}>{children}</Pressable>;
}

// ---- Button ----

export type ButtonKind = 'primary' | 'plain' | 'ghost' | 'line' | 'danger';
export type ButtonSize = 'md' | 'wide' | 'sm';

/** A button: 52 tall (`wide` 56, `sm` 44); `primary` is the one ember action of a screen. */
export function Button({ title, onPress, kind = 'plain', size = 'md', icon, iconRight, disabled, loading, haptic, style, testID }: {
  title: string; onPress?: () => void; kind?: ButtonKind; size?: ButtonSize; icon?: IconName; iconRight?: IconName;
  disabled?: boolean; loading?: boolean; haptic?: boolean; style?: StyleProp<ViewStyle>; testID?: string;
}) {
  const p = usePalette();
  const h = size === 'wide' ? HEIGHT.sheetButton : size === 'sm' ? HEIGHT.buttonSm : HEIGHT.button;
  const r = size === 'wide' ? 19 : size === 'sm' ? RADIUS.buttonSm : RADIUS.button;
  const color = kind === 'primary' ? EMBER.on : kind === 'ghost' ? p.tx2 : kind === 'danger' ? p.err : p.tx;
  const box: ViewStyle = {
    height: h, borderRadius: r, paddingHorizontal: size === 'sm' ? 18 : 20, flexDirection: 'row', alignItems: 'center', justifyContent: 'center', gap: 8,
    ...(size === 'wide' ? { alignSelf: 'stretch' } : null),
    ...(kind === 'primary'
      ? { backgroundColor: EMBER.base, backgroundImage: `linear-gradient(180deg, ${EMBER.hi}, ${EMBER.base})`, boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.28), 0 0 0 1px rgba(255,106,61,0.5), 0 10px 26px -10px rgba(255,106,61,0.75)' }
      : kind === 'plain' || kind === 'danger' ? { backgroundColor: p.s3 } : kind === 'line' ? { borderWidth: 1.5, borderColor: p.hair2 } : null),
  };
  return (
    <Pressable
      testID={testID}
      accessibilityRole="button"
      accessibilityLabel={title}
      accessibilityState={{ disabled: !!disabled, busy: !!loading }}
      disabled={disabled || loading}
      onPress={() => { if (haptic) { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light).catch(() => {}); } onPress?.(); }}
      style={({ pressed }) => [box, style, (pressed || disabled) && { opacity: disabled ? 0.45 : 0.82 }]}
    >
      {loading ? <ActivityIndicator color={color} /> : (
        <>
          {icon ? <Icon name={icon} size={20} color={color} /> : null}
          <Text numberOfLines={1} style={{ color, fontSize: size === 'sm' ? 16 : 17, fontWeight: kind === 'ghost' && size !== 'wide' ? '500' : '600', letterSpacing: -0.17 }}>{title}</Text>
          {iconRight ? <Icon name={iconRight} size={20} color={color} /> : null}
        </>
      )}
    </Pressable>
  );
}

// ---- Tool logos and avatars ----

const LOGOS: Record<string, number> = {
  claude: require('../../../assets/tools/claude.png'),
  codex: require('../../../assets/tools/codex.png'),
  gemini: require('../../../assets/tools/gemini.png'),
  antigravity: require('../../../assets/tools/antigravity.png'),
  grok: require('../../../assets/tools/grok.png'),
  opencode: require('../../../assets/tools/opencode.png'),
  deepseek: require('../../../assets/tools/deepseek.png'),
};

/** A tool's logo, or a dot in the account's colour for a tool without one. */
export function ToolLogo({ tool, size = 18, color }: { tool: string; size?: number; color?: string }) {
  const p = usePalette();
  const src = LOGOS[tool];
  if (src) { return <Image source={src} style={{ width: size, height: size }} />; }
  return <View style={{ width: size * 0.6, height: size * 0.6, borderRadius: size, backgroundColor: color || p.tx3 }} />;
}

export type AvatarSize = 's' | 'm' | 'l';
const AV = { s: { box: 32, r: 11, font: 15, badge: 16, pad: 2.5, br: 6, off: -4 }, m: { box: 44, r: 15, font: 19, badge: 21, pad: 3.5, br: 8, off: -5 }, l: { box: 56, r: 19, font: 24, badge: 24, pad: 3.5, br: 8, off: -5 } };

/** An agent: its name's initial in the account's colour on a tinted squircle, the tool's logo as a badge. */
export function Avatar({ name, color, tool, size = 'm', ring }: { name: string; color?: string | null; tool?: string; size?: AvatarSize; ring?: string }) {
  const p = usePalette();
  const c = accountColor(color, p);
  const d = AV[size];
  const initial = (String(name || '').trim()[0] || '?').toLocaleUpperCase('tr-TR');
  return (
    <View style={{ width: d.box, height: d.box, borderRadius: d.r, alignItems: 'center', justifyContent: 'center', backgroundColor: mix(c, p.s2, 0.17), boxShadow: `inset 0 0 0 1px ${alpha(c, 0.28)}${ring ? `, 0 0 0 2.5px ${ring}` : ''}` }}>
      <Text style={{ color: c, fontSize: d.font, fontWeight: '700', fontFamily: TYPE.d1.fontFamily }}>{initial}</Text>
      {tool && LOGOS[tool] ? (
        <View style={{ position: 'absolute', right: d.off, bottom: d.off, width: d.badge, height: d.badge, borderRadius: d.br, padding: d.pad, backgroundColor: p.dark ? '#101013' : '#ffffff', boxShadow: `0 0 0 2.5px ${p.s1}` }}>
          <Image source={LOGOS[tool]} style={{ width: '100%', height: '100%' }} />
        </View>
      ) : null}
    </View>
  );
}

// ---- Grouped lists ----

/** A grouped list (b.css .list): rows on one card, 22 round. `flat` rows have no tile, so their lines start at 16. */
export function Group({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  return <View style={[{ backgroundColor: p.s1, borderRadius: RADIUS.group, overflow: 'hidden', borderWidth: 1, borderColor: p.hair, boxShadow: p.dark ? 'inset 0 1px 0 rgba(255,255,255,0.045)' : 'inset 0 1px 0 rgba(255,255,255,0.9)' }, style]}>{children}</View>;
}

/**
 * A row of a grouped list: something on the left (a tile, a time), the title and its second line,
 * a value, and the chevron when it opens something. `first` rows have no line above.
 */
export function Row({ left, title, sub, value, onPress, chevron, first, inset = 62, minHeight = 56, align = 'center', style, testID, subColor }: {
  left?: ReactNode; title?: ReactNode; sub?: ReactNode; value?: ReactNode; onPress?: () => void; chevron?: boolean; first?: boolean;
  inset?: number; minHeight?: number; align?: 'center' | 'flex-start'; style?: StyleProp<ViewStyle>; testID?: string; subColor?: string;
}) {
  const p = usePalette();
  const body = (
    <>
      {first ? null : <View style={{ position: 'absolute', top: 0, right: 0, left: inset, height: 1, backgroundColor: p.hair }} />}
      {left}
      <View style={{ flex: 1, minWidth: 0 }}>
        {typeof title === 'string' ? <Txt v="hl" numberOfLines={1}>{title}</Txt> : title}
        {typeof sub === 'string' ? <Txt v="sub" color={subColor} numberOfLines={2} style={{ marginTop: 1 }}>{sub}</Txt> : sub}
      </View>
      {value}
      {chevron ? <Icon name="chev-r" size={18} color={p.tx3} /> : null}
    </>
  );
  const box: ViewStyle = { minHeight, paddingVertical: 10, paddingHorizontal: 16, flexDirection: 'row', alignItems: align, gap: 14 };
  if (!onPress) { return <View testID={testID} style={[box, style]}>{body}</View>; }
  return <Pressable testID={testID} accessibilityRole="button" onPress={onPress} style={({ pressed }) => [box, style, pressed && { backgroundColor: p.hair }]}>{body}</Pressable>;
}

/** A row's square tile with an icon (b.css .li .tile). */
export function Tile({ icon, children, bg }: { icon?: IconName; children?: ReactNode; bg?: string }) {
  const p = usePalette();
  return <View style={{ width: 32, height: 32, borderRadius: 10, alignItems: 'center', justifyContent: 'center', backgroundColor: bg || p.s3 }}>{icon ? <Icon name={icon} size={19} color={p.tx} /> : children}</View>;
}

/** A section head (b.css .sh): "Sıradaki", with an optional link on the right. */
export function Section({ title, right, onRight, style }: { title: string; right?: string; onRight?: () => void; style?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  return (
    <View style={[{ flexDirection: 'row', alignItems: 'baseline', justifyContent: 'space-between', marginTop: SPACE.sectionTop, marginBottom: 12, marginHorizontal: 4 }, style]}>
      <Txt v="section" accessibilityRole="header">{title}</Txt>
      {right ? <Text onPress={onRight} accessibilityRole="button" style={{ color: p.tx2, fontSize: 16, fontWeight: '500' }}>{right}</Text> : null}
    </View>
  );
}

/** A bar (b.css .bar): `value` of 0 to 1 in `color`, on the control fill. */
export function Bar({ value, color, thin, track, style }: { value: number; color?: string; thin?: boolean; track?: string; style?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  const h = thin ? 5 : 8;
  return (
    <View style={[{ height: h, borderRadius: h / 2, backgroundColor: track || p.s3, overflow: 'hidden' }, style]}>
      <View style={{ width: `${Math.round(Math.max(0, Math.min(1, value)) * 100)}%`, height: '100%', borderRadius: h / 2, backgroundColor: color || p.ok }} />
    </View>
  );
}

// ---- Small parts ----

/** The round glass button of a pushed screen's bar (b.css .gb), 44 points. */
export function GlassButton({ icon, onPress, label, testID, color }: { icon: IconName; onPress?: () => void; label: string; testID?: string; color?: string }) {
  const p = usePalette();
  return (
    <Pressable
      testID={testID}
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={onPress}
      hitSlop={6}
      style={({ pressed }) => [{ width: 44, height: 44, borderRadius: 22, alignItems: 'center', justifyContent: 'center', backgroundColor: p.dark ? p.glass : '#ffffff', borderWidth: 1, borderColor: p.glassLine, boxShadow: `${p.dark ? 'inset 0 1px 0 rgba(255,255,255,0.045)' : 'inset 0 1px 0 rgba(255,255,255,0.9)'}, 0 4px 14px -6px rgba(0,0,0,0.35)` }, pressed && { opacity: 0.7 }]}
    >
      <Icon name={icon} size={24} color={color || p.tx} />
    </Pressable>
  );
}

export type Tone = 'plain' | 'wait' | 'ok' | 'err';

/** A pill (b.css .pill): a small label on the control fill, or tinted for a state. */
export function Pill({ children, tone = 'plain', icon, left }: { children: ReactNode; tone?: Tone; icon?: IconName; left?: ReactNode }) {
  const p = usePalette();
  const color = tone === 'wait' ? p.wait : tone === 'ok' ? p.ok : tone === 'err' ? p.err : p.tx2;
  const bg = tone === 'plain' ? p.s3 : alpha(tone === 'wait' ? DARK.wait : tone === 'ok' ? DARK.ok : DARK.err, p.dark ? 0.14 : 0.1);
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, height: 30, paddingHorizontal: 12, borderRadius: 15, backgroundColor: bg, alignSelf: 'flex-start' }}>
      {icon ? <Icon name={icon} size={16} color={color} /> : left}
      <Text numberOfLines={1} style={{ color, fontSize: 14, fontWeight: '500' }}>{children}</Text>
    </View>
  );
}

/** A state dot with its soft ring (b.css .dot). */
export function Dot({ tone, size = 9 }: { tone: 'ok' | 'wait' | 'err' | 'off'; size?: number }) {
  const p = usePalette();
  const c = tone === 'off' ? p.tx3 : p[tone];
  return <View style={{ width: size, height: size, borderRadius: size / 2, backgroundColor: c, boxShadow: tone === 'off' ? undefined : `0 0 0 4px ${alpha(DARK[tone], 0.16)}` }} />;
}

/** The live dot of something working now (b.css .pulse). */
export function Pulse() {
  const p = usePalette();
  return <View style={{ width: 10, height: 10, borderRadius: 5, backgroundColor: p.ok, boxShadow: `0 0 0 4px ${alpha(DARK.ok, 0.18)}, 0 0 14px ${alpha(DARK.ok, 0.7)}` }} />;
}

/** A big title with the line above it (b.css .kicker + .d1), as the tabs draw them. */
export function LargeTitle({ kicker, title }: { kicker?: string; title: string }) {
  const p = usePalette();
  return (
    <View style={{ paddingHorizontal: SPACE.margin }}>
      <View style={{ height: 44, justifyContent: 'center' }}>{kicker ? <Text style={{ color: p.tx2, fontSize: 15, lineHeight: 20, fontWeight: '500' }} numberOfLines={1}>{kicker}</Text> : null}</View>
      <Txt v="d1" accessibilityRole="header" style={{ paddingTop: 6 }}>{title}</Txt>
    </View>
  );
}

/** A plain note where a screen has nothing to show, or cannot show it. */
export function Note({ children, style }: { children: ReactNode; style?: StyleProp<ViewStyle> }) {
  return <View style={[{ paddingHorizontal: 8, paddingVertical: 12 }, style]}><Txt v="co" color={usePalette().tx2}>{children}</Txt></View>;
}

/** Room under a tab's list for the live strip and the floating tab bar (b.css .live + .dock). */
export const DOCK_ROOM = 190;
