// Direction B's small parts: glass surfaces, the round glass button, the kind of a waiting thing
// ("İzin", "Soru"), the command block, state dots, pills, banners and the big empty mark.
import type { ReactNode } from 'react';
import { ActivityIndicator, Platform, Pressable, Text, View, type StyleProp, type ViewStyle } from 'react-native';
import { BlurView } from 'expo-blur';
import { Icon, type IconName } from './Icon';
import { glassShadowOf, TYPE, usePalette } from './tokens';

/**
 * A glass surface (the tab bar, the live strip, the composer, round buttons): the screen blurred
 * behind it, the glass colour over it, a hairline and a soft drop shadow. On Android, where a blur
 * needs a target, the glass is nearly opaque.
 */
export function Glass({ children, radius, style }: { children?: ReactNode; radius: number; style?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  return (
    <View style={[{ borderRadius: radius, boxShadow: glassShadowOf(p) }, style]}>
      <View style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: radius, overflow: 'hidden', borderWidth: 1, borderColor: p.glassLine }}>
        {Platform.OS === 'ios' ? <BlurView intensity={p.dark ? 40 : 50} tint={p.dark ? 'dark' : 'light'} style={{ flex: 1 }} /> : null}
        <View style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, backgroundColor: Platform.OS === 'ios' ? p.glass : p.dark ? '#1c1c20' : '#fbfbf9' }} />
      </View>
      {children}
    </View>
  );
}

/** The round glass button of a screen's top (b.css .gb): 44 across, an icon, an optional dot. */
export function GlassButton({ icon, onPress, label, dot, solid, size = 44, testID }: { icon: IconName; onPress?: () => void; label: string; dot?: string; solid?: boolean; size?: number; testID?: string }) {
  const p = usePalette();
  const inner = <View style={{ width: size, height: size, alignItems: 'center', justifyContent: 'center' }}><Icon name={icon} size={size > 40 ? 22 : 20} color={p.tx} /></View>;
  return (
    <Pressable testID={testID} onPress={onPress} accessibilityRole="button" accessibilityLabel={label} hitSlop={6} style={({ pressed }) => pressed && { opacity: 0.7 }}>
      {solid ? <View style={{ borderRadius: size / 2, backgroundColor: p.s3 }}>{inner}</View> : <Glass radius={size / 2}>{inner}</Glass>}
      {dot ? <View style={{ position: 'absolute', top: 2, right: 2, width: 10, height: 10, borderRadius: 5, backgroundColor: dot, boxShadow: `0 0 0 2.5px ${p.bg}` }} /> : null}
    </Pressable>
  );
}

export type KindTone = 'wait' | 'err' | 'ok' | 'plain';

/** What kind of thing waits (b.css .kind): a small icon and a word, in a state colour. */
export function Kind({ icon, text, tone = 'plain' }: { icon: IconName; text: string; tone?: KindTone }) {
  const p = usePalette();
  const color = tone === 'wait' ? p.wait : tone === 'err' ? p.err : tone === 'ok' ? p.ok : p.tx2;
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
      <Icon name={icon} size={16} color={color} />
      <Text style={{ fontSize: 14, lineHeight: 18, fontWeight: '600', color }}>{text}</Text>
    </View>
  );
}

/** A command to allow (b.css .cmd): in code type on a grey block, after a dim `$`. */
export function Cmd({ text, big, lines = 3 }: { text: string; big?: boolean; lines?: number }) {
  const p = usePalette();
  return (
    <View style={{ flexDirection: 'row', gap: 10, paddingVertical: big ? 16 : 14, paddingHorizontal: big ? 18 : 16, borderRadius: 15, backgroundColor: p.dark ? p.s3 : '#f1f0ec' }}>
      <Text style={[TYPE.cmd, { color: p.tx3, fontWeight: '400' }]}>$</Text>
      <Text style={[TYPE.cmd, { color: p.tx, flex: 1, fontWeight: '400' }]} numberOfLines={lines}>{text}</Text>
    </View>
  );
}

/** A state dot (b.css .dot) with its soft halo; `pulse` is the live strip's glowing one. */
export function Dot({ color, pulse, size = 9 }: { color: string; pulse?: boolean; size?: number }) {
  return <View style={{ width: size, height: size, borderRadius: size / 2, backgroundColor: color, boxShadow: pulse ? `0 0 0 4px ${color}2e, 0 0 14px ${color}b3` : `0 0 0 4px ${color}29` }} />;
}

/** A pill (b.css .pill): a short state in a soft colour. */
export function Pill({ text, icon, tone = 'plain', big }: { text: string; icon?: IconName; tone?: KindTone; big?: boolean }) {
  const p = usePalette();
  const color = tone === 'wait' ? p.wait : tone === 'err' ? p.err : tone === 'ok' ? p.ok : p.tx2;
  const bg = tone === 'plain' ? p.s3 : `${color}${p.dark ? '24' : '17'}`;
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, alignSelf: 'flex-start', height: big ? 34 : 30, paddingHorizontal: big ? 14 : 12, borderRadius: 17, backgroundColor: bg }}>
      {icon ? <Icon name={icon} size={big ? 20 : 16} color={color} weight={2.6} /> : null}
      <Text style={{ fontSize: big ? 15 : 14, fontWeight: '500', color }}>{text}</Text>
    </View>
  );
}

/** A banner (b.css .banner): a state said in one line or two, in amber or red. */
export function Banner({ icon, title, text, tone = 'wait', onPress, testID }: { icon: IconName; title: string; text?: string; tone?: 'wait' | 'err'; onPress?: () => void; testID?: string }) {
  const p = usePalette();
  const color = tone === 'wait' ? p.wait : p.err;
  const rgb = tone === 'wait' ? '255,181,71' : '255,107,107';
  return (
    <Pressable testID={testID} disabled={!onPress} onPress={onPress} accessibilityRole={onPress ? 'button' : undefined}
      style={{ flexDirection: 'row', alignItems: 'center', gap: 12, paddingVertical: 14, paddingHorizontal: 16, borderRadius: 20, backgroundColor: `rgba(${rgb},${tone === 'wait' ? 0.12 : 0.1})`, borderWidth: 1, borderColor: `rgba(${rgb},0.22)` }}>
      <Icon name={icon} size={24} color={color} />
      <View style={{ flex: 1 }}>
        <Text style={[TYPE.hl, { color: p.tx }]}>{title}</Text>
        {text ? <Text style={[TYPE.sub, { color: p.tx2, marginTop: 2 }]}>{text}</Text> : null}
      </View>
    </Pressable>
  );
}

/** The big mark of an empty or a waiting state (b.css .empty-mark): a raised tile with a glow. */
export function EmptyMark({ icon, color, glow = '255,106,61', size = 120 }: { icon: IconName; color: string; glow?: string; size?: number }) {
  const p = usePalette();
  return (
    <View style={{
      width: size, height: size, borderRadius: size * 0.3, alignSelf: 'center', alignItems: 'center', justifyContent: 'center',
      backgroundColor: p.s1, borderWidth: 1, borderColor: p.hair,
      backgroundImage: `radial-gradient(circle at 50% 40%, rgba(${glow},${size > 100 ? 0.25 : 0.22}), transparent 70%)`,
      boxShadow: `${p.dark ? 'inset 0 1px 0 rgba(255,255,255,0.045)' : 'inset 0 1px 0 rgba(255,255,255,0.9)'}, 0 30px 60px -20px rgba(${glow},0.33)`,
    }}>
      <Icon name={icon} size={size * 0.4} color={color} weight={2.4} />
    </View>
  );
}

/** A small spinner, in the text colour. */
export function Spin() {
  const p = usePalette();
  return <ActivityIndicator size="small" color={p.tx} />;
}
