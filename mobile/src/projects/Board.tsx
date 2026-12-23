// Pano: the project's items by what they need now (waiting for you, at work, in review), the
// phone's short form of the desktop's board.
import { router } from 'expo-router';
import { Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { isLeaf, lastChat, stateOf, type Indexed, type StateKind } from './model';
import { C, MONO, z } from './theme';
import { Note, Tag } from './ui';
import { PW } from './words';

const GROUPS: StateKind[] = ['you', 'run', 'rev'];

export function Board({ P }: { P: Indexed }) {
  const leaves = P.under(P.rootId).filter((x) => isLeaf(P, x));
  const groups = GROUPS.map((k) => ({ k, list: leaves.filter((x) => stateOf(P, x) === k) })).filter((g) => g.list.length);
  return (
    <ScrollView contentContainerStyle={{ paddingBottom: z(40) }}>
      {!groups.length ? <Note text={PW.noReview} /> : null}
      {groups.map((g) => (
        <View key={g.k}>
          <Text style={s.lbl}>{PW.stateLong[g.k]}</Text>
          {g.list.map((it) => {
            const chat = lastChat(it);
            return (
              <Pressable key={it.id} onPress={() => router.push({ pathname: g.k === 'rev' ? '/project/[id]/review/[item]' : '/project/[id]/item/[item]', params: { id: P.id, item: it.id } })} style={({ pressed }) => [s.row, pressed && { backgroundColor: C.bg2 }]}>
                <Text style={s.num}>{it.number}</Text>
                <View style={{ flex: 1, minWidth: 0 }}>
                  <Text style={s.title} numberOfLines={1}>{it.title}</Text>
                  {chat ? <Text style={s.sub} numberOfLines={1}>{chat.nickname}</Text> : null}
                </View>
                <Tag kind={g.k} />
              </Pressable>
            );
          })}
        </View>
      ))}
    </ScrollView>
  );
}

const s = StyleSheet.create({
  lbl: { color: C.tx3, fontSize: z(11), fontWeight: '600', letterSpacing: 0.6, paddingHorizontal: z(18), paddingTop: z(8), paddingBottom: z(6) },
  row: { flexDirection: 'row', alignItems: 'center', gap: z(10), paddingVertical: z(9), paddingHorizontal: z(16), borderBottomWidth: 1, borderBottomColor: C.hair },
  num: { fontFamily: MONO, fontSize: z(10.5), color: C.tx3, width: z(40) },
  title: { color: C.tx, fontSize: z(13) },
  sub: { color: C.tx3, fontSize: z(11), marginTop: 2 },
});
