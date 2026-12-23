// Şimdi (10-telefon, 10f): the computers as chips, then what waits for the user (permissions and
// questions, answered from here; an agent that failed; an account that is full or signed out),
// the agents at work, and where the user left off. Empty, it says what to do; when the computer
// cannot be reached, a thin strip says since when and how many messages wait.
import { useState } from 'react';
import { router, useIsFocused } from 'expo-router';
import { Alert, Pressable, RefreshControl, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import { waitingPermission } from '../../chat/model';
import { useOutbox } from '../../chat/outbox';
import { fill, LOCALE, W } from '../../i18n';
import type { ChatSummary } from '../../link/connection';
import { resetText } from '../../link/usage';
import { accountCards, ago, nowGroups, questionOf, roomOf, routeOf, type Question } from '../../now/model';
import { useAccounts, useFollowed, useLastSeen } from '../../now/hooks';
import { useLink } from '../../state';
import { C, MONO_FONT, z } from '../../theme';
import { ActionPair, Avatar, BigButton, Group, GroupRow, ScreenTitle, SectionLabel, StateCard, StateDot, Strip, Tag } from '../../ui';
import { U } from '../../words';

const N = U.now;

export default function Now() {
  const link = useLink();
  const insets = useSafeAreaInsets();
  const focused = useIsFocused();
  const accounts = useAccounts(focused);
  const g = nowGroups(link.chats);
  const followed = useFollowed(g.waiting.map((c) => c.key), focused);
  const [refreshing, setRefreshing] = useState(false);
  const name = link.current?.name || '';
  const online = link.status === 'online';
  const cards = online ? accountCards(accounts) : [];
  const busy = g.waiting.length + g.failed.length + cards.length;
  const newAgent = () => router.push('/new');

  const post = async (chat: string, msg: Record<string, unknown>) => {
    const r = await link.connection?.request({ t: 'post', chat, msg }, 15000);
    if (!r || !r.ok) { Alert.alert(W.notSent, r?.error && r.error !== 'timeout' ? r.error : undefined); }
  };
  const openChat = (c: ChatSummary) => router.push({ pathname: '/chat/[key]', params: { key: c.key, title: c.nickname } });

  return (
    <View style={{ flex: 1, backgroundColor: C.bg0 }}>
      <ScrollView
        contentContainerStyle={{ paddingTop: insets.top + z(4), paddingBottom: z(120) }}
        refreshControl={<RefreshControl tintColor={C.tx2} refreshing={refreshing} onRefresh={async () => {
          setRefreshing(true);
          if (online) { await link.connection?.request({ t: 'list' }, 5000); } else { link.retry(); }
          setRefreshing(false);
        }} />}
      >
        <ScreenTitle title={N.title} />
        <Chips />
        {!online ? <Offline name={name} /> : null}

        {busy ? <SectionLabel text={N.waiting} count={busy} /> : null}
        {g.waiting.map((c) => {
          const chat = followed.get(c.key);
          const q = questionOf(chat ? waitingPermission(chat) : null);
          return <WaitingCard key={c.key} chat={c} computer={name} q={q} onOpen={() => openChat(c)} onDecide={(option) => { if (q) { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); post(c.key, { type: 'decide', item: q.item.id, option }); } }} />;
        })}
        {g.failed.map((c) => (
          <StateCard key={c.key} testID="now-failed" tone="err" icon="✕" title={fill(N.errTitle, c.nickname)} text={N.errText}
            left={{ title: N.errOpen, onPress: () => openChat(c) }} right={{ title: N.errRestart, onPress: () => post(c.key, { type: 'restart' }) }} />
        ))}
        {cards.map(({ kind, account, window }) => {
          const label = [account.toolName, account.label].filter(Boolean).join(' ');
          if (kind === 'out') {
            return <StateCard key={account.id} tone="err" icon="!" title={fill(N.outTitle, label)} text={N.outText} right={{ title: N.otherAccount, onPress: newAgent }} />;
          }
          const win = window ? (W.win[window.name] || window.name) : '';
          const pct = String(Math.round(window?.percent || 100));
          const text = window && window.resetsAt ? fill(N.fullText, win, pct, resetText(window.resetsAt, W, LOCALE)) : fill(N.fullTextNoReset, win, pct);
          return <StateCard key={account.id} tone="wait" icon="◔" title={fill(N.fullTitle, label)} text={text} right={{ title: N.otherAccount, onPress: newAgent }} />;
        })}

        {g.running.length ? (
          <>
            <SectionLabel text={N.running} plainCount={g.running.length} />
            {g.running.map((c) => <AgentRow key={c.key} chat={c} computer={name} onPress={() => openChat(c)} />)}
          </>
        ) : !busy && online ? (
          <Empty room={roomOf(accounts)} onStart={newAgent} />
        ) : null}

        {g.rest.length ? (
          <>
            <SectionLabel text={N.resume} />
            <Group>
              {g.rest.slice(0, 8).map((c, i, all) => (
                <GroupRow
                  key={c.key}
                  testID="now-resume"
                  icon={<Avatar name={c.nickname} color={c.color} size="xs" />}
                  title={c.title && c.title !== c.nickname ? `${c.nickname} · ${c.title}` : c.nickname}
                  sub={[c.sleeping ? N.sleeping : N.ready, c.project, ago(Number(c.lastActivity) || 0, N)].filter(Boolean).join(' · ')}
                  onPress={() => openChat(c)}
                  last={i === all.length - 1}
                />
              ))}
            </Group>
          </>
        ) : null}
      </ScrollView>
      {online && (g.running.length || busy) ? (
        <Pressable testID="new-agent" accessibilityRole="button" onPress={newAgent} style={({ pressed }) => [n.fab, pressed && { opacity: 0.8 }]}>
          <Text style={n.fabText}>＋ {N.agent}</Text>
        </Pressable>
      ) : null}
    </View>
  );
}

/** One chip per paired computer (.mc): its state, and its way when it is not the same network. */
function Chips() {
  const link = useLink();
  if (!link.computers.length) { return null; }
  return (
    <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={n.chips}>
      {link.computers.map((c) => {
        const here = link.current?.fp === c.fp;
        const tone = !here ? 'idle' : link.status === 'online' ? 'run' : link.status === 'connecting' ? 'wait' : 'err';
        const route = here && link.status === 'online' && link.connection ? routeOf(link.connection.url) : null;
        return (
          <Pressable key={c.fp} testID="computer-chip" accessibilityRole="button" accessibilityHint={here ? undefined : N.other}
            onPress={() => (here ? router.push(`/computer/${encodeURIComponent(c.fp)}`) : link.select(c.fp))}
            style={[n.chip, here && n.chipOn]}>
            <StateDot tone={tone} />
            <Text style={[n.chipText, here && { color: C.tx }]} numberOfLines={1}>{c.name || c.addresses[0]}</Text>
            {route === 'tailscale' ? <Tag small tone="lilac" text="TS" /> : route === 'tunnel' ? <Tag small tone="sand" text={U.routes.tunnelShort} /> : null}
          </Pressable>
        );
      })}
    </ScrollView>
  );
}

/** The strip for a computer that cannot be reached: since when, the messages waiting, tap to retry. */
function Offline({ name }: { name: string }) {
  const link = useLink();
  const seen = useLastSeen();
  const waiting = useOutbox({ fp: link.current?.fp || '' }).length;
  if (link.status === 'connecting') { return <Strip>{fill(N.connecting, name)}</Strip>; }
  const [head, ...tail] = (seen ? fill(N.unseen, '\u0000', ago(seen, N)) : fill(N.unseenNow, '\u0000')).split('\u0000');
  return (
    <Strip testID="now-offline" onPress={link.retry}>
      {head}<Text style={{ color: C.tx, fontWeight: '600' }}>{name}</Text>{tail.join('')}
      {waiting ? ` · ${waiting === 1 ? N.queued1 : fill(N.queued, String(waiting))}` : ` · ${N.tapRetry}`}
    </Strip>
  );
}

/** A waiting card (.wc): who asks, on which computer and project, then the command or the question and its answers. */
function WaitingCard({ chat, computer, q, onDecide, onOpen }: { chat: ChatSummary; computer: string; q: Question | null; onDecide(option: string): void; onOpen(): void }) {
  return (
    <View style={n.wc} testID="now-waiting">
      <Pressable onPress={onOpen} style={n.wcHead} accessibilityRole="button" accessibilityHint={N.open}>
        <Avatar name={chat.nickname} color={chat.color} size="xs" />
        <Text style={n.wcName} numberOfLines={1}>{chat.nickname}</Text>
        <Text style={n.wcWhere} numberOfLines={1}>· {[computer, chat.project].filter(Boolean).join(' · ')}</Text>
      </Pressable>
      {!q ? (
        <Text style={n.wcQ}>{N.asking}…</Text>
      ) : q.pair ? (
        <>
          {q.code ? <Text style={n.code} numberOfLines={3}>{q.text}</Text> : <Text style={n.wcQ}>{q.text}</Text>}
          <ActionPair left={{ title: N.deny, onPress: () => onDecide(q.pair!.deny.id), testID: 'now-deny' }} right={{ title: N.allow, onPress: () => onDecide(q.pair!.allow.id), testID: 'now-allow' }} />
        </>
      ) : (
        <>
          <Text style={n.wcQ}>{q.text}</Text>
          <View style={{ gap: z(5) }}>
            {q.choices.map((o, i) => (
              <Pressable key={o.id} accessibilityRole="button" onPress={() => onDecide(o.id)} style={({ pressed }) => [n.opt, pressed && { opacity: 0.7 }]}>
                <Text style={n.optK}>{i + 1}</Text>
                <Text style={n.optText} numberOfLines={2}>{o.label}</Text>
              </Pressable>
            ))}
          </View>
        </>
      )}
    </View>
  );
}

/** An agent at work (.ag): its square, its name, what it works on, how long ago it last moved. */
function AgentRow({ chat, computer, onPress }: { chat: ChatSummary; computer: string; onPress(): void }) {
  const what = [chat.title && chat.title !== chat.nickname ? chat.title : '', chat.project || computer].filter(Boolean).join(' · ');
  return (
    <Pressable testID="now-running" accessibilityRole="button" onPress={onPress} style={({ pressed }) => [n.ag, pressed && { backgroundColor: C.bg1 }]}>
      <Avatar name={chat.nickname} color={chat.color} tool={chat.tool} />
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={n.agName} numberOfLines={1}>{chat.nickname}</Text>
        <Text style={n.agSub} numberOfLines={1}>{what || W.states[chat.state] || chat.state}</Text>
      </View>
      <Text style={n.agT}>{ago(Number(chat.lastActivity) || 0, N)}</Text>
    </Pressable>
  );
}

/** Nothing at work (.empty): what to do, and how much room the accounts have. */
function Empty({ room, onStart }: { room: { name: string; percent: number }[]; onStart(): void }) {
  return (
    <View>
      <View style={n.empty}>
        <View style={n.emptyBig}><Text style={{ color: C.ember, fontSize: z(26) }}>✦</Text></View>
        <Text style={n.emptyTitle}>{N.noneRunning}</Text>
        <Text style={n.emptyText}>{room.length ? fill(N.room, room.map((r) => fill(N.used, r.name, String(r.percent))).join(', ')) : N.roomNone}</Text>
      </View>
      <View style={{ marginHorizontal: z(12), marginBottom: z(10) }}>
        <BigButton testID="new-agent" primary title={`＋ ${N.giveWork}`} onPress={onStart} />
      </View>
    </View>
  );
}

const n = StyleSheet.create({
  chips: { gap: z(6), paddingHorizontal: z(16), paddingBottom: z(10) },
  chip: { flexDirection: 'row', alignItems: 'center', gap: z(5), height: z(24), paddingHorizontal: z(9), borderRadius: z(12), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line, maxWidth: z(180) },
  chipOn: { backgroundColor: C.bg3, borderColor: C.line2 },
  chipText: { color: C.tx2, fontSize: z(11), flexShrink: 1 },
  wc: { marginHorizontal: z(12), marginBottom: z(8), borderRadius: z(18), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.waitLine, padding: z(12) },
  wcHead: { flexDirection: 'row', alignItems: 'center', gap: z(8) },
  wcName: { color: C.tx, fontSize: z(13), fontWeight: '600', flexShrink: 0, maxWidth: '55%' },
  wcWhere: { color: C.tx3, fontSize: z(12), flex: 1 },
  wcQ: { color: C.tx, fontSize: z(13.5), lineHeight: z(19), marginTop: z(8), marginBottom: z(10) },
  code: { fontFamily: MONO_FONT, fontSize: z(12), color: C.tx, backgroundColor: C.bg0, borderRadius: z(8), overflow: 'hidden', paddingHorizontal: z(8), paddingVertical: z(6), marginTop: z(6), marginBottom: z(10) },
  opt: { flexDirection: 'row', alignItems: 'center', gap: z(8), minHeight: z(36), borderRadius: z(11), backgroundColor: C.bg3, borderWidth: 1, borderColor: C.line, paddingHorizontal: z(12), paddingVertical: z(6) },
  optK: { fontFamily: MONO_FONT, fontSize: z(11), color: C.tx3 },
  optText: { color: C.tx, fontSize: z(13), flex: 1 },
  ag: { flexDirection: 'row', alignItems: 'center', gap: z(10), paddingHorizontal: z(16), paddingVertical: z(8) },
  agName: { color: C.tx, fontSize: z(13.5), fontWeight: '600' },
  agSub: { color: C.tx3, fontSize: z(12) },
  agT: { fontFamily: MONO_FONT, fontSize: z(11), color: C.tx3 },
  fab: { position: 'absolute', right: z(16), bottom: z(14), height: z(46), paddingHorizontal: z(18), borderRadius: z(23), backgroundColor: C.emberBtn, flexDirection: 'row', alignItems: 'center', shadowColor: C.ember, shadowOpacity: 0.7, shadowRadius: 15, shadowOffset: { width: 0, height: 8 } },
  fabText: { color: C.emberInk, fontSize: z(14), fontWeight: '700' },
  empty: { alignItems: 'center', paddingHorizontal: z(24), paddingTop: z(26), paddingBottom: z(14) },
  emptyBig: { width: z(64), height: z(64), borderRadius: z(20), marginBottom: z(12), alignItems: 'center', justifyContent: 'center', backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line2 },
  emptyTitle: { color: C.tx, fontSize: z(17), fontWeight: '600', textAlign: 'center' },
  emptyText: { color: C.tx2, fontSize: z(13), lineHeight: z(19.5), marginTop: z(6), textAlign: 'center' },
});
