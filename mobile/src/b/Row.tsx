// A row of a grouped list (b.css .li): an icon tile, the title (and a second line), then a value,
// a switch or a chevron on the right. At least 56 tall. Inside a Group it draws the hairline
// above itself; on its own it has no line.
import type { ReactNode } from 'react';
import { Pressable, Switch, Text, View } from 'react-native';
import { useGroupPlace } from './Group';
import { Icon, type IconName } from './Icon';
import { TRACK, usePalette } from './tokens';

export function Row({ icon, leading, title, bold, sub, value, chevron, toggle, right, onPress, disabled, testID }: {
  /** An icon in a small grey tile. */
  icon?: IconName;
  /** Anything else on the left instead (an avatar, a logo). */
  leading?: ReactNode;
  title: string;
  /** The title in semibold (a name), not regular (a setting). */
  bold?: boolean;
  sub?: string;
  /** Grey text on the right ("Sistem", "3"). */
  value?: string;
  chevron?: boolean;
  /** A system switch on the right. */
  toggle?: { value: boolean; onChange: (on: boolean) => void };
  /** Anything else on the right. */
  right?: ReactNode;
  onPress?: () => void;
  disabled?: boolean;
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
        <Text numberOfLines={1} style={{ fontSize: 17, lineHeight: 22, fontWeight: bold ? '600' : '400', color: p.tx, letterSpacing: TRACK.body }}>{title}</Text>
        {sub ? <Text numberOfLines={2} style={{ fontSize: 15, lineHeight: 20, color: p.tx2, marginTop: 1 }}>{sub}</Text> : null}
      </View>
      {value ? <Text style={{ fontSize: 17, color: p.tx2 }}>{value}</Text> : null}
      {right}
      {toggle ? (
        <Switch
          value={toggle.value}
          onValueChange={toggle.onChange}
          disabled={disabled}
          accessibilityLabel={title}
          trackColor={{ true: p.dark ? '#30d158' : '#34c759', false: p.s4 }}
        />
      ) : null}
      {chevron ? <Icon name="chev-r" size={18} color={p.tx3} /> : null}
    </>
  );
  const box = { minHeight: 56, paddingVertical: 10, paddingHorizontal: 16, flexDirection: 'row' as const, alignItems: 'center' as const, gap: 14 };
  if (!onPress) { return <View testID={testID} style={[box, disabled && { opacity: 0.5 }]}>{body}</View>; }
  return (
    <Pressable testID={testID} accessibilityRole="button" disabled={disabled} onPress={onPress} style={({ pressed }) => [box, pressed && { backgroundColor: p.hair }, disabled && { opacity: 0.5 }]}>
      {body}
    </Pressable>
  );
}
