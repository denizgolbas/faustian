// Sheets (b.css .sheet): native form sheets from react-native-screens, as iOS 26 draws them (inset
// from the screen's edges, 46 round, a grabber on top). A sheet is a route; the root layout gives
// it `sheetOptions` and its screen wraps its content in <Sheet>.
import type { ReactNode } from 'react';
import { ScrollView, View, type StyleProp, type ViewStyle } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { RADIUS, usePalette, type Palette } from './tokens';

/**
 * A route's options for a sheet: `fit` is as tall as its content (the permission, the compare
 * code), `full` the large sheet with the screen receding behind it (a question, a new agent).
 */
export function sheetOptions(p: Palette, kind: 'fit' | 'full' = 'fit') {
  if (kind === 'full') {
    return { presentation: 'modal' as const, headerShown: false, contentStyle: { backgroundColor: p.s2 } };
  }
  return {
    presentation: 'formSheet' as const,
    headerShown: false,
    sheetAllowedDetents: 'fitToContents' as const,
    sheetGrabberVisible: true,
    sheetCornerRadius: RADIUS.sheet,
    contentStyle: { backgroundColor: p.s2 },
  };
}

/**
 * A sheet's content: 22 from the sides (20 in a full one), room for the grabber on top. `footer`
 * stays at the bottom of a full sheet, under content that scrolls.
 */
export function Sheet({ children, footer, full, style }: { children: ReactNode; footer?: ReactNode; full?: boolean; style?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  if (!full) {
    return <View style={[{ backgroundColor: p.s2, paddingHorizontal: 22, paddingTop: 30, paddingBottom: Math.max(30, insets.bottom + 8) }, style]}>{children}</View>;
  }
  return (
    <View style={{ flex: 1, backgroundColor: p.s2 }}>
      <View style={{ alignSelf: 'center', width: 40, height: 5, borderRadius: 3, backgroundColor: p.hair2, marginTop: 10 }} />
      <ScrollView contentContainerStyle={[{ paddingHorizontal: 20, paddingTop: 18, paddingBottom: 24 }, style]} keyboardShouldPersistTaps="handled">
        {children}
      </ScrollView>
      {footer ? <View style={{ paddingHorizontal: 20, paddingBottom: Math.max(24, insets.bottom + 6), paddingTop: 8 }}>{footer}</View> : null}
    </View>
  );
}
