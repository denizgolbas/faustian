// A permission as a native sheet (direction B, perm): who asks and on which computer and account,
// the question in large type, the command whole, where it runs, then Allow, Always (with Face ID)
// and Deny. Opened from Şimdi's card; the answer goes to the computer at once.
import { router, useLocalSearchParams } from 'expo-router';
import { View } from 'react-native';
import * as Haptics from 'expo-haptics';
import { waitingPermission } from '../chat/model';
import { fill } from '../i18n';
import { useFollowed } from '../now/hooks';
import { questionOf } from '../now/model';
import { headlineOf } from '../now/headline';
import { commandOf } from '../now/inbox';
import { postDecision } from '../now/decide';
import { useLink } from '../state';
import { Avatar, Button, Cmd, GlassButton, Icon, Sheet, Spin, Txt, usePalette } from '../b';
import { confirmOwner } from '../b/faceid';
import { currentPrefs } from '../b/prefs';
import { B } from '../b/words';

const P = B.perm;

export default function Permission() {
  const { key } = useLocalSearchParams<{ key: string }>();
  const link = useLink();
  const p = usePalette();
  const chat = link.chats.find((c) => c.key === key);
  const followed = useFollowed(key ? [key] : [], true);
  const full = key ? followed.get(key) : undefined;
  const q = questionOf(full ? waitingPermission(full) : null);
  const options: { id: string; kind: string }[] = q && Array.isArray(q.item.options) ? q.item.options : [];
  const always = options.find((o) => o.kind === 'allow_always');
  const folder = String(full?.meta?.project || chat?.project || '');
  const command = commandOf(q);
  const h = q ? headlineOf(q.item, command, B.headline) : null;
  const account = [chat?.toolName, chat?.accountLabel].filter(Boolean).join(' ');

  const answer = async (option: string | undefined, faceId: string | null) => {
    if (!q || !key || !option) { return; }
    if (faceId && !(await confirmOwner(faceId))) { return; }
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
    if (await postDecision(link.connection, key, q.item.id, option)) { router.back(); }
  };

  return (
    <Sheet>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14 }}>
        {chat ? <Avatar name={chat.nickname} color={chat.color} tool={chat.tool} size="l" /> : null}
        <View style={{ flex: 1, minWidth: 0 }}>
          <Txt v="hl" numberOfLines={1}>{chat?.nickname || ''}</Txt>
          <Txt v="sub" numberOfLines={2}>{[chat?.project, link.current?.name, account].filter(Boolean).join(' · ')}</Txt>
        </View>
        <GlassButton icon="x" label={P.close} solid size={36} onPress={() => router.back()} />
      </View>
      {!q ? (
        full && full.meta ? <Txt v="co" color={p.tx2} style={{ marginTop: 22 }}>{P.gone}</Txt> : <View style={{ marginTop: 30, marginBottom: 20 }}><Spin /></View>
      ) : (
        <>
          <Txt v="t1" style={{ marginTop: 22 }}>{h ? h.ask : command ? P.runThis : P.allowThis}</Txt>
          {command ? <View style={{ marginTop: 16 }}><Cmd big text={command} lines={6} /></View> : <Txt v="co" color={p.tx2} style={{ marginTop: 12 }}>{q.text}</Txt>}
          {h?.note ? (
            <View testID="perm-note" style={{ flexDirection: 'row', alignItems: 'center', gap: 10, marginTop: 14 }}>
              <Icon name={h.note.safe ? 'shield' : 'warn'} size={20} color={h.note.safe ? p.ok : p.wait} />
              <Txt v="co" color={p.tx2} style={{ flex: 1 }}>{h.note.text}</Txt>
            </View>
          ) : null}
          {folder ? (
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10, marginTop: 14 }}>
              <Icon name="folder" size={20} color={p.tx2} />
              <Txt v="co" color={p.tx2} style={{ flex: 1 }}>{fill(P.inFolder, folder)}</Txt>
            </View>
          ) : null}
          <Button testID="sheet-option-allow" kind="primary" size="wide" title={P.allow} style={{ marginTop: 24 }}
            onPress={() => answer(q.pair?.allow.id || q.choices[0]?.id, currentPrefs().lockEach ? P.faceIdAllow : null)} />
          <View style={{ flexDirection: 'row', gap: 10, marginTop: 10 }}>
            {always ? <Button testID="sheet-option-always" icon="faceid" title={P.always} style={{ flex: 1 }} onPress={() => answer(always.id, P.faceIdAlways)} /> : null}
            <Button testID="sheet-option-deny" kind="danger" title={P.deny} style={{ flex: 1 }} onPress={() => answer(q.pair?.deny.id, null)} />
          </View>
        </>
      )}
    </Sheet>
  );
}
