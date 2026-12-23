// The first screen: a welcome with the two ways to pair when no computer is paired yet; otherwise
// the paired computers.
import { router } from 'expo-router';
import { FlatList, Pressable, ScrollView, Text, View } from 'react-native';
import { W } from '../i18n';
import { useLink } from '../state';
import { T } from '../theme';
import { Button, Dot, s, Spinner } from '../ui';

export default function Home() {
  const link = useLink();
  if (!link.loaded) { return <Spinner />; }
  if (!link.computers.length) { return <Welcome />; }
  return (
    <View style={s.screen}>
      <Text style={[s.note, { textAlign: 'left', paddingHorizontal: 16, paddingTop: 12, paddingBottom: 6 }]}>{W.computers}</Text>
      <FlatList
        data={link.computers}
        keyExtractor={(c) => c.fp}
        renderItem={({ item }) => {
          const here = link.current?.fp === item.fp;
          const color = here && link.status === 'online' ? T.ok : here && link.status === 'connecting' ? T.warn : T.dim;
          return (
            <Pressable testID="computer-row" accessibilityRole="button" style={s.row} onPress={() => { link.select(item.fp); router.push(`/computer/${encodeURIComponent(item.fp)}`); }}>
              <Dot color={color} />
              <View style={{ flex: 1 }}>
                <Text style={s.body}>{item.name || item.addresses[0]}</Text>
                {here && link.status === 'online' ? <Text style={[s.note, { textAlign: 'left' }]}>{link.via === 'tunnel' ? W.tunnel : W.wifi}</Text> : null}
              </View>
              <Text style={{ color: T.dim, fontSize: 22 }}>›</Text>
            </Pressable>
          );
        }}
        ListFooterComponent={<View style={{ padding: 16 }}><Button kind="plain" title={W.pairAnother} onPress={() => router.push('/pair')} /></View>}
      />
    </View>
  );
}

function Welcome() {
  return (
    <ScrollView style={s.screen} contentContainerStyle={{ flexGrow: 1, justifyContent: 'center', padding: 24 }}>
      <Text style={s.title}>{W.welcomeTitle}</Text>
      <Text style={[s.note, { marginTop: 14, fontSize: 16, lineHeight: 23 }]}>{W.welcomeBody}</Text>
      <Text style={[s.note, { marginTop: 22 }]}>{W.welcomeHow}</Text>
      <View style={{ marginTop: 18 }}>
        <Button testID="welcome-scan" title={W.scan} onPress={() => router.push('/pair')} />
        <Button testID="welcome-paste" kind="plain" title={W.paste} onPress={() => router.push({ pathname: '/pair', params: { mode: 'paste' } })} />
      </View>
    </ScrollView>
  );
}
