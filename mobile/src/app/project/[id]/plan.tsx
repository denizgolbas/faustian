// A planner's draft, to approve (B draws only its card on Projeler; this screen is drawn from the
// README's principles in the project screen's shapes): who proposed it, the steps in order as
// grey nodes with their parts and criteria, what changed since the planner's version before,
// what was taken out. One ember action, Onayla; discarding asks first.
import * as Haptics from 'expo-haptics';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { Alert, ScrollView, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { TYPE, usePalette } from '../../../b/tokens';
import { accountName, agentLook, useNow, useProject, useRead } from '../../../projects/data';
import { lastChat, since, type VersionItem } from '../../../projects/model';
import { ActionBar, Avatar, Button, Empty, Fade, GlassButton, Group, menu, Nav, openChat, Pill, Row, Section } from '../../../projects/parts';
import { draftView } from '../../../projects/view';
import { fillP, PW } from '../../../projects/words';

export default function PlanScreen() {
  const { id, item } = useLocalSearchParams<{ id: string; item?: string }>();
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const now = useNow();
  const { P, state, chats, accounts, op, refresh } = useProject(id);
  const at = P ? (item && P.byId.get(item)) || P.root : null;
  const versions = useRead(P && at ? () => op('plan.versions', { project: P.id, item: at.id }) : null, at ? `${at.id}:${P!.items.length}` : '', (d) => (Array.isArray(d?.versions) ? d.versions as { items: VersionItem[] }[] : []));
  const [busy, setBusy] = useState<'' | 'accept' | 'discard'>('');
  const [failed, setFailed] = useState('');

  if (!P || !at) {
    return (
      <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
        <Stack.Screen options={{ headerShown: false }} />
        <Nav />
        <Empty title={state === 'loading' ? PW.loading : state === 'offline' ? PW.offline : PW.noProject} />
      </View>
    );
  }

  const v = draftView(P, at.id, versions.data || []);
  const planner = lastChat(at, 'planner');
  const look = agentLook(planner, chats, accounts);
  const who = planner?.nickname || PW.planner;
  const started = planner?.started || 0;
  const meta = [started ? fillP(PW.ago, since(started, now, PW)) : '', accountName(look.account, look.chat)].filter(Boolean).join(' · ');
  const markText = (m: string) => (PW.marks[m] ? PW.marks[m] : m.startsWith('+') ? fillP(PW.critMore, m.slice(1)) : '');

  const run = async (what: 'accept' | 'discard') => {
    setBusy(what);
    setFailed('');
    const r = await op(what === 'accept' ? 'plan.accept' : 'plan.discard', { project: P.id, item: at.id });
    setBusy('');
    if (!r.ok) { setFailed(String(r.error || PW.failedAction)); Haptics.notificationAsync(Haptics.NotificationFeedbackType.Error).catch(() => {}); return; }
    Haptics.notificationAsync(what === 'accept' ? Haptics.NotificationFeedbackType.Success : Haptics.NotificationFeedbackType.Warning).catch(() => {});
    if (what === 'accept') { router.replace({ pathname: '/project/[id]', params: { id: P.id } }); } else if (router.canGoBack()) { router.back(); }
  };
  const discard = () => Alert.alert(PW.discardAsk, undefined, [{ text: PW.cancel, style: 'cancel' }, { text: PW.discard, style: 'destructive', onPress: () => run('discard') }]);
  const more = () => menu(undefined, [
    ...(look.chat ? [{ title: PW.talkPlanner, run: () => openChat(look.chat!) }] : []),
    { title: PW.refresh, run: () => refresh() },
    ...(v.steps.length ? [{ title: PW.discard, run: discard, destructive: true }] : []),
  ], PW.cancel);

  return (
    <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
      <Stack.Screen options={{ headerShown: false }} />
      <Nav title={PW.draft} sub={at.id === P.rootId ? P.title : `${P.title} · ${at.title}`} right={<GlassButton icon="more" label={PW.more} testID="plan-more" onPress={more} />} />
      {!v.steps.length ? <Empty title={PW.noDraft} /> : (
        <ScrollView contentContainerStyle={{ paddingHorizontal: 20, paddingTop: 14, paddingBottom: insets.bottom + 200 }}>
          <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14 }}>
            <Avatar size="l" name={look.name === '?' ? PW.planner : look.name} color={look.color} tool={look.tool} dim={!planner} />
            <View style={{ flex: 1, minWidth: 0 }}>
              <Text style={[TYPE.t2, { color: pal.tx, letterSpacing: -0.3 }]} numberOfLines={2}>{v.steps.length === 1 ? fillP(PW.proposedOne, who) : fillP(PW.proposed, who, v.steps.length)}</Text>
              {meta ? <Text style={[TYPE.sub, { color: pal.tx2, marginTop: 2 }]} numberOfLines={1}>{meta}</Text> : null}
            </View>
          </View>
          {at.description ? <Text style={{ fontSize: 17, lineHeight: 25, color: pal.tx, marginTop: 16 }}>{at.description}</Text> : null}

          <Section title={PW.steps} style={{ marginTop: 24 }} right={v.steps.length > 1 ? (v.mode === 'seq' ? PW.inOrder : PW.allTogether) : undefined} />
          <View style={{ paddingHorizontal: 2 }}>
            {v.steps.map((s, i) => {
              const kids = s.item.children || [];
              const crit = s.item.criteria.length;
              const lines = [
                kids.length ? fillP(PW.itemsN, kids.length) : '',
                crit ? (crit === 1 ? PW.critOne : fillP(PW.critN, crit)) : '',
              ].filter(Boolean).join(' · ');
              const after = s.item.after.length && i > 0 ? fillP(PW.afterT, s.item.after.join(', ')) : '';
              const mark = markText(s.mark);
              return (
                <View key={s.item.key || s.item.title} style={{ flexDirection: 'row', gap: 16, paddingBottom: 24 }}>
                  {i < v.steps.length - 1 ? <View style={{ position: 'absolute', left: 14, top: 34, bottom: 6, width: 2, borderRadius: 1, backgroundColor: pal.hair2 }} /> : null}
                  <View style={{ width: 30, height: 30, borderRadius: 15, backgroundColor: pal.s3, alignItems: 'center', justifyContent: 'center' }}>
                    <Text style={{ fontFamily: TYPE.d1.fontFamily, fontSize: 15, fontWeight: '700', color: pal.tx2 }}>{s.n}</Text>
                  </View>
                  <View style={{ flex: 1, minWidth: 0 }}>
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10, minHeight: 30 }}>
                      <Text style={[TYPE.hl, { flex: 1, color: pal.tx }]} numberOfLines={2}>{s.item.title}</Text>
                      {mark ? <Pill tone={s.mark === 'new' ? 'ok' : 'wait'} text={mark} /> : null}
                    </View>
                    {lines || after ? <Text style={[TYPE.sub, { color: pal.tx2 }]}>{[lines, after].filter(Boolean).join(' · ')}</Text> : null}
                    {s.item.description ? <Text style={[TYPE.co, { color: pal.tx2, marginTop: 4 }]} numberOfLines={3}>{s.item.description}</Text> : null}
                    {kids.length || crit ? (
                      <Group style={{ marginTop: 10, borderRadius: 20 }}>
                        {kids.map((c, j) => {
                          const m = markText(v.marks[c.title.trim().toLowerCase()] || '');
                          return <Row key={c.key || c.title} first={!j} inset={16} title={c.title} titleStyle={{ fontWeight: '500' }} right={m ? <Pill tone={m === PW.marks.new ? 'ok' : 'wait'} text={m} /> : undefined} sub={c.criteria.length ? (c.criteria.length === 1 ? PW.critOne : fillP(PW.critN, c.criteria.length)) : undefined} />;
                        })}
                        {s.item.criteria.map((c, j) => (
                          <Row key={`c${j}`} first={!kids.length && !j} inset={16} left={<View style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: pal.tx3, marginLeft: 4 }} />} title={c} titleStyle={{ color: pal.tx2, fontSize: 15, lineHeight: 20 }} />
                        ))}
                      </Group>
                    ) : null}
                  </View>
                </View>
              );
            })}
          </View>

          {v.removed.length ? (
            <>
              <Section title={PW.removed} style={{ marginTop: 6 }} right={String(v.removed.length)} />
              <Group>
                {v.removed.map((r, i) => <Row key={r.title} first={!i} title={r.title} titleStyle={{ color: pal.tx2, textDecorationLine: 'line-through' }} />)}
              </Group>
            </>
          ) : null}
          {failed ? <Text style={[TYPE.sub, { color: pal.err, marginTop: 16, textAlign: 'center' }]}>{failed}</Text> : null}
        </ScrollView>
      )}
      {v.steps.length ? (
        <>
          <Fade height={220} />
          <ActionBar note={v.total === 1 ? PW.approveNoteOne : fillP(PW.approveNote, v.total)}>
            <Button title={PW.discard} kind="red" style={{ flex: 1 }} testID="plan-discard" busy={busy === 'discard'} onPress={discard} />
            <Button title={PW.approve} kind="primary" style={{ flex: 1 }} testID="plan-accept" busy={busy === 'accept'} onPress={() => run('accept')} />
          </ActionBar>
        </>
      ) : null}
    </View>
  );
}
