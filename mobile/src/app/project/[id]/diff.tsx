// One file of an item's change (the review's Değişiklik rows open it): its lines against the
// base, added ones green and removed ones red, in the diff's mono type. Read only.
import { Stack, useLocalSearchParams } from 'expo-router';
import { ScrollView, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { TYPE, usePalette } from '../../../b/tokens';
import { useProject, useRead } from '../../../projects/data';
import { Empty, Nav } from '../../../projects/parts';
import { diffOf } from '../../../projects/view';
import { fillP, PW } from '../../../projects/words';

export default function DiffScreen() {
  const { id, item, file } = useLocalSearchParams<{ id: string; item: string; file: string }>();
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const { P, op } = useProject(id);
  const diff = useRead(P ? () => op('item.diff', { project: P.id, item: String(item) }) : null, `${item}`, diffOf);
  const f = diff.data?.files[Number(file) || 0];
  const name = f ? f.path.split('/').pop() || f.path : '';
  return (
    <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
      <Stack.Screen options={{ headerShown: false }} />
      <Nav title={name} sub={f ? `+${f.add}  −${f.del}` : undefined} />
      {!f ? <Empty title={diff.failed ? PW.failedAction : PW.loadingItem} /> : (
        <ScrollView contentContainerStyle={{ paddingHorizontal: 12, paddingTop: 8, paddingBottom: insets.bottom + 24 }}>
          <Text style={[TYPE.fn, { color: pal.tx3, marginHorizontal: 8, marginBottom: 10 }]} numberOfLines={2}>{f.path}</Text>
          <View style={{ backgroundColor: pal.s1, borderRadius: 18, borderWidth: 1, borderColor: pal.hair, paddingVertical: 8, overflow: 'hidden' }}>
            {f.lines.map((l, i) => (
              l.m === '@'
                ? <Text key={i} style={[TYPE.diff, { color: pal.tx3, paddingHorizontal: 12, paddingVertical: 4 }]} numberOfLines={1}>{l.t ? `@@ ${l.t}` : '@@'}</Text>
                : (
                  <View key={i} style={{ flexDirection: 'row', backgroundColor: l.m === '+' ? pal.add : l.m === '-' ? pal.del : 'transparent' }}>
                    <Text style={[TYPE.diff, { width: 40, textAlign: 'right', color: pal.tx3, paddingRight: 8 }]}>{l.n ?? ''}</Text>
                    <Text style={[TYPE.diff, { width: 14, color: l.m === '+' ? pal.ok : l.m === '-' ? pal.err : pal.tx3 }]}>{l.m === ' ' ? '' : l.m === '-' ? '−' : '+'}</Text>
                    <Text style={[TYPE.diff, { flex: 1, color: pal.tx, paddingRight: 10 }]}>{l.t}</Text>
                  </View>
                )
            ))}
            {f.more ? <Text style={[TYPE.fn, { color: pal.tx3, padding: 12 }]}>{fillP(PW.lines, f.more)}</Text> : null}
          </View>
        </ScrollView>
      )}
    </View>
  );
}
