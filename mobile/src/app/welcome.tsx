// The first start, before any computer is paired: what the app is and the ways to pair.
import { Redirect, router } from 'expo-router';
import { ScrollView, Text, View } from 'react-native';
import { W } from '../i18n';
import { useLink } from '../state';
import { Button, s } from '../ui';

export default function Welcome() {
  const link = useLink();
  if (link.loaded && link.computers.length) { return <Redirect href="/" />; }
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
