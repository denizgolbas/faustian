// A chat's files, read only: what its agent touched or pointed at, then recent pictures and
// documents of its folders (the list the computer's preview panel shows). The computer decides
// what may be read (extension/remote/files.js); the app only asks and shows.
import { useCallback, useEffect, useLayoutEffect, useState } from 'react';
import { router, useLocalSearchParams, useNavigation } from 'expo-router';
import { RefreshControl, ScrollView, View } from 'react-native';
import { Group, Row, Spin, Txt, usePalette } from '../../b';
import { cardsOf, type FileCard } from '../../files/model';
import type { Reply } from '../../link/connection';
import { W } from '../../i18n';
import { useLink } from '../../state';

export default function Previews() {
  const { key } = useLocalSearchParams<{ key: string }>();
  const chatKey = String(key);
  const { connection, status } = useLink();
  const navigation = useNavigation();
  const p = usePalette();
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

  const center = (text: string, busy?: boolean) => (
    <View style={{ flex: 1, alignItems: 'center', justifyContent: 'center', padding: 24, gap: 12, backgroundColor: p.bg }}>
      {busy ? <Spin /> : null}
      <Txt v="sub" style={{ textAlign: 'center' }}>{text}</Txt>
    </View>
  );
  if (failed && !cards) { return center(failed); }
  if (!cards) { return center(status === 'online' ? W.loading : W.connecting, true); }

  const sections = ['chat', 'recent']
    .map((source) => ({ title: W.fileSources[source], data: cards.filter((c) => (c.source === 'recent' ? 'recent' : 'chat') === source) }))
    .filter((x) => x.data.length);
  return (
    <ScrollView
      style={{ flex: 1, backgroundColor: p.bg }}
      contentContainerStyle={{ paddingHorizontal: 20, paddingBottom: 40 }}
      refreshControl={<RefreshControl tintColor={p.tx3} refreshing={refreshing} onRefresh={async () => { setRefreshing(true); take(await ask()); setRefreshing(false); }} />}
    >
      {!sections.length ? <Txt v="sub" style={{ padding: 24, textAlign: 'center' }}>{W.noFiles}</Txt> : null}
      {sections.map((section) => (
        <Group key={section.title} header={section.title}>
          {section.data.map((item) => (
            <Row key={item.path} icon="file" title={item.name} sub={item.where} chevron onPress={() => router.push({ pathname: '/file', params: { chat: chatKey, path: item.path, name: item.name } })} />
          ))}
        </Group>
      ))}
    </ScrollView>
  );
}
