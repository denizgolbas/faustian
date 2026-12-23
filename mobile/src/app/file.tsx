// One file of a chat, read only. The computer checks the path against its rules and sends the
// content (large pictures in chunks, put together by the link); the app draws it natively.
import { useEffect, useLayoutEffect, useState } from 'react';
import { useLocalSearchParams, useNavigation } from 'expo-router';
import { View } from 'react-native';
import { Spin, Txt, usePalette } from '../b';
import { FileBody } from '../files/FileBody';
import { fileView, type FileView } from '../files/model';
import { W } from '../i18n';
import { useLink } from '../state';

export default function File() {
  const { chat, path, name } = useLocalSearchParams<{ chat: string; path: string; name?: string }>();
  const { connection, status } = useLink();
  const navigation = useNavigation();
  const p = usePalette();
  const [view, setView] = useState<FileView | null>(null);
  const title = String(name || String(path).split('/').pop() || '');

  useEffect(() => {
    if (!connection || status !== 'online') { return; }
    let gone = false;
    connection.request({ t: 'file', chat: String(chat), path: String(path) }, 180000).then((r) => { if (!gone) { setView(fileView(r, title)); } });
    return () => { gone = true; };
  }, [connection, status, chat, path, title]);

  useLayoutEffect(() => { navigation.setOptions({ title }); }, [navigation, title]);

  if (!view) {
    return (
      <View style={{ flex: 1, alignItems: 'center', justifyContent: 'center', gap: 12, backgroundColor: p.bg }}>
        <Spin />
        <Txt v="sub">{status === 'online' ? W.loading : W.connecting}</Txt>
      </View>
    );
  }
  return <View style={{ flex: 1, backgroundColor: p.bg }}><FileBody view={view} /></View>;
}
