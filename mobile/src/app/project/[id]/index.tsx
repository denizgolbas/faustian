// Bir proje (direction B, 03-projeler.html #project): one number on top, then the steps in order
// with the current one open and its parts together, the later ones saying what they wait for.
// The screen's one job sits at the bottom: the review waiting, else the question, else the
// draft. `at` opens a part of the project the same way.
import * as Haptics from 'expo-haptics';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { Pressable, RefreshControl, ScrollView, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { TYPE, usePalette } from '../../../b/tokens';
import { useLink } from '../../../state';
import { agentLook, chatOf, useProject, type Account } from '../../../projects/data';
import { isLeaf, lastChat, percentOf, shares, type Indexed, type Item } from '../../../projects/model';
import { Avatar, Bar, Button, Card, Empty, Fade, GlassButton, menu, Nav, openChat, Ring, Section, alpha } from '../../../projects/parts';
import { Icon } from '../../../projects/icons';
import { agentOfPart, partState, stepsOf, waiting, type Step } from '../../../projects/view';
import { fillP, PW } from '../../../projects/words';
import type { ChatSummary } from '../../../link/connection';

export default function ProjectScreen() {
  const { id, at: atParam } = useLocalSearchParams<{ id: string; at?: string }>();
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const link = useLink();
  const { P, state, chats, accounts, op, refresh } = useProject(id);
  const [pulling, setPulling] = useState(false);
  if (!P) {
    return (
      <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
        <Stack.Screen options={{ headerShown: false }} />
        <Nav />
        <Empty title={state === 'loading' ? PW.loading : state === 'offline' ? PW.offline : PW.noProject} />
      </View>
    );
  }
  const at = (atParam && P.byId.get(atParam)) || P.root;
  const top = at.id === P.rootId;
  const { mode, steps } = stepsOf(P, at.id);
  const sh = shares(P, at);
  const pct = percentOf(P, at);
  const now = steps.find((s) => s.kind === 'now');
  const complete = !!(at.progress && at.progress.complete) || at.status === 'accepted';
  const started = sh.ok + sh.rv + sh.rn + sh.yu > 0;
  const head = complete ? PW.finished : mode === 'seq' && now ? fillP(PW.atStep, now.n) : started ? PW.together : PW.notStarted;
  const kicker = top ? [link.current?.name, steps.length ? fillP(mode === 'seq' ? PW.stepsN : PW.partsN, steps.length) : ''].filter(Boolean).join(' · ') : [P.title, at.number].filter(Boolean).join(' · ');
  const gate = P.config.depsNeed === 'done' ? PW.startsAfterDone : PW.startsAfter;

  // The one thing the screen offers: the longest waiting review, else a question, else a draft.
  const w = waiting(P, at.id);
  const chatFor = (it: Item | undefined) => (it ? chatOf(chats, (lastChat(it) || { sessionId: '' }).sessionId) : null);
  const qChat = chatFor(w.questions[0]);
  const pChat = chatFor(w.permissions[0]);
  const drafts = P.drafts(at.id).length;
  const job = w.reviews.length ? { title: fillP(PW.review, w.reviews[0].title), run: () => router.push({ pathname: '/project/[id]/item/[item]', params: { id: P.id, item: w.reviews[0].id } }) }
    : qChat ? { title: PW.answer, run: () => openChat(qChat) }
      : pChat ? { title: PW.permit, run: () => openChat(pChat) }
      : drafts ? { title: PW.seeDraft, run: () => router.push({ pathname: '/project/[id]/plan', params: { id: P.id, item: at.id } }) }
        : null;

  const setMode = async (m: 'seq' | 'par') => {
    const r = await op('item.mode', { project: P.id, item: at.id, mode: m });
    if (!r.ok) { menu(PW.modeFailed, [], 'OK'); return; }
    Haptics.selectionAsync().catch(() => {});
  };
  const more = () => menu(undefined, [
    ...(steps.length > 1 ? [{ title: mode === 'seq' ? PW.setPar : PW.setSeq, run: () => setMode(mode === 'seq' ? 'par' : 'seq') }] : []),
    { title: PW.refresh, run: () => refresh() },
  ], PW.cancel);

  return (
    <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
      <Stack.Screen options={{ headerShown: false }} />
      <Nav right={<GlassButton icon="more" label={PW.more} testID="project-more" onPress={more} />} />
      <ScrollView
        contentContainerStyle={{ paddingHorizontal: 20, paddingBottom: insets.bottom + (job ? 130 : 40) }}
        refreshControl={<RefreshControl tintColor={pal.tx3} refreshing={pulling} onRefresh={async () => { setPulling(true); await refresh(); setPulling(false); }} />}
      >
        <Text style={{ fontSize: 15, lineHeight: 20, fontWeight: '500', color: pal.tx2 }} numberOfLines={1}>{kicker}</Text>
        <Text style={[TYPE.d1, { color: pal.tx, letterSpacing: -0.8 }]} accessibilityRole="header">{at.title}</Text>

        <Card style={{ marginTop: 20, paddingVertical: 18, flexDirection: 'row', alignItems: 'center', gap: 18 }}>
          <Ring value={pct / 100} size={72} width={8}>
            <Text style={{ fontFamily: TYPE.d1.fontFamily, fontSize: 19, fontWeight: '700', color: pal.tx, fontVariant: ['tabular-nums'] }}>%{pct}</Text>
          </Ring>
          <View style={{ flex: 1 }}>
            <Text style={[TYPE.hl, { color: pal.tx }]}>{head}</Text>
            {sh.n ? <Text style={[TYPE.sub, { color: pal.tx2, marginTop: 2 }]}>{fillP(PW.accepted, sh.ok, sh.n)}</Text> : null}
          </View>
        </Card>

        {steps.length ? (
          <>
            <Section title={mode === 'seq' ? PW.order : PW.parts} action={steps.length > 1 ? { title: mode === 'seq' ? PW.inOrder : PW.allTogether, onPress: more } : undefined}  />
            {mode === 'seq' ? (
              <View style={{ paddingHorizontal: 2 }}>
                {steps.map((s, i) => <StepRow key={s.it.id} P={P} s={s} last={i === steps.length - 1} gate={gate} chats={chats} accounts={accounts} />)}
              </View>
            ) : (
              <Kids P={P} items={steps.map((s) => s.it)} chats={chats} accounts={accounts} />
            )}
          </>
        ) : <Empty title={PW.nothingHere} />}
      </ScrollView>
      {job ? (
        <>
          <Fade height={150} />
          <View style={{ position: 'absolute', left: 20, right: 20, bottom: Math.max(insets.bottom, 16) }}>
            <Button kind="primary" size="wide" title={job.title} testID="project-job" onPress={job.run} />
          </View>
        </>
      ) : null}
    </View>
  );
}

/** One step of the order (.st): its node on the line, its name, and the parts of the current one. */
function StepRow({ P, s, last, gate, chats, accounts }: { P: Indexed; s: Step; last: boolean; gate: string; chats: ChatSummary[]; accounts: Account[] }) {
  const pal = usePalette();
  const kids = P.children(s.it.id);
  const leaf = isLeaf(P, s.it);
  const sub = s.kind === 'done' ? PW.doneAccepted
    : s.kind === 'later' ? fillP(gate, s.n - 1)
      : leaf ? PW.part[partState(P, s.it)]
        : fillP(stepsOf(P, s.it.id).mode === 'seq' ? PW.nInOrder : PW.nTogether, kids.length);
  const open = () => (leaf ? router.push({ pathname: '/project/[id]/item/[item]', params: { id: P.id, item: s.it.id } }) : router.push({ pathname: '/project/[id]', params: { id: P.id, at: s.it.id } }));
  const node = s.kind === 'done'
    ? <View style={[st.node, { backgroundColor: pal.ok }]}><Icon name="check" color={pal.dark ? '#05301c' : '#ffffff'} size={16} weight={2.4} /></View>
    : s.kind === 'now'
      ? <View style={[st.node, { backgroundColor: pal.tx, borderWidth: 0, shadowOpacity: 0 }]}><Text style={[st.num, { color: pal.bg }]}>{s.n}</Text></View>
      : <View style={[st.node, { backgroundColor: pal.s3 }]}><Text style={[st.num, { color: pal.tx2 }]}>{s.n}</Text></View>;
  return (
    <View style={{ flexDirection: 'row', gap: 16, paddingBottom: 24 }}>
      {last ? null : <View style={{ position: 'absolute', left: 14, top: s.kind === 'now' ? 40 : 34, bottom: 6, width: 2, borderRadius: 1, backgroundColor: s.kind === 'done' ? alpha(pal.ok, 0.55) : pal.hair2 }} />}
      <View style={{ width: 30, alignItems: 'center' }}>
        {s.kind === 'now' ? <View style={{ position: 'absolute', top: -5, width: 40, height: 40, borderRadius: 20, backgroundColor: pal.hair2 }} /> : null}
        {node}
      </View>
      <View style={{ flex: 1, minWidth: 0 }}>
        <Pressable onPress={open} accessibilityRole="button" testID={`step-${s.it.id}`}>
          <Text style={[TYPE.hl, { lineHeight: 30, color: s.kind === 'later' ? pal.tx2 : pal.tx }]} numberOfLines={2}>{s.it.title}</Text>
          <Text style={[TYPE.sub, { color: s.kind === 'now' && leaf && ['question', 'permission', 'rev'].includes(partState(P, s.it)) ? pal.wait : pal.tx2 }]}>{sub}</Text>
        </Pressable>
        {s.kind === 'now' && kids.length ? <Kids P={P} items={kids} chats={chats} accounts={accounts} style={{ marginTop: 10 }} /> : null}
      </View>
    </View>
  );
}

/** The parts of a step together (.kids): who works on each, and what it is doing. */
function Kids({ P, items, chats, accounts, style }: { P: Indexed; items: Item[]; chats: ChatSummary[]; accounts: Account[]; style?: object }) {
  const pal = usePalette();
  return (
    <View style={[{ backgroundColor: pal.s1, borderColor: pal.hair, borderWidth: 1, borderRadius: 20, overflow: 'hidden' }, style]}>
      {items.map((it, i) => {
        const leaf = isLeaf(P, it);
        const ps = partState(P, it);
        const worker = agentOfPart(P, it);
        const look = agentLook(worker, chats, accounts);
        const sh = shares(P, it);
        const color = ps === 'question' || ps === 'permission' || ps === 'rev' ? pal.wait : ps === 'ok' ? pal.ok : pal.tx2;
        const sub = leaf || !sh.n ? PW.part[ps] : `${ps === 'todo' && sh.ok ? PW.waitsStart2 : PW.part[ps]} · ${sh.ok}/${sh.n}`;
        const open = () => (leaf ? router.push({ pathname: '/project/[id]/item/[item]', params: { id: P.id, item: it.id } }) : router.push({ pathname: '/project/[id]', params: { id: P.id, at: it.id } }));
        return (
          <View key={it.id}>
            {i ? <View style={{ position: 'absolute', top: 0, left: 58, right: 0, height: 1, backgroundColor: pal.hair }} /> : null}
            <Pressable onPress={open} accessibilityRole="button" testID={`part-${it.id}`} style={({ pressed }) => [{ flexDirection: 'row', alignItems: 'center', gap: 12, paddingVertical: 12, paddingHorizontal: 14 }, pressed && { backgroundColor: pal.s3 }]}>
              {worker ? <Avatar size="s" name={look.name} color={look.color} tool={look.tool} />
                : <View style={{ width: 32, height: 32, borderRadius: 11, backgroundColor: pal.s3, alignItems: 'center', justifyContent: 'center' }}>{ps === 'ok' ? <Icon name="check" color={pal.ok} size={18} weight={2.4} /> : <Text style={{ color: pal.tx3, fontSize: 13, fontWeight: '600' }}>{it.number.split('.').pop()}</Text>}</View>}
              <View style={{ flex: 1, minWidth: 0 }}>
                <Text style={{ fontSize: 16, lineHeight: 20, fontWeight: '500', color: pal.tx }} numberOfLines={1}>{it.title}</Text>
                <Text style={{ fontSize: 14, lineHeight: 18, color }} numberOfLines={1}>{sub}</Text>
              </View>
              {!leaf && sh.n && ps !== 'ok' ? <View style={{ width: 48 }}><Bar thin value={percentOf(P, it) / 100} /></View> : null}
              {ps === 'run' && leaf ? <View style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: pal.ok }} /> : null}
            </Pressable>
          </View>
        );
      })}
    </View>
  );
}

// A step's node (.st .node), 30 round.
const st = {
  node: { width: 30, height: 30, borderRadius: 15, alignItems: 'center' as const, justifyContent: 'center' as const },
  num: { fontFamily: TYPE.d1.fontFamily, fontSize: 15, fontWeight: '700' as const },
};
