// A computer's chats: grouped by window (its folder), those waiting for the user first.
import { useEffect, useLayoutEffect, useMemo, useState } from 'react';
import { router, useLocalSearchParams, useNavigation } from 'expo-router';
import { Alert, Pressable, RefreshControl, SectionList, Text, View } from 'react-native';
import type { ChatSummary } from '../../link/connection';
import { fill, W } from '../../i18n';
import { Limits } from '../../limits';
import { accountsOf, type AccountUsage } from '../../link/usage';
import { useLink } from '../../state';
import { T } from '../../theme';
import { Button, Center, Dot, s, Spinner, stateColor } from '../../ui';

const RANK: Record<string, number> = { permission: 0, running: 1, starting: 1, error: 2 };
const stateOf = (c: ChatSummary) => (c.sleeping && c.state === 'idle' ? 'sleeping' : c.state);

export default function ComputerChats() {
  const { fp } = useLocalSearchParams<{ fp: string }>();
  const link = useLink();
  const navigation = useNavigation();
  const [refreshing, setRefreshing] = useState(false);
  const computer = link.computers.find((c) => c.fp === fp);
  const [accounts, setAccounts] = useState<AccountUsage[]>([]);
  const { connection, status } = link;

  // The accounts' limits: read when connected and each minute after; the computer reads the
  // services every few minutes, so more often would only repeat the same reading.
  useEffect(() => {
    if (!connection || status !== 'online') { return; }
    let gone = false;
    const read = async () => {
      const r = await connection.request({ t: 'accounts' }, 15000);
      if (!gone && r.ok) { setAccounts(accountsOf(r.data)); }
    };
    read();
    const timer = setInterval(read, 60000);
    return () => { gone = true; clearInterval(timer); };
  }, [connection, status]);

  useLayoutEffect(() => {
    navigation.setOptions({
      title: computer?.name || '',
      headerRight: () => (
        <Text
          accessibilityRole="button"
          style={{ color: T.emberHi, fontSize: 15 }}
          onPress={() => Alert.alert(W.forget, fill(W.forgetAsk, computer?.name || ''), [
            { text: W.cancel, style: 'cancel' },
            { text: W.forgetYes, style: 'destructive', onPress: async () => { await link.forget(String(fp)); router.dismissTo('/'); } },
          ])}
        >
          {W.forgetYes}
        </Text>
      ),
    });
  }, [navigation, computer?.name, fp, link]);

  const sections = useMemo(() => {
    const byWindow = new Map<string, ChatSummary[]>();
    for (const c of link.chats) {
      const k = c.windowLabel || '';
      byWindow.set(k, [...(byWindow.get(k) || []), c]);
    }
    const rank = (c: ChatSummary) => RANK[c.state] ?? 3;
    return [...byWindow.entries()]
      .map(([title, data]) => ({ title, data: [...data].sort((a, b) => rank(a) - rank(b) || String(a.nickname).localeCompare(String(b.nickname))) }))
      .sort((a, b) => Math.min(...a.data.map(rank)) - Math.min(...b.data.map(rank)));
  }, [link.chats]);

  if (!computer) { return <Spinner />; }
  if (link.status === 'forgotten') {
    return (
      <Center>
        <Text style={[s.body, { textAlign: 'center' }]}>{W.forgotten}</Text>
        <Button title={W.scan} onPress={async () => { await link.forget(computer.fp); router.replace('/pair'); }} />
      </Center>
    );
  }
  if (link.status !== 'online' && !link.chats.length) {
    if (link.status === 'connecting') { return <Spinner label={W.connecting} />; }
    return (
      <Center>
        <Text style={s.h2}>{W.offline}</Text>
        <Text style={[s.note, { marginTop: 10 }]}>{W.offlineHow}</Text>
        <Button title={W.retry} onPress={link.retry} />
        <Button kind="plain" title={W.scan} onPress={() => router.push('/pair')} />
      </Center>
    );
  }
  return (
    <View style={s.screen}>
      {link.status !== 'online' ? <Text style={[s.note, { padding: 8, backgroundColor: T.raise }]}>{link.status === 'connecting' ? W.connecting : W.offline}</Text> : null}
      <SectionList
        sections={sections}
        keyExtractor={(c) => c.key}
        refreshControl={<RefreshControl tintColor={T.muted} refreshing={refreshing} onRefresh={async () => {
          setRefreshing(true);
          const [, got] = await Promise.all([connection?.request({ t: 'list' }, 5000), connection?.request({ t: 'accounts' }, 15000)]);
          if (got && got.ok) { setAccounts(accountsOf(got.data)); }
          setRefreshing(false);
        }} />}
        renderSectionHeader={({ section }) => (section.title ? <Text style={[s.note, { textAlign: 'left', paddingHorizontal: 16, paddingTop: 14, paddingBottom: 4 }]}>{section.title}</Text> : null)}
        ListHeaderComponent={link.status === 'online' ? (
          <View style={{ paddingHorizontal: 16, paddingBottom: 4 }}>
            <Button testID="new-agent" kind="plain" title={`+ ${W.newAgent}`} onPress={() => router.push('/new')} />
          </View>
        ) : undefined}
        ListFooterComponent={<Limits accounts={accounts} />}
        ListEmptyComponent={<Text style={[s.note, { padding: 24 }]}>{W.none}</Text>}
        renderItem={({ item }) => {
          const state = stateOf(item);
          return (
            <Pressable accessibilityRole="button" style={s.row} onPress={() => router.push({ pathname: '/chat/[key]', params: { key: item.key, title: item.nickname } })}>
              <View style={{ width: 6, alignSelf: 'stretch', borderRadius: 3, backgroundColor: item.color || T.dim }} />
              <View style={{ flex: 1 }}>
                <Text style={[s.body, { fontWeight: '600' }]} numberOfLines={1}>{item.nickname}</Text>
                <Text style={[s.note, { textAlign: 'left' }]} numberOfLines={1}>{[item.toolName, item.accountLabel, item.title && item.title !== item.nickname ? item.title : ''].filter(Boolean).join(' · ')}</Text>
              </View>
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
                <Dot color={stateColor(state)} />
                <Text style={{ color: state === 'permission' ? T.warn : T.muted, fontSize: 13 }}>{W.states[state] || state}</Text>
              </View>
            </Pressable>
          );
        }}
      />
    </View>
  );
}
