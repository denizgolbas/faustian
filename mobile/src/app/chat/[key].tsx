// A chat, followed live, read only. This is milestone M1's plain view: messages as text, every
// other step as one line. The full native timeline (permission cards, diffs, the composer) is M2
// (docs/plans/mobile-app.md).
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { useLocalSearchParams, useNavigation } from 'expo-router';
import { FlatList, Text, View } from 'react-native';
import { W } from '../../i18n';
import { useLink } from '../../state';
import { T } from '../../theme';
import { s, Spinner } from '../../ui';

interface Item { id: string; kind: string; text?: string; title?: string; label?: string; [k: string]: unknown }

/** Applies a snapshot (`update` from the hub): items by id, in the snapshot's order. */
function apply(prev: { order: string[]; items: Map<string, Item> }, msg: any) {
  const items = msg.full ? new Map<string, Item>() : new Map(prev.items);
  for (const it of Array.isArray(msg.items) ? msg.items : []) { if (it && it.id) { items.set(String(it.id), it); } }
  const order: string[] = Array.isArray(msg.order) ? msg.order.map(String) : msg.full ? [...items.keys()] : prev.order;
  return { order, items };
}

export default function Chat() {
  const { key, title } = useLocalSearchParams<{ key: string; title?: string }>();
  const link = useLink();
  const navigation = useNavigation();
  const [chat, setChat] = useState<{ order: string[]; items: Map<string, Item> } | null>(null);
  const list = useRef<FlatList<Item>>(null);
  const summary = link.chats.find((c) => c.key === key);

  useLayoutEffect(() => { navigation.setOptions({ title: summary?.nickname || title || '' }); }, [navigation, summary?.nickname, title]);

  const { connection: conn, status, onUpdate } = link;
  useEffect(() => {
    if (!conn || status !== 'online') { return; }
    const stop = onUpdate(String(key), (msg) => setChat((prev) => apply(prev || { order: [], items: new Map() }, msg || {})));
    conn.request({ t: 'follow', chat: String(key) });
    return () => { stop(); conn.send({ t: 'unfollow', chat: String(key) }); };
  }, [key, conn, status, onUpdate]);

  if (!chat) { return <Spinner label={link.status === 'online' ? W.loading : W.connecting} />; }
  const items = chat.order.map((id) => chat.items.get(id)).filter((x): x is Item => !!x);
  return (
    <FlatList
      ref={list}
      style={s.screen}
      contentContainerStyle={{ padding: 14, gap: 10 }}
      data={items}
      keyExtractor={(it) => it.id}
      onContentSizeChange={() => list.current?.scrollToEnd({ animated: false })}
      ListEmptyComponent={<Text style={s.note}>{W.noItems}</Text>}
      renderItem={({ item }) => <Row item={item} />}
    />
  );
}

function Row({ item }: { item: Item }) {
  if (item.kind === 'user') {
    return (
      <View style={{ alignSelf: 'flex-end', maxWidth: '88%', backgroundColor: T.card, borderRadius: 14, padding: 12 }}>
        <Text selectable style={s.body}>{String(item.text || '')}</Text>
      </View>
    );
  }
  if (item.kind === 'agent') {
    return <Text selectable style={s.body}>{String(item.text || '')}</Text>;
  }
  const line = String(item.title || item.label || item.text || '').split('\n')[0];
  return (
    <Text style={{ color: T.muted, fontSize: 13 }} numberOfLines={2}>
      {`${item.kind}${line ? ` · ${line}` : ''}`}
    </Text>
  );
}
