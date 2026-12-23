// A progress bar (b.css .bar): 8 tall (5 when `thin`), filled to `value` (0 to 1) in a state colour,
// green unless `color` is given.
import { View } from 'react-native';
import { usePalette } from './tokens';

export function Bar({ value, color, thin }: { value: number; color?: string; thin?: boolean }) {
  const p = usePalette();
  const h = thin ? 5 : 8;
  const v = Math.max(0, Math.min(1, Number(value) || 0));
  return (
    <View accessibilityRole="progressbar" accessibilityValue={{ min: 0, max: 100, now: Math.round(v * 100) }} style={{ height: h, borderRadius: h / 2, backgroundColor: p.s3, overflow: 'hidden', flexDirection: 'row' }}>
      <View style={{ width: `${v * 100}%`, height: '100%', borderRadius: h / 2, backgroundColor: color || p.ok }} />
    </View>
  );
}
