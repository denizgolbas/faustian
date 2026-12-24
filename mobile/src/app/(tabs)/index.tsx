// Şimdi (direction B, home-dark / home-light): an inbox, not a dashboard. The date, how many things
// wait for the user, and one big card for each: a permission (Deny / Allow, or swipe), a question,
// a project item to look at, an agent that stopped, an account that is full. Whoever works is in
// the live strip above the tab bar. Nothing waiting: a calm check. The computer out of reach: an
// amber banner with the messages that wait.
import { useState } from 'react';
import { router, useIsFocused } from 'expo-router';
import { Alert, Pressable, RefreshControl, ScrollView, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useOutbox } from '../../chat/outbox';
import { fill, LOCALE, W } from '../../i18n';
import type { ChatSummary } from '../../link/connection';
import { resetText } from '../../link/usage';
import { ago } from '../../now/model';
import { useLastSeen } from '../../now/hooks';
import { headlineOf } from '../../now/headline';
import { commandOf, useInbox, type InboxCard } from '../../now/inbox';
import { post, useDecisions } from '../../now/decide';
import { Swipe } from '../../now/Swipe';
import { useLink } from '../../state';
import { Avatar, Banner, Button, Card, Cmd, EmptyMark, Glass, GlassButton, Group, Icon, Kind, Row, Section, Txt, usePalette, type IconName, type KindTone } from '../../b';
import { canMark, followedChats, isImportant, setMark } from '../../now/follow';
import { F } from '../../now/followWords';
import { useDockInset } from '../../b/Dock';
import { ek } from '../../b/ek';
import { confirmOwner } from '../../b/faceid';
import { currentPrefs } from '../../b/prefs';
import { B } from '../../b/words';

const N = B.now;

/** "Çarşamba, 23 Aralık": the day and the date, in the phone's language. */
function today(): string {
  const d = new Date();
  try {
    return `${d.toLocaleDateString(LOCALE, { weekday: 'long' })}, ${d.toLocaleDateString(LOCALE, { day: 'numeric', month: 'long' })}`;
  } catch {
    return d.toDateString();
  }
}

export default function Now() {
  const link = useLink();
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const bottom = useDockInset();
  const focused = useIsFocused();
  const { cards } = useInbox(focused);
  const decisions = useDecisions();
  const [refreshing, setRefreshing] = useState(false);
  const computer = link.current?.name || '';
  const online = link.status === 'online';
  const answered = new Set(decisions.pending.map((d) => d.chat));
  const shown = cards.filter((c) => !(c.kind === 'perm' && answered.has(c.chat.key)));
  const count = shown.filter((c) => c.kind !== 'account').length;
  const dot = online ? p.ok : link.status === 'connecting' ? p.wait : p.err;
  const firstPerm = shown.find((c) => c.kind === 'perm');

  const openChat = (c: ChatSummary) => router.push({ pathname: '/chat/[key]', params: { key: c.key, title: c.nickname } });
  const answer = async (c: Extract<InboxCard, { kind: 'perm' }>, allow: boolean) => {
    if (!c.q?.pair) { return; }
    if (allow && currentPrefs().lockEach && !(await confirmOwner(B.perm.faceIdAllow))) { return; }
    decisions.decide({ chat: c.chat.key, item: c.q.item.id, option: allow ? c.q.pair.allow.id : c.q.pair.deny.id, allow, name: c.chat.nickname });
  };

  return (
    <View style={{ flex: 1, backgroundColor: p.bg }}>
      <ScrollView
        contentContainerStyle={{ paddingTop: insets.top, paddingBottom: bottom }}
        refreshControl={<RefreshControl tintColor={p.tx2} refreshing={refreshing} onRefresh={async () => {
          setRefreshing(true);
          if (online) { await link.connection?.request({ t: 'list' }, 5000); } else { link.retry(); }
          setRefreshing(false);
        }} />}
      >
        <View style={{ height: 44, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 20, marginTop: 4 }}>
          <Text style={{ fontSize: 15, lineHeight: 20, fontWeight: '500', color: p.tx2 }}>{today()}</Text>
          <GlassButton testID="computers" icon="laptop" small label={N.computers} dot={dot} onPress={() => router.push('/computers')} />
        </View>
        <View style={{ paddingHorizontal: 20, paddingTop: 6 }}>
          <Txt v="d1" accessibilityRole="header">{count ? (count === 1 ? N.waiting1 : fill(N.waiting, String(count))) : N.title}</Txt>
        </View>

        <View style={{ paddingHorizontal: 20, paddingTop: 22, gap: 14 }}>
          {!online ? <Offline name={computer} /> : null}
          {shown.map((c) => {
            switch (c.kind) {
              case 'perm':
                return (
                  <Swipe key={c.key} enabled={!!c.q?.pair} allowText={N.swipeAllow} denyText={N.swipeDeny} onAllow={() => answer(c, true)} onDeny={() => answer(c, false)}>
                    <PermCard card={c} computer={computer} hero={c === firstPerm} onAllow={() => answer(c, true)} onDeny={() => answer(c, false)} />
                  </Swipe>
                );
              case 'ask':
                return (
                  <Card key={c.key} testID="now-question" onPress={() => router.push({ pathname: '/question', params: { key: c.chat.key } })}>
                    <Who name={c.chat.nickname} color={c.chat.color} tool={c.chat.tool} where={[c.chat.project, computer]} kind={{ icon: 'ask', text: N.kindAsk }} />
                    <Txt v="t2" style={{ marginTop: 16 }} numberOfLines={3}>{c.q.text}</Txt>
                    <View style={{ flexDirection: 'row', alignItems: 'center', marginTop: 16 }}>
                      <Txt v="sub" style={{ flex: 1 }}>{c.q.choices.length === 1 ? N.options1 : fill(N.options, String(c.q.choices.length))}</Txt>
                      <Button size="sm" title={N.answer} iconRight="chev-r" onPress={() => router.push({ pathname: '/question', params: { key: c.chat.key } })} />
                    </View>
                  </Card>
                );
              case 'review':
                return (
                  <Card key={c.key} testID="now-review" onPress={() => router.push({ pathname: '/project/[id]/item/[item]', params: { id: c.P.id, item: c.it.id } })}>
                    <Who name={c.who.name} color={c.who.color} tool={c.who.tool} where={[c.who.name === c.P.title ? '' : c.P.title, computer]} kind={{ icon: 'eye', text: N.kindReview }} />
                    <Txt v="t2" style={{ marginTop: 16 }} numberOfLines={3}>{c.it.title}</Txt>
                  </Card>
                );
              case 'crashed':
                return (
                  <Card key={c.key} tone="err" testID="now-failed">
                    <Kind icon="warn" text={N.kindStopped} tone="err" />
                    <Txt v="t2" style={{ marginTop: 10 }}>{fill(N.crashedTitle, c.chat.nickname)}</Txt>
                    <Txt v="co" color={p.tx2} style={{ marginTop: 8 }}>{N.crashedText}</Txt>
                    <Button kind={firstPerm ? 'plain' : 'primary'} size="wide" icon="retry" title={N.restart} style={{ marginTop: 20 }}
                      onPress={() => post(link.connection, c.chat.key, { type: 'restart' })} />
                    <Button kind="ghost" size="wide" title={N.seeWhat} style={{ marginTop: 4, height: 44 }} onPress={() => openChat(c.chat)} />
                  </Card>
                );
              case 'account': {
                const { account, kind, window } = c.card;
                const label = [account.toolName, account.label].filter(Boolean).join(' ');
                const win = window ? (W.win[window.name] || window.name) : '';
                const pct = String(Math.round(window?.percent || 100));
                const text = kind === 'out' ? N.outText : window?.resetsAt ? fill(N.fullText, win, pct, resetText(window.resetsAt, W, LOCALE)) : fill(N.fullTextNoReset, win, pct);
                return (
                  <Card key={c.key} testID="now-account">
                    <Kind icon={kind === 'out' ? 'lock' : 'hour'} text={kind === 'out' ? N.kindOut : N.kindFull} tone={kind === 'out' ? 'err' : 'wait'} />
                    <Txt v="t2" style={{ marginTop: 10 }}>{fill(kind === 'out' ? N.outTitle : N.fullTitle, label)}</Txt>
                    <Txt v="co" color={p.tx2} style={{ marginTop: 8 }}>{text}</Txt>
                    {kind === 'full' ? <Button size="sm" title={N.whenOpens} iconRight="chev-r" style={{ marginTop: 16, alignSelf: 'flex-start' }} onPress={() => router.push('/full')} /> : null}
                  </Card>
                );
              }
            }
            return null;
          })}
        </View>

        <Followed onOpen={openChat} />
        {!shown.length && online ? <Empty /> : null}
      </ScrollView>
      {/* What scrolls up fades under the status bar instead of running into it. */}
      <View pointerEvents="none" style={{ position: 'absolute', top: 0, left: 0, right: 0, height: insets.top + 12, backgroundImage: `linear-gradient(to bottom, ${p.bg} 55%, ${p.bg}00)` }} />
      <UndoToast bottom={bottom - 24} pending={decisions.pending} onUndo={decisions.undo} />
    </View>
  );
}

/** Who a card is about: the avatar, the name, where it works, and on the right what kind of thing waits. */
function Who({ name, color, tool, where, kind }: { name: string; color?: string; tool?: string; where: (string | undefined)[]; kind: { icon: IconName; text: string; tone?: KindTone } }) {
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12 }}>
      <Avatar name={name} color={color} tool={tool} />
      <View style={{ flex: 1, minWidth: 0 }}>
        <Txt v="hl" style={{ lineHeight: 21 }} numberOfLines={1}>{name}</Txt>
        <Txt v="sub" style={{ lineHeight: 19 }} numberOfLines={1}>{where.filter(Boolean).join(' · ')}</Txt>
      </View>
      <Kind icon={kind.icon} text={kind.text} tone={kind.tone} />
    </View>
  );
}

/** A permission (the hero card when it is the first): who asks, what for, the command, Deny and Allow. */
function PermCard({ card, computer, hero, onAllow, onDeny }: { card: Extract<InboxCard, { kind: 'perm' }>; computer: string; hero: boolean; onAllow: () => void; onDeny: () => void }) {
  const { chat, q } = card;
  const open = () => router.push({ pathname: '/permission', params: { key: chat.key } });
  const p = usePalette();
  const command = commandOf(q);
  const h = q ? headlineOf(q.item, command, B.headline) : null;
  return (
    <Card tone={hero ? 'hero' : undefined} testID="now-waiting" onPress={open}>
      <Who name={chat.nickname} color={chat.color} tool={chat.tool} where={[chat.project, computer]} kind={{ icon: 'term', text: N.kindPerm, tone: 'wait' }} />
      <Txt v="t2" style={{ marginTop: 16 }} numberOfLines={3}>{!q ? N.wantsThis : h ? h.wants : command ? N.wantsCommand : q.text}</Txt>
      {command ? <View style={{ marginTop: 12 }}><Cmd text={command} lines={2} /></View> : h && q?.text ? <Txt v="co" color={p.tx2} style={{ marginTop: 6 }} numberOfLines={2}>{q.text}</Txt> : null}
      {q?.pair ? (
        <View style={{ flexDirection: 'row', gap: 10, marginTop: 18 }}>
          <Button testID="now-deny" title={N.deny} onPress={onDeny} style={{ flex: 1 }} />
          <Button testID="now-allow" kind={hero ? 'primary' : 'plain'} title={N.allow} onPress={onAllow} style={{ flex: 1 }} />
        </View>
      ) : null}
    </Card>
  );
}

/**
 * Takipte: the chats the owner follows (the star, now/follow.ts), important first, each with its
 * flag; a tap opens it. Its star and flag set or clear the marks on the computer.
 */
function Followed({ onOpen }: { onOpen: (c: ChatSummary) => void }) {
  const link = useLink();
  const p = usePalette();
  const list = followedChats(link.chats);
  if (!list.length) { return null; }
  const conn = link.status === 'online' ? link.connection : null;
  const mark = async (c: ChatSummary, flag: 'starred' | 'important', on: boolean) => {
    const r = await setMark(conn, c.key, flag, on);
    if (!r.ok && r.error !== 'unsupported') { Alert.alert(F.notSet, r.error && r.error !== 'timeout' ? r.error : undefined); }
  };
  const marks = canMark(conn);
  return (
    <View testID="now-followed" style={{ paddingHorizontal: 20 }}>
      <Section title={F.group} right={String(list.length)} />
      <Group>
        {list.map((c) => (
          <Row
            key={c.key}
            testID="now-followed-chat"
            leading={<Avatar name={c.nickname} color={c.color} tool={c.tool} size="s" />}
            title={c.nickname}
            bold
            sub={[c.title, c.project].filter(Boolean).join(' · ')}
            onPress={() => onOpen(c)}
            right={(
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 4 }}>
                <Pressable testID="now-followed-flag" accessibilityRole="button" accessibilityState={{ selected: isImportant(c) }} accessibilityLabel={F.important} disabled={!marks} hitSlop={8} onPress={() => mark(c, 'important', !isImportant(c))} style={{ padding: 6, opacity: marks || isImportant(c) ? 1 : 0 }}>
                  <Icon name={isImportant(c) ? 'flag-on' : 'flag'} size={18} color={isImportant(c) ? p.err : p.tx3} />
                </Pressable>
                <Pressable testID="now-followed-star" accessibilityRole="button" accessibilityLabel={F.unfollow} disabled={!marks} hitSlop={8} onPress={() => mark(c, 'starred', false)} style={{ padding: 6 }}>
                  <Icon name="star-on" size={18} color={p.emberTx} />
                </Pressable>
              </View>
            )}
          />
        ))}
      </Group>
    </View>
  );
}

/** The computer out of reach: since when, the messages that wait; a tap tries again. */
function Offline({ name }: { name: string }) {
  const link = useLink();
  const seen = useLastSeen();
  const waiting = useOutbox({ fp: link.current?.fp || '' }).length;
  if (link.status === 'connecting') {
    return <Banner icon="cloudoff" title={fill(N.connecting, ek(name, 'dat'))} />;
  }
  const lines = [seen ? fill(N.offlineSince, ago(seen, B.since)) : N.offlineNow];
  if (waiting) { lines.push(waiting === 1 ? N.queued1 : fill(N.queued, String(waiting))); }
  return <Banner testID="now-offline" icon="cloudoff" title={fill(N.offlineTitle, ek(name, 'dat'))} text={lines.join('\n')} onPress={link.retry} />;
}

/** Nothing waits (b.css .empty-mark): a calm check, a line, and a small New agent button. */
function Empty() {
  const p = usePalette();
  return (
    <View style={{ alignItems: 'center', paddingHorizontal: 36, marginTop: 74 }}>
      <EmptyMark icon="check" color={p.ok} />
      <Txt v="t2" style={{ marginTop: 30, textAlign: 'center' }}>{N.emptyTitle}</Txt>
      <Txt v="bd" color={p.tx2} style={{ marginTop: 10, textAlign: 'center' }}>{N.emptyText}</Txt>
      <Button testID="empty-new-agent" size="sm" icon="plus" title={N.newAgent} style={{ marginTop: 24 }} onPress={() => router.push('/new')} />
    </View>
  );
}

/** The toast after an answer (b.css .toast): what was done, and Undo while it has not gone yet. */
function UndoToast({ bottom, pending, onUndo }: { bottom: number; pending: { chat: string; allow: boolean; name: string }[]; onUndo: (chat: string) => void }) {
  const p = usePalette();
  const last = pending[pending.length - 1];
  if (!last) { return null; }
  return (
    <View pointerEvents="box-none" style={{ position: 'absolute', left: 0, right: 0, bottom: bottom + 14, alignItems: 'center' }}>
      <Glass radius={25} style={{ height: 50, flexDirection: 'row', alignItems: 'center', gap: 14, paddingLeft: 18, paddingRight: 8, maxWidth: '92%' }}>
        <Kind icon={last.allow ? 'check' : 'x'} text="" tone={last.allow ? 'ok' : 'err'} />
        <Text numberOfLines={1} style={{ fontSize: 16, fontWeight: '600', color: p.tx, flexShrink: 1, marginLeft: -6 }} accessibilityLiveRegion="polite">
          {fill(last.allow ? N.allowed : N.denied, ek(last.name, last.allow ? 'dat' : 'gen'))}
        </Text>
        <Pressable testID="now-undo" accessibilityRole="button" onPress={() => onUndo(last.chat)} style={({ pressed }) => [{ height: 36, borderRadius: 18, paddingHorizontal: 14, justifyContent: 'center', backgroundColor: p.s3 }, pressed && { opacity: 0.7 }]}>
          <Text style={{ fontSize: 15, fontWeight: '600', color: p.tx }}>{N.undo}</Text>
        </Pressable>
      </Glass>
    </View>
  );
}
