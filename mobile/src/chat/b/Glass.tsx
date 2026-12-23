// The floating glass of direction B (b.css --glass + backdrop blur 24): the composer, queued
// messages, the bottom action bar. expo-blur on iOS; Android draws the glass colour alone, as
// expo-blur's own fallback would.
import type { ReactNode } from 'react';
import { Platform, View, type StyleProp, type ViewStyle } from 'react-native';
import { BlurView } from 'expo-blur';
import { usePalette } from '../../b/tokens';

export function Glass({ children, style, radius }: { children?: ReactNode; style?: StyleProp<ViewStyle>; radius: number }) {
  const p = usePalette();
  if (Platform.OS !== 'ios') { return <View style={[{ borderRadius: radius, backgroundColor: p.glass }, style]}>{children}</View>; }
  return (
    <View style={[{ borderRadius: radius }, style]}>
      <BlurView intensity={40} tint={p.dark ? 'systemThinMaterialDark' : 'systemThinMaterialLight'} style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: radius, overflow: 'hidden', backgroundColor: p.glass }} />
      {children}
    </View>
  );
}
