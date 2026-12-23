// Projeler (direction B, 03-projeler.html #projects): one card per project of the computer being
// looked at, three things each: its name, where it is, how far it got. A project waiting for you
// carries an amber pill; a planner's draft offers "Taslağa bak". Those waiting come first,
// finished ones last. The live strip and the tab bar float over the bottom.
import { router, Stack } from 'expo-router';
import { useState } from 'react';
import { RefreshControl, ScrollView, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Avatar, Bar, Button, Card, GlassButton, Pill, TYPE, usePalette } from '../../b';
import type { ChatSummary } from '../../link/connection';
import { useLink } from '../../state';
import { agentLook, useProjects, type Account } from '../../projects/data';
import type { Indexed } from '../../projects/model';
import { useDockInset } from '../../b/Dock';
import { Empty, Segs } from '../../projects/parts';
import { cardOf, rankOf } from '../../projects/view';
import { percent } from '../../i18n';
import { fillP, PW } from '../../projects/words';

export default function Projects() {
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const dock = useDockInset();
  const link = useLink();
  const { projects, accounts, chats, state, refresh } = useProjects();
  const [pulling, setPulling] = useState(false);
  const [query, setQuery] = useState<string | null>(null);
  const computer = link.current?.name || '';
  const q = (query || '').trim().toLocaleLowerCase(PW.locale);
  const list = [...projects]
    .filter((P) => !q || P.title.toLocaleLowerCase(PW.locale).includes(q))
    .sort((a, b) => rankOf(a) - rankOf(b) || cardOf(b).agents.length - cardOf(a).agents.length || a.title.localeCompare(b.title, PW.locale));
  const open = (P: Indexed) => router.push({ pathname: '/project/[id]', params: { id: P.id } });
  return (
    <View style={{ flex: 1, backgroundColor: pal.bg, paddingTop: insets.top }}>
      <Stack.Screen options={{ headerShown: false }} />
      <View style={{ height: 44, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 20, marginTop: 6 }}>
        <Text style={{ flex: 1, fontSize: 15, lineHeight: 20, fontWeight: '500', color: pal.tx2 }} numberOfLines={1}>
          {projects.length && computer ? fillP(projects.length === 1 ? PW.countOneOn : PW.countOn, projects.length, computer) : computer}
        </Text>
        <GlassButton icon={query === null ? 'search' : 'x'} label={PW.search} small testID="projects-search" onPress={() => setQuery(query === null ? '' : null)} />
      </View>
      <View style={{ paddingHorizontal: 20, paddingTop: 6 }}>
        <Text style={[TYPE.d1, { color: pal.tx, letterSpacing: -0.8 }]} accessibilityRole="header">{PW.title}</Text>
      </View>
      {query !== null ? (
        <TextInput
          testID="projects-search-field"
          autoFocus
          value={query}
          onChangeText={setQuery}
          placeholder={PW.searchHint}
          placeholderTextColor={pal.tx3}
          clearButtonMode="while-editing"
          returnKeyType="search"
          style={{ marginHorizontal: 20, marginTop: 14, height: 44, borderRadius: 15, paddingHorizontal: 16, backgroundColor: pal.s3, color: pal.tx, fontSize: 17 }}
        />
      ) : null}
      <ScrollView
        style={{ flex: 1 }}
        contentContainerStyle={{ paddingHorizontal: 20, paddingTop: 22, paddingBottom: dock, gap: 14 }}
        refreshControl={<RefreshControl tintColor={pal.tx3} refreshing={pulling} onRefresh={async () => { setPulling(true); await refresh(); setPulling(false); }} />}
      >
        {list.map((P) => <ProjectCard key={P.id} P={P} computer={computer} chats={chats} accounts={accounts} onPress={() => open(P)} />)}
        {!list.length ? <States state={state} searching={!!q && projects.length > 0} retry={() => refresh()} /> : null}
      </ScrollView>
    </View>
  );
}

function States({ state, searching, retry }: { state: string; searching: boolean; retry(): void }) {
  if (searching) { return <Empty title={PW.noMatch} />; }
  if (state === 'loading') { return <Empty title={PW.loading} />; }
  if (state === 'offline') { return <Empty title={PW.offline} text={PW.offlineText} />; }
  if (state === 'unsupported') { return <Empty title={PW.older} />; }
  if (state === 'failed') { return <Empty title={PW.failed} action={<Button title={PW.retry} onPress={retry} />} />; }
  return <Empty title={PW.empty} text={PW.emptyText} />;
}

function ProjectCard({ P, computer, chats, accounts, onPress }: { P: Indexed; computer: string; chats: ChatSummary[]; accounts: Account[]; onPress(): void }) {
  const pal = usePalette();
  const c = cardOf(P);
  const w = c.where;
  const where = w.kind === 'step' ? fillP(PW.where.step, w.n, w.title)
    : w.kind === 'together' ? fillP(PW.where.together, w.n)
      : w.kind === 'one' ? w.title
        : w.kind === 'done' ? PW.where.done
          : w.kind === 'draft' ? (w.n === 1 ? PW.where.draftOne : fillP(PW.where.draft, w.n))
            : PW.where.empty;
  const pill = c.pill?.kind === 'question' ? <Pill tone="wait" icon="eye" text={fillP(c.pill.n === 1 ? PW.pill.question : PW.pill.questions, c.pill.n)} />
    : c.pill?.kind === 'permission' ? <Pill tone="wait" icon="eye" text={fillP(c.pill.n === 1 ? PW.pill.permission : PW.pill.permissions, c.pill.n)} />
    : c.pill?.kind === 'review' ? <Pill tone="wait" icon="eye" text={fillP(PW.pill.review, c.pill.n)} />
      : c.pill?.kind === 'draft' ? <Pill tone="wait" icon="spark" text={PW.pill.draft} />
        : null;
  return (
    <Card onPress={onPress} testID={`project-${P.id}`}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12 }}>
        <Text style={[TYPE.t2, { flex: 1, color: pal.tx, letterSpacing: -0.3 }]} numberOfLines={1}>{P.title}</Text>
        {pill}
      </View>
      <Text style={[TYPE.sub, { color: pal.tx2, marginTop: 4 }]} numberOfLines={2}>{[where, computer].filter(Boolean).join(' · ')}</Text>
      {c.draftOnly ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12, marginTop: 16 }}>
          <Text style={[TYPE.co, { flex: 1, color: pal.tx2 }]}>{PW.draftNote}</Text>
          <Button size="sm" title={PW.seeDraft} testID={`project-draft-${P.id}`} onPress={() => router.push({ pathname: '/project/[id]/plan', params: { id: P.id } })} />
        </View>
      ) : w.kind !== 'empty' ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 16, marginTop: 18 }}>
          <Text style={{ fontFamily: TYPE.d1.fontFamily, fontSize: 28, lineHeight: 30, fontWeight: '700', color: c.quiet ? pal.tx2 : pal.tx, fontVariant: ['tabular-nums'] }}>{percent(c.percent)}</Text>
          {c.segs.length ? <Segs parts={c.segs} dim={c.quiet} /> : <View style={{ flex: 1 }}><Bar thin value={c.percent / 100} /></View>}
        </View>
      ) : null}
      {c.agents.length ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10, marginTop: 16 }}>
          <View style={{ flexDirection: 'row' }}>
            {c.agents.slice(0, 3).map((a, i) => {
              const look = agentLook(a, chats, accounts);
              return <View key={a.sessionId} style={{ marginLeft: i ? -7 : 0, zIndex: 3 - i }}><Avatar size="s" name={look.name} color={look.color} ring={pal.s1} /></View>;
            })}
          </View>
          <Text style={[TYPE.sub, { flex: 1, color: pal.tx2 }]} numberOfLines={1}>{c.agents.length === 1 ? PW.agentOne : fillP(PW.agentsTogether, c.agents.length)}</Text>
        </View>
      ) : null}
    </Card>
  );
}
