// A chat's files, read only: what its agent touched or pointed at, then recent pictures and
// documents of its folders (the list the computer's preview panel shows). The computer decides
// what may be read (extension/remote/files.js); the app only asks and shows.
import { useCallback, useEffect, useLayoutEffect, useState } from 'react';
import { router, useLocalSearchParams, useNavigation } from 'expo-router';
import { Pressable, RefreshControl, SectionList, Text, View } from 'react-native';
import { MONO } from '../../chat/Markdown';
import { cardsOf, type FileCard } from '../../files/model';
import type { Reply } from '../../link/connection';
import { W } from '../../i18n';
import { useLink } from '../../state';
import { T } from '../../theme';
import { Center, s, Spinner } from '../../ui';

export default function Previews() {
  const { key } = useLocalSearchParams<{ key: string }>();
  const chatKey = String(key);
  const { connection, status } = useLink();
  const navigation = useNavigation();
  const [cards, setCards] = useState<FileCard[] | null>(null);
  const [failed, setFailed] = useState('');
  const [refreshing, setRefreshing] = useState(false);

  const ask = useCallback(() => (connection ? connection.request({ t: 'previews', chat: chatKey }, 20000) : Promise.resolve({ ok: false, error: 'offline' } as Reply)), [connection, chatKey]);
  const take = useCallback((r: Reply) => {
    if (r.ok) { setCards(cardsOf(r.data)); setFailed(''); } else { setFailed(r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline); }
  }, []);

  useEffect(() => {
    if (status !== 'online') { return; }
    let gone = false;
    ask().then((r) => { if (!gone) { take(r); } });
    return () => { gone = true; };
  }, [status, ask, take]);
  useLayoutEffect(() => { navigation.setOptions({ title: W.files }); }, [navigation]);

  if (failed && !cards) { return <Center><Text style={s.note}>{failed}</Text></Center>; }
  if (!cards) { return <Spinner label={status === 'online' ? W.loading : W.connecting} />; }

  const sections = ['chat', 'recent']
    .map((source) => ({ title: W.fileSources[source], data: cards.filter((c) => (c.source === 'recent' ? 'recent' : 'chat') === source) }))
    .filter((x) => x.data.length);
  return (
    <View style={s.screen}>
      <SectionList
        sections={sections}
        keyExtractor={(c) => c.path}
        refreshControl={<RefreshControl tintColor={T.muted} refreshing={refreshing} onRefresh={async () => { setRefreshing(true); take(await ask()); setRefreshing(false); }} />}
        ListEmptyComponent={<Text style={[s.note, { padding: 24 }]}>{W.noFiles}</Text>}
        renderSectionHeader={({ section }) => <Text style={{ color: T.dim, fontSize: 12, fontWeight: '600', letterSpacing: 0.6, paddingHorizontal: 16, paddingTop: 16, paddingBottom: 4, backgroundColor: T.bg }}>{section.title}</Text>}
        renderItem={({ item }) => (
          <Pressable accessibilityRole="button" style={s.row} onPress={() => router.push({ pathname: '/file', params: { chat: chatKey, path: item.path, name: item.name } })}>
            <View style={{ flex: 1 }}>
              <Text style={[s.body, { fontFamily: MONO, fontSize: 15 }]} numberOfLines={1}>{item.name}</Text>
              <Text style={[s.note, { textAlign: 'left' }]} numberOfLines={1}>{item.where}</Text>
            </View>
            <Text style={{ color: T.dim, fontSize: 18 }}>›</Text>
          </Pressable>
        )}
      />
    </View>
  );
}
