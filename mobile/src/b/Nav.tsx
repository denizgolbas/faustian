// The top of a pushed screen (b.css .nav and .lt): round glass buttons left and right, then an
// optional small kicker and the large title.
import type { ReactNode } from 'react';
import { router } from 'expo-router';
import { Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { GlassButton } from './parts';
import { Txt } from './Text';
import { usePalette } from './tokens';

export function Nav({ title, kicker, right, back = true, backLabel = '' }: { title?: string; kicker?: string; right?: ReactNode; back?: boolean; backLabel?: string }) {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  return (
    <View style={{ paddingTop: insets.top }}>
      <View style={{ height: 56, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 16 }}>
        {back ? <GlassButton icon="chev-l" label={backLabel} onPress={() => router.back()} /> : <View />}
        {right}
      </View>
      {title ? (
        <View style={{ paddingHorizontal: 20 }}>
          {kicker ? <Text style={{ fontSize: 15, lineHeight: 20, fontWeight: '500', color: p.tx2 }}>{kicker}</Text> : null}
          <Txt v="d1" accessibilityRole="header">{title}</Txt>
        </View>
      ) : null}
    </View>
  );
}
