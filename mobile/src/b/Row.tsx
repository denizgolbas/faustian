// A row of a grouped list (b.css .li): an icon tile, the title (and a second line), then a value,
// a switch or a chevron on the right. At least 56 tall. Inside a Group it draws the hairline
// above itself; on its own it has no line. ItemRow is the row for things to read (a criterion and
// its evidence, a file and its counts): both lines wrap to two.
import type { ReactNode } from 'react';
import { Pressable, Switch, Text, View, type StyleProp, type ViewStyle } from 'react-native';
import { useGroupPlace } from './Group';
import { Icon, type IconName } from './Icon';
import { TRACK, TYPE, usePalette } from './tokens';

export function Row({ icon, leading, title, bold, sub, subColor, value, chevron, toggle, right, onPress, disabled, minHeight = 56, align = 'center', style, testID }: {
  /** An icon in a small grey tile. */
  icon?: IconName;
  /** Anything else on the left instead (an avatar, a logo). */
  leading?: ReactNode;
  /** The title; anything other than text is drawn as it is. */
  title: ReactNode;
  /** The title in semibold (a name), not regular (a setting). */
  bold?: boolean;
  sub?: ReactNode;
  subColor?: string;
  /** Grey text on the right ("Sistem", "3"). */
  value?: string;
  chevron?: boolean;
  /** A system switch on the right. */
  toggle?: { value: boolean; onChange: (on: boolean) => void };
  /** Anything else on the right. */
  right?: ReactNode;
  onPress?: () => void;
  disabled?: boolean;
  minHeight?: number;
  /** `flex-start` for a row whose second line runs to two lines (the icon stays at the top). */
  align?: 'center' | 'flex-start';
  style?: StyleProp<ViewStyle>;
  testID?: string;
}) {
  const p = usePalette();
  const place = useGroupPlace();
  const body = (
    <>
      {!place.first ? <View style={{ position: 'absolute', top: 0, right: 0, left: place.inset, height: 1, backgroundColor: p.hair }} /> : null}
      {icon ? (
        <View style={{ width: 32, height: 32, borderRadius: 10, alignItems: 'center', justifyContent: 'center', backgroundColor: p.s3 }}>
          <Icon name={icon} size={19} color={p.tx} />
        </View>
      ) : leading}
      <View style={{ flex: 1, minWidth: 0 }}>
        {typeof title === 'string' ? <Text numberOfLines={1} style={{ fontSize: 17, lineHeight: 22, fontWeight: bold ? '600' : '400', color: p.tx, letterSpacing: TRACK.body }}>{title}</Text> : title}
        {typeof sub === 'string' ? <Text numberOfLines={2} style={{ fontSize: 15, lineHeight: 20, color: subColor || p.tx2, marginTop: 1, letterSpacing: TRACK.body }}>{sub}</Text> : sub ?? null}
      </View>
      {value ? <Text style={{ fontSize: 17, color: p.tx2 }}>{value}</Text> : null}
      {right}
      {toggle ? (
        <Switch
          value={toggle.value}
          onValueChange={toggle.onChange}
          disabled={disabled}
          accessibilityLabel={typeof title === 'string' ? title : undefined}
          trackColor={{ true: p.dark ? '#30d158' : '#34c759', false: p.s4 }}
        />
      ) : null}
      {chevron ? <Icon name="chev-r" size={18} color={p.tx3} /> : null}
    </>
  );
  const box = { minHeight, paddingVertical: 10, paddingHorizontal: 16, flexDirection: 'row' as const, alignItems: align, gap: 14 };
  if (!onPress) { return <View testID={testID} style={[box, style, disabled && { opacity: 0.5 }]}>{body}</View>; }
  return (
    <Pressable testID={testID} accessibilityRole="button" disabled={disabled} onPress={onPress} style={({ pressed }) => [box, style, pressed && { backgroundColor: p.hair }, disabled && { opacity: 0.5 }]}>
      {body}
    </Pressable>
  );
}

/**
 * A row with room for what must be read (a criterion and its evidence, a file and its counts): the
 * title in 16 and the second line in 14, each up to two lines; the second line may take a colour.
 */
export function ItemRow({ leading, title, sub, subColor, titleColor, right, onPress, chevron, testID }: {
  leading?: ReactNode; title: string; sub?: string; subColor?: string; titleColor?: string; right?: ReactNode; onPress?: () => void; chevron?: boolean; testID?: string;
}) {
  const p = usePalette();
  const place = useGroupPlace();
  const body = (
    <>
      {place.first ? null : <View style={{ position: 'absolute', top: 0, right: 0, left: place.inset, height: 1, backgroundColor: p.hair }} />}
      {leading}
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={[TYPE.co, { color: titleColor || p.tx }]} numberOfLines={2}>{title}</Text>
        {sub ? <Text style={{ fontSize: 14, lineHeight: 18, marginTop: 2, color: subColor || p.tx3 }} numberOfLines={2}>{sub}</Text> : null}
      </View>
      {right}
      {chevron ? <Icon name="chev-r" color={p.tx3} size={18} /> : null}
    </>
  );
  const box = { minHeight: 56, paddingVertical: 10, paddingHorizontal: 16, flexDirection: 'row' as const, alignItems: 'center' as const, gap: 14 };
  if (!onPress) { return <View style={box} testID={testID}>{body}</View>; }
  return <Pressable testID={testID} accessibilityRole="button" onPress={onPress} style={({ pressed }) => [box, pressed && { backgroundColor: p.hair }]}>{body}</Pressable>;
}
