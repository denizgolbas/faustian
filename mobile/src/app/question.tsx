// A question with choices (direction B, question), in a large sheet with the screen receding
// behind it: who asks, the question big, what the agent added, the choices a finger tall (the
// picked one framed in ember), "write something else" (it opens the chat), and one Send button.
import { useState } from 'react';
import { router, useLocalSearchParams } from 'expo-router';
import { Pressable, Text, View } from 'react-native';
import * as Haptics from 'expo-haptics';
import { waitingPermission } from '../chat/model';
import { fill } from '../i18n';
import { useFollowed } from '../now/hooks';
import { questionOf } from '../now/model';
import { postDecision } from '../now/decide';
import { useLink } from '../state';
import { Avatar, Button, EMBER, Icon, mix, Sheet, Spin, Txt, usePalette } from '../b';
import { B } from '../b/words';

export default function Question() {
  const { key } = useLocalSearchParams<{ key: string }>();
  const link = useLink();
  const p = usePalette();
  const chat = link.chats.find((c) => c.key === key);
  const followed = useFollowed(key ? [key] : [], true);
  const full = key ? followed.get(key) : undefined;
  const q = questionOf(full ? waitingPermission(full) : null);
  const [picked, setPicked] = useState<string | null>(null);
  const choice = picked ?? q?.choices[0]?.id ?? null;
  const detail = q ? String(q.item.detail || '').trim() : '';

  const send = async () => {
    if (!q || !key || !choice) { return; }
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
    if (await postDecision(link.connection, key, q.item.id, choice)) { router.back(); }
  };

  return (
    <Sheet full footer={q ? <Button testID="question-send" kind="primary" size="wide" title={B.question.send} disabled={!choice} onPress={send} /> : null}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14, marginTop: 4 }}>
        {chat ? <Avatar name={chat.nickname} color={chat.color} tool={chat.tool} size="l" /> : null}
        <View style={{ flex: 1, minWidth: 0 }}>
          <Txt v="hl" numberOfLines={1}>{fill(B.question.asks, chat?.nickname || '')}</Txt>
          <Txt v="sub" numberOfLines={1}>{[chat?.project, link.current?.name].filter(Boolean).join(' · ')}</Txt>
        </View>
      </View>
      {!q ? (
        full && full.meta ? <Txt v="co" color={p.tx2} style={{ marginTop: 24 }}>{B.perm.gone}</Txt> : <View style={{ marginTop: 40 }}><Spin /></View>
      ) : (
        <>
          <Txt v="t1" style={{ marginTop: 24 }}>{q.text}</Txt>
          {detail && detail !== q.text ? <Txt v="co" color={p.tx2} style={{ marginTop: 10 }}>{detail}</Txt> : null}
          <View style={{ marginTop: 24, gap: 10 }}>
            {q.choices.map((o) => {
              const on = o.id === choice;
              return (
                <Pressable
                  key={o.id}
                  testID="question-option"
                  accessibilityRole="radio"
                  accessibilityState={{ checked: on }}
                  onPress={() => { Haptics.selectionAsync().catch(() => {}); setPicked(o.id); }}
                  style={{ flexDirection: 'row', alignItems: 'center', gap: 14, minHeight: 64, paddingVertical: 14, paddingHorizontal: 18, borderRadius: 20, backgroundColor: on ? mix(EMBER.base, p.s2, 0.12) : p.dark ? p.s3 : '#f1f0ec', borderWidth: 2, borderColor: on ? EMBER.base : 'transparent' }}
                >
                  <View style={{ width: 26, height: 26, borderRadius: 13, alignItems: 'center', justifyContent: 'center', backgroundColor: on ? EMBER.base : 'transparent', borderWidth: on ? 0 : 2, borderColor: p.tx3 }}>
                    {on ? <Icon name="check" size={16} color={EMBER.on} weight={3} /> : null}
                  </View>
                  <Text style={{ flex: 1, fontSize: 17, lineHeight: 22, fontWeight: '500', color: p.tx }}>{o.label}</Text>
                </Pressable>
              );
            })}
            <Pressable
              testID="question-other"
              accessibilityRole="button"
              onPress={() => { router.back(); if (chat) { router.push({ pathname: '/chat/[key]', params: { key: chat.key, title: chat.nickname } }); } }}
              style={({ pressed }) => [{ flexDirection: 'row', alignItems: 'center', gap: 14, minHeight: 64, paddingVertical: 14, paddingHorizontal: 18, borderRadius: 20, backgroundColor: p.dark ? p.s3 : '#f1f0ec', borderWidth: 2, borderColor: 'transparent' }, pressed && { opacity: 0.8 }]}
            >
              <View style={{ width: 26, alignItems: 'center' }}><Icon name="pen" size={20} color={p.tx2} /></View>
              <Text style={{ flex: 1, fontSize: 17, fontWeight: '500', color: p.tx2 }}>{B.question.other}</Text>
            </Pressable>
          </View>
        </>
      )}
    </Sheet>
  );
}
