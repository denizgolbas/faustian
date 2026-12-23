// A section's head (b.css .sh): a rounded 20-point title, 30 above it, and an optional link on the
// right ("Tümü"), or anything else there (`right`: counts, a word).
import type { ReactNode } from 'react';
import { Pressable, Text, View, type StyleProp, type ViewStyle } from 'react-native';
import { Txt } from './Text';
import { usePalette } from './tokens';

export function Section({ title, action, right, style }: { title: string; action?: { title: string; onPress: () => void }; right?: ReactNode; style?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  return (
    <View style={[{ flexDirection: 'row', alignItems: 'baseline', justifyContent: 'space-between', marginTop: 30, marginBottom: 12, marginHorizontal: 4 }, style]}>
      <Txt v="section" accessibilityRole="header">{title}</Txt>
      {action ? (
        <Pressable accessibilityRole="button" onPress={action.onPress} hitSlop={12}>
          <Text style={{ fontSize: 16, fontWeight: '500', color: p.tx2 }}>{action.title}</Text>
        </Pressable>
      ) : typeof right === 'string' ? <Text style={{ fontSize: 16, fontWeight: '500', color: p.tx2 }}>{right}</Text> : right ?? null}
    </View>
  );
}
