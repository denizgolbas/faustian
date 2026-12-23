// A card (b.css .card): a raised surface, 26 round, 20 inside, with a 1 pt highlight on top and a
// soft shadow. `tone="hero"` is the card that needs the user most: a faint ember glow in its
// corner; `tone="err"` is a stopped agent's red one.
import type { ReactNode } from 'react';
import { Pressable, View, type StyleProp, type ViewStyle } from 'react-native';
import { RADIUS, SPACE, shadowOf, usePalette } from './tokens';

export type CardTone = 'hero' | 'err';

export function Card({ children, tone, onPress, onLongPress, padding = SPACE.cardPad, style, testID }: {
  children: ReactNode;
  tone?: CardTone;
  onPress?: () => void;
  onLongPress?: () => void;
  padding?: number;
  style?: StyleProp<ViewStyle>;
  testID?: string;
}) {
  const p = usePalette();
  const glow = tone === 'hero'
    ? `radial-gradient(130% 90% at 0% 0%, rgba(255,106,61,${p.dark ? 0.13 : 0.1}), transparent 55%)`
    : tone === 'err'
      ? 'radial-gradient(120% 90% at 0% 0%, rgba(255,107,107,0.12), transparent 60%)'
      : undefined;
  const border = tone === 'hero' ? `rgba(255,106,61,${p.dark ? 0.22 : 0.25})` : tone === 'err' ? 'rgba(255,107,107,0.28)' : p.hair;
  const box: ViewStyle = {
    backgroundColor: p.s1,
    borderRadius: RADIUS.card,
    borderWidth: 1,
    borderColor: border,
    padding,
    boxShadow: shadowOf(p),
    ...(glow ? { backgroundImage: glow } : null),
  };
  if (!onPress && !onLongPress) { return <View testID={testID} style={[box, style]}>{children}</View>; }
  return (
    <Pressable testID={testID} onPress={onPress} onLongPress={onLongPress} accessibilityRole="button" style={({ pressed }) => [box, style, pressed && { opacity: 0.85 }]}>
      {children}
    </Pressable>
  );
}
