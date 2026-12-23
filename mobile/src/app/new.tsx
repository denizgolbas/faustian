// A new agent on the computer: which account, then which folder (the known projects first, or
// any folder under the home folder), then the chat opens. The same three calls as the phone
// page's New agent (`accounts`, `folders`, `start`: extension/remote/client.js).
import { useCallback, useEffect, useLayoutEffect, useState } from 'react';
import { router, useNavigation } from 'expo-router';
import { Alert, FlatList, Pressable, ScrollView, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { foldersOf, type FolderList } from '../files/model';
import { W } from '../i18n';
import { useLink } from '../state';
import { T } from '../theme';
import { Button, Center, Dot, s, Spinner } from '../ui';

interface Account { id: string; toolName: string; label: string; color: string; signedIn: boolean; limits: string }

/** The accounts to pick from, each with its limits on one line (the page's usageLine). */
function accountsFrom(data: unknown): Account[] {
  if (!Array.isArray(data)) { return []; }
  return data.filter((a) => a && typeof a.id === 'string' && a.id).map((a) => ({
    id: a.id,
    toolName: String(a.toolName || a.tool || ''),
    label: String(a.label || ''),
    color: String(a.color || ''),
    signedIn: a.signedIn !== false,
    limits: (Array.isArray(a.usage) ? a.usage : []).filter((w: any) => w && typeof w.name === 'string')
      .map((w: any) => `${w.group ? w.group + ' ' : ''}${W.winShort[w.name] || W.win[w.name] || w.name} ${Math.round(Number(w.percent) || 0)}%`).join(' · '),
  }));
}

export default function NewAgent() {
  const { connection, status } = useLink();
  const navigation = useNavigation();
  const insets = useSafeAreaInsets();
  const [accounts, setAccounts] = useState<Account[] | null>(null);
  const [account, setAccount] = useState<Account | null>(null);
  const [folder, setFolder] = useState<FolderList | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState('');

  useEffect(() => {
    if (!connection || status !== 'online') { return; }
    let gone = false;
    connection.request({ t: 'accounts' }, 15000).then((r) => {
      if (gone) { return; }
      if (r.ok) { setAccounts(accountsFrom(r.data)); setFailed(''); } else { setFailed(r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline); }
    });
    return () => { gone = true; };
  }, [connection, status]);

  useLayoutEffect(() => {
    navigation.setOptions({ title: !account ? W.pickAccount : W.pickFolder });
  }, [navigation, account]);

  const open = useCallback(async (who: Account, at: string | null) => {
    if (!connection) { return; }
    setBusy(true);
    const r = await connection.request({ t: 'folders', path: at }, 15000);
    setBusy(false);
    const list = r.ok ? foldersOf(r.data) : null;
    if (!list) { Alert.alert(W.pickFolder, r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline); return; }
    setAccount(who);
    setFolder(list);
  }, [connection]);

  const start = useCallback(async (who: Account, path: string) => {
    if (!connection || busy) { return; }
    setBusy(true);
    const r = await connection.request({ t: 'start', account: who.id, folder: path }, 30000);
    setBusy(false);
    if (!r.ok || !r.data || typeof r.data.key !== 'string') { Alert.alert(W.newAgent, r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline); return; }
    // The chat takes the place of these steps: Back from it leads to the chats.
    router.replace({ pathname: '/chat/[key]', params: { key: r.data.key } });
  }, [connection, busy]);

  if (failed && !accounts) { return <Center><Text style={s.note}>{failed}</Text></Center>; }
  if (!accounts) { return <Spinner label={status === 'online' ? W.loading : W.connecting} />; }

  if (!account || !folder) {
    return (
      <View style={s.screen}>
        <FlatList
          data={accounts}
          keyExtractor={(a) => a.id}
          ListEmptyComponent={<Text style={[s.note, { padding: 24 }]}>{W.noAccounts}</Text>}
          renderItem={({ item }) => (
            <Pressable accessibilityRole="button" disabled={busy} style={s.row} onPress={() => open(item, null)}>
              <Dot color={item.color || T.dim} />
              <View style={{ flex: 1 }}>
                <Text style={[s.body, { fontWeight: '600' }]} numberOfLines={1}>{item.toolName} · {item.label}</Text>
                {item.limits || !item.signedIn ? <Text style={[s.note, { textAlign: 'left' }]} numberOfLines={2}>{item.signedIn ? item.limits : W.notSignedIn}</Text> : null}
              </View>
              <Text style={{ color: T.dim, fontSize: 18 }}>›</Text>
            </Pressable>
          )}
        />
      </View>
    );
  }

  return (
    <View style={s.screen}>
      <Text style={[s.note, { textAlign: 'left', paddingHorizontal: 16, paddingTop: 12 }]} numberOfLines={2}>{account.toolName} · {account.label}</Text>
      <Text style={{ color: T.text, fontSize: 14, paddingHorizontal: 16, paddingTop: 4, paddingBottom: 8 }} numberOfLines={2} selectable>{folder.display}</Text>
      <ScrollView style={{ flex: 1 }}>
        {folder.projects.length ? (
          <>
            <Text style={g.group}>{W.projects}</Text>
            {folder.projects.map((p) => (
              <Pressable key={p.path} accessibilityRole="button" disabled={busy} style={s.row} onPress={() => start(account, p.path)}>
                <View style={{ flex: 1 }}>
                  <Text style={[s.body, { fontWeight: '600' }]} numberOfLines={1}>{p.name}</Text>
                  <Text style={[s.note, { textAlign: 'left' }]} numberOfLines={1}>{p.display}</Text>
                </View>
              </Pressable>
            ))}
            <Text style={g.group}>{folder.display}</Text>
          </>
        ) : null}
        {folder.parent ? (
          <Pressable accessibilityRole="button" disabled={busy} style={s.row} onPress={() => open(account, folder.parent)}>
            <Text style={[s.body, { color: T.emberHi }]}>‹ {W.up}</Text>
          </Pressable>
        ) : null}
        {folder.folders.map((f) => (
          <Pressable key={f.path} accessibilityRole="button" disabled={busy} style={s.row} onPress={() => open(account, f.path)}>
            <Text style={[s.body, { flex: 1 }]} numberOfLines={1}>{f.name}</Text>
            <Text style={{ color: T.dim, fontSize: 18 }}>›</Text>
          </Pressable>
        ))}
      </ScrollView>
      <View style={{ paddingHorizontal: 16, paddingBottom: insets.bottom + 12, borderTopWidth: 1, borderTopColor: T.line }}>
        <Button testID="start-here" title={busy ? W.starting : W.here} disabled={busy} onPress={() => start(account, folder.path)} />
      </View>
    </View>
  );
}

const g = { group: { color: T.dim, fontSize: 12, fontWeight: '600' as const, letterSpacing: 0.6, paddingHorizontal: 16, paddingTop: 16, paddingBottom: 4 } };
