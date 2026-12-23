// İnceleme (direction B, 03-projeler.html #review): who finished an item and what it did, its
// criteria with their evidence, the reviewer's word, the change in short. At the bottom the two
// choices and what they lead to: accepting starts what waits for it. Items not in review open
// here too, without the choices.
import * as Haptics from 'expo-haptics';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { ScrollView, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Avatar, Button, GlassButton, Group, Icon, ItemRow, Section, TYPE, usePalette } from '../../../../b';
import { confirmOwner } from '../../../../b/faceid';
import { accountName, agentLook, useNow, useProject, useRead } from '../../../../projects/data';
import { lastChat, since } from '../../../../projects/model';
import { ActionBar, Empty, Fade, menu, Nav, openChat } from '../../../../projects/parts';
import { afterAccept, canStart, criteriaOf, diffOf, reviewNoteOf, stepNumber, workerOf } from '../../../../projects/view';
import { fillP, PW } from '../../../../projects/words';

export default function ItemScreen() {
  const { id, item } = useLocalSearchParams<{ id: string; item: string }>();
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const now = useNow();
  const { P, state, chats, accounts, op, refresh } = useProject(id);
  const it = P ? P.byId.get(String(item)) || null : null;
  const key = it ? `${it.id}:${it.status}:${it.updated}` : '';
  const detail = useRead(P && it ? () => op('item.get', { project: P.id, item: it.id }) : null, key, (d) => d);
  const diff = useRead(P && it ? () => op('item.diff', { project: P.id, item: it.id }) : null, key, diffOf);
  const [reopening, setReopening] = useState(false);
  const [comment, setComment] = useState('');
  const [busy, setBusy] = useState<'' | 'accept' | 'reopen'>('');
  const [failed, setFailed] = useState('');

  if (!P || !it) {
    return (
      <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
        <Stack.Screen options={{ headerShown: false }} />
        <Nav />
        <Empty title={state === 'loading' ? PW.loading : state === 'offline' ? PW.offline : PW.noProject} />
      </View>
    );
  }

  const log: any[] = Array.isArray(detail.data?.log) ? detail.data.log : [];
  const worker = workerOf(P, it);
  const look = agentLook(worker, chats, accounts);
  const review = it.status === 'done' || it.status === 'toReview';
  const running = it.status === 'running' || it.status === 'reopened';
  const name = worker?.nickname || '';
  const head = review ? (worker ? fillP(PW.finishedBy, name) : PW.part.rev) : running ? fillP(PW.workingBy, name) : it.status === 'accepted' ? PW.acceptedBy : PW.waitsStart;
  const when = Date.parse(it.updated);
  const meta = [Number.isFinite(when) ? fillP(PW.ago, since(when, now, PW)) : '', accountName(look.account, look.chat)].filter(Boolean).join(' · ');
  const step = stepNumber(P, it);
  const crit = criteriaOf(it, log);
  const met = crit.filter((c) => c.met).length;
  const note = reviewNoteOf(log);
  const reviewer = lastChat(it, 'reviewer');
  const rlook = agentLook(reviewer, chats, accounts);
  const files = diff.data?.files || [];
  const add = files.reduce((n, f) => n + f.add, 0);
  const del = files.reduce((n, f) => n + f.del, 0);
  const next = afterAccept(P, it);
  const nextText = !next ? PW.acceptCloses
    : next.kind === 'step' ? fillP(PW.acceptStep, next.n, next.title)
      : fillP(next.titles.length > 1 ? PW.acceptStartsMany : PW.acceptStarts, next.titles.slice(0, 2).join(', ') + (next.titles.length > 2 ? '…' : ''));
  const chat = look.chat;
  const startable = !chat && canStart(P, it);
  const start = () => menu(PW.startWhich, accounts.map((a) => ({
    title: [a.toolName, a.label].filter(Boolean).join(' ') + (a.used >= 100 ? ` · ${PW.full}` : ''),
    run: async () => {
      setBusy('accept');
      const r = await op('item.start', { project: P.id, item: it.id, account: a.id });
      setBusy('');
      if (!r.ok) { setFailed(String(r.error || PW.failedAction)); return; }
      Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
    },
  })), PW.cancel);

  const run = async (what: 'accept' | 'reopen') => {
    // Accepting starts what waits for it: the owner confirms it with Face ID (README, review).
    if (what === 'accept' && !(await confirmOwner(PW.faceIdAccept))) { return; }
    setBusy(what);
    setFailed('');
    const r = await op(what === 'accept' ? 'item.accept' : 'item.reopen', { project: P.id, item: it.id, ...(what === 'reopen' ? { comment: comment.trim() } : {}) });
    setBusy('');
    if (!r.ok) { setFailed(String(r.error || PW.failedAction)); Haptics.notificationAsync(Haptics.NotificationFeedbackType.Error).catch(() => {}); return; }
    Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
    if (router.canGoBack()) { router.back(); }
  };
  const more = () => menu(undefined, [
    ...(chat ? [{ title: PW.openChat, run: () => openChat(chat) }] : []),
    { title: PW.refresh, run: () => refresh() },
  ], PW.cancel);

  return (
    <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
      <Stack.Screen options={{ headerShown: false }} />
      <Nav title={it.title} sub={step ? fillP(PW.stepOf, P.title, step) : P.title} right={<GlassButton icon="more" label={PW.more} testID="item-more" onPress={more} />} />
      <ScrollView contentContainerStyle={{ paddingHorizontal: 20, paddingTop: 14, paddingBottom: insets.bottom + (review ? 200 : chat || startable ? 130 : 40) }} keyboardShouldPersistTaps="handled">
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14 }}>
          {worker ? <Avatar size="l" name={look.name} color={look.color} tool={look.tool} /> : (
            <View style={{ width: 56, height: 56, borderRadius: 19, backgroundColor: pal.s3, alignItems: 'center', justifyContent: 'center' }}>
              <Icon name={it.status === 'accepted' || review ? 'check' : 'more'} color={review ? pal.wait : it.status === 'accepted' ? pal.ok : pal.tx3} size={26} weight={2.2} />
            </View>
          )}
          <View style={{ flex: 1, minWidth: 0 }}>
            <Text style={[TYPE.t2, { color: pal.tx, letterSpacing: -0.3 }]} numberOfLines={2}>{head}</Text>
            {meta ? <Text style={[TYPE.sub, { color: pal.tx2, marginTop: 2 }]} numberOfLines={1}>{meta}</Text> : null}
          </View>
        </View>
        {it.result || it.description ? <Text style={{ fontSize: 17, lineHeight: 25, color: pal.tx, marginTop: 16 }}>{it.result || it.description}</Text> : null}

        {crit.length ? (
          <>
            <Section title={PW.criteria} style={{ marginTop: 24 }} right={<Text style={{ color: met === crit.length ? pal.ok : pal.wait, fontSize: 16, fontWeight: '600', fontFamily: TYPE.d1.fontFamily }}>{met} / {crit.length}</Text>} />
            <Group flat>
              {crit.map((c, i) => (
                <ItemRow
                  key={i}
                  leading={c.met ? <Icon name="check" color={pal.ok} weight={2.4} /> : <View style={{ width: 24, alignItems: 'center' }}><View style={{ width: 12, height: 12, borderRadius: 6, borderWidth: 2, borderColor: c.met === false ? pal.wait : pal.tx3 }} /></View>}
                  title={c.text}
                  sub={c.evidence || PW.noEvidence}
                />
              ))}
            </Group>
          </>
        ) : null}

        {note ? (
          <>
            <Section title={PW.reviewer} style={{ marginTop: 24 }} />
            <Group flat>
              <ItemRow
                leading={<Avatar size="s" name={rlook.name} color={rlook.color} tool={rlook.tool} />}
                title={fillP(note.verdict === 'reopen' ? PW.reopenAsked : PW.reviewed, reviewer?.nickname || PW.someone)}
                sub={note.comment || undefined}
                subColor={pal.tx2}
              />
              {note.findings.map((f, i) => (
                <ItemRow key={i} title={f.text} sub={f.file ? `${f.file}${f.line ? `:${f.line}` : ''}` : undefined} leading={<View style={{ width: 8, height: 8, borderRadius: 4, marginHorizontal: 12, backgroundColor: f.severity === 'high' ? pal.err : pal.wait }} />} />
              ))}
            </Group>
          </>
        ) : null}

        <Section
          title={PW.change}
          style={{ marginTop: 24 }}
          right={files.length ? <Text style={{ fontFamily: TYPE.d1.fontFamily, fontSize: 15, fontWeight: '600' }}><Text style={{ color: pal.ok }}>+{add}</Text>{'  '}<Text style={{ color: pal.err }}>−{del}</Text></Text> : undefined}
        />
        <Group flat>
          {files.length ? files.map((f, i) => (
            <ItemRow
              key={f.path}
              testID={`item-file-${i}`}
              leading={<Icon name="filediff" color={pal.tx2} size={20} />}
              title={f.path.split('/').pop() || f.path}
              right={<View style={{ flexDirection: 'row', gap: 10 }}>{f.add ? <Text style={{ color: pal.ok, fontFamily: TYPE.d1.fontFamily, fontSize: 15, fontWeight: '600' }}>+{f.add}</Text> : null}{f.del ? <Text style={{ color: pal.err, fontFamily: TYPE.d1.fontFamily, fontSize: 15, fontWeight: '600' }}>−{f.del}</Text> : null}</View>}
              chevron
              onPress={() => router.push({ pathname: '/project/[id]/diff', params: { id: P.id, item: it.id, file: String(i) } })}
            />
          )) : (
            <ItemRow title={diff.data ? (diff.data.why === 'noBranch' ? PW.noBranch : diff.data.why === 'noFolder' ? PW.noFolder : fillP(PW.noDiff, diff.data.base || 'main')) : diff.failed ? PW.failedAction : PW.loadingItem} titleColor={pal.tx2} />
          )}
        </Group>
        {failed ? <Text style={[TYPE.sub, { color: pal.err, marginTop: 16, textAlign: 'center' }]}>{failed}</Text> : null}
      </ScrollView>

      {review || chat || startable ? <Fade height={review ? 220 : 150} /> : null}
      {review ? (
        reopening ? (
          <ActionBar>
            <View style={{ flex: 1, gap: 10 }}>
              <TextInput
                testID="item-reopen-text"
                autoFocus
                multiline
                value={comment}
                onChangeText={setComment}
                placeholder={PW.reopenHint}
                placeholderTextColor={pal.tx3}
                style={{ minHeight: 80, maxHeight: 160, borderRadius: 17, padding: 14, paddingTop: 14, backgroundColor: pal.s3, color: pal.tx, fontSize: 17, lineHeight: 22 }}
              />
              <View style={{ flexDirection: 'row', gap: 10 }}>
                <Button title={PW.cancel} style={{ flex: 1 }} onPress={() => setReopening(false)} />
                <Button kind="primary" title={PW.reopenSend} style={{ flex: 1 }} testID="item-reopen-send" disabled={!comment.trim()} loading={busy === 'reopen'} onPress={() => run('reopen')} />
              </View>
            </View>
          </ActionBar>
        ) : (
          <ActionBar note={nextText}>
            <Button title={PW.reopen} style={{ flex: 1 }} testID="item-reopen" onPress={() => setReopening(true)} />
            <Button kind="primary" icon="faceid" title={PW.accept} style={{ flex: 1 }} testID="item-accept" loading={busy === 'accept'} onPress={() => run('accept')} />
          </ActionBar>
        )
      ) : startable ? (
        <View style={{ position: 'absolute', left: 20, right: 20, bottom: Math.max(insets.bottom, 16) }}>
          <Button size="wide" kind="primary" title={PW.start} testID="item-start" loading={busy === 'accept'} disabled={!accounts.length} onPress={start} />
        </View>
      ) : chat ? (
        <View style={{ position: 'absolute', left: 20, right: 20, bottom: Math.max(insets.bottom, 16) }}>
          <Button size="wide" kind={it.runtime?.question || it.needsYou ? 'primary' : 'plain'} title={it.runtime?.question ? PW.answer : it.needsYou ? PW.permit : PW.openChat} testID="item-chat" onPress={() => openChat(chat)} />
        </View>
      ) : null}
    </View>
  );
}
