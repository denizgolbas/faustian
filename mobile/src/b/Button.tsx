// Buttons (b.css .btn): 52 tall and 17 round; `size="wide"` is a sheet's or a screen's main button
// (56, full width), `size="sm"` the small one (44). `kind="primary"` is the ember one that moves
// things forward, at most one per screen; `plain` is the grey fill, `ghost` text only, `line` an
// outline, `danger` red text on grey.
import { ActivityIndicator, Pressable, Text, View, type StyleProp, type ViewStyle } from 'react-native';
import * as Haptics from 'expo-haptics';
import { Icon, type IconName } from './Icon';
import { EMBER, HEIGHT, RADIUS, TRACK, usePalette } from './tokens';

export type ButtonKind = 'primary' | 'plain' | 'ghost' | 'line' | 'danger';
export type ButtonSize = 'md' | 'wide' | 'sm';

export function Button({ title, onPress, kind = 'plain', size = 'md', icon, iconRight, disabled, loading, haptic, style, testID }: {
  title: string;
  onPress?: () => void;
  kind?: ButtonKind;
  size?: ButtonSize;
  icon?: IconName;
  iconRight?: IconName;
  disabled?: boolean;
  loading?: boolean;
  /** A light tap of the Taptic Engine when pressed. */
  haptic?: boolean;
  style?: StyleProp<ViewStyle>;
  testID?: string;
}) {
  const p = usePalette();
  const h = size === 'wide' ? HEIGHT.sheetButton : size === 'sm' ? HEIGHT.buttonSm : HEIGHT.button;
  const r = size === 'wide' ? 19 : size === 'sm' ? RADIUS.buttonSm : RADIUS.button;
  const color = kind === 'primary' ? EMBER.on : kind === 'ghost' ? p.tx2 : kind === 'danger' ? p.err : p.tx;
  const box: ViewStyle = {
    height: h,
    borderRadius: r,
    paddingHorizontal: size === 'sm' ? 18 : 20,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
    ...(size === 'wide' ? { alignSelf: 'stretch' } : null),
    ...(kind === 'primary'
      ? {
        backgroundColor: EMBER.base,
        backgroundImage: `linear-gradient(180deg, ${EMBER.hi}, ${EMBER.base})`,
        boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.28), 0 0 0 1px rgba(255,106,61,0.5), 0 10px 26px -10px rgba(255,106,61,0.75)',
      }
      : kind === 'plain' || kind === 'danger'
        ? { backgroundColor: p.s3 }
        : kind === 'line'
          ? { borderWidth: 1.5, borderColor: p.hair2 }
          : null),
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
          <Text numberOfLines={1} style={{ color, fontSize: size === 'sm' ? 16 : 17, fontWeight: kind === 'ghost' && size !== 'wide' ? '500' : '600', letterSpacing: TRACK.body }}>{title}</Text>
          {iconRight ? <View style={{ marginRight: -4 }}><Icon name={iconRight} size={20} color={color} /></View> : null}
        </>
      )}
    </Pressable>
  );
}
