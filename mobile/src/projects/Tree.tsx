// Ağaç (10b, second screen): the project's tree, each heading with its Sırayla / Birlikte and its
// count, each item with its state, who works on it, or what it waits for. Items ready to start are
// counted at the bottom and start with one tap, with the accounts Kadro shows.
import { useMemo, useState } from 'react';
import { router } from 'expo-router';
import { Alert, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import type { ChatSummary } from '../link/connection';
import type { Reply } from '../link/connection';
import { chatOf, type Account } from './data';
import { initials, isLeaf, modeOf, readyItems, since, staffOf, stateOf, waitsFor, type Indexed, type Item } from './model';
import { C, MONO, z } from './theme';
import { Badge, Mode, Tag } from './ui';
import { fillP, PW } from './words';

/** The items opened at first: those above what waits for you, or else above what is at work. */
function firstOpen(P: Indexed): Set<string> {
  const all = P.under(P.rootId);
  const pick = all.filter((x) => x.needsYou && isLeaf(P, x));
  const from = pick.length ? pick : all.filter((x) => isLeaf(P, x) && ['running', 'reopened', 'done', 'toReview'].includes(x.status)).slice(0, 1);
  const open = new Set<string>();
  for (const it of from) { for (const a of P.ancestors(it.id)) { open.add(a.id); } }
  return open;
}

export function Tree({ P, chats, accounts, op }: { P: Indexed; chats: ChatSummary[]; accounts: Account[]; op(name: string, args: Record<string, unknown>): Promise<Reply> }) {
  const [open, setOpen] = useState<Set<string>>(() => firstOpen(P));
  const [busy, setBusy] = useState(false);
  const now = Date.now();
  const rows = useMemo(() => {
    const out: { it: Item; depth: number }[] = [];
    const walk = (id: string, depth: number) => { for (const k of P.children(id)) { out.push({ it: k, depth }); if (open.has(k.id)) { walk(k.id, depth + 1); } } };
    walk(P.rootId, 0);
    return out;
  }, [P, open]);
  const ready = readyItems(P);
  const staffed = ready.map((it) => ({ it, account: staffOf(P, it)?.account || '' }));
  const allStaffed = staffed.every((x) => x.account && accounts.some((a) => a.id === x.account));

  const startAll = async (account?: string) => {
    setBusy(true);
    try {
      for (const x of staffed) {
        const r = await op('item.start', { project: P.id, item: x.it.id, account: account || x.account });
        if (!r.ok) { Alert.alert(PW.startFailed, r.error || ''); break; }
      }
    } finally { setBusy(false); }
  };
  const start = () => {
    if (allStaffed) { startAll(); return; }
    // Which account: the computer's, the emptiest first (Alert shows a few at most).
    const list = [...accounts].sort((a, b) => a.used - b.used).slice(0, 4);
    Alert.alert(PW.startPick, '', [...list.map((a) => ({ text: `${a.toolName} ${a.label}${a.used ? ` · %${Math.round(a.used)}` : ''}`, onPress: () => { startAll(a.id); } })), { text: PW.cancel, style: 'cancel' as const }]);
  };

  return (
    <View style={{ flex: 1 }}>
      <ScrollView contentContainerStyle={{ paddingBottom: ready.length ? z(120) : z(40) }}>
        {rows.map(({ it, depth }) => (
          <Row key={it.id} P={P} it={it} depth={depth} open={open.has(it.id)} now={now} chats={chats}
            onPress={() => {
              if (isLeaf(P, it)) { router.push({ pathname: '/project/[id]/item/[item]', params: { id: P.id, item: it.id } }); return; }
              const next = new Set(open);
              if (next.has(it.id)) { next.delete(it.id); } else { next.add(it.id); }
              setOpen(next);
            }}
            onLong={() => router.push({ pathname: '/project/[id]/item/[item]', params: { id: P.id, item: it.id } })}
          />
        ))}
      </ScrollView>
      {ready.length ? (
        <View style={s.sticky}>
          <View style={{ flex: 1, minWidth: 0 }}>
            <Text style={s.stickyT} numberOfLines={1}>{ready.length === 1 ? PW.readyOne : fillP(PW.readyN, ready.length)}</Text>
            <Text style={s.stickyS} numberOfLines={1}>{`${ready.slice(0, 3).map((x) => x.number).join(PW.locale === 'tr' ? ' ve ' : ' and ')}${ready.length > 3 ? '…' : ''} · ${allStaffed ? PW.readyWith : PW.readyPick}`}</Text>
          </View>
          <Pressable testID="start-ready" accessibilityRole="button" disabled={busy} onPress={start} style={({ pressed }) => [s.startBtn, (pressed || busy) && { opacity: 0.6 }]}>
            <Text style={s.startText}>{PW.start}</Text>
          </Pressable>
        </View>
      ) : null}
    </View>
  );
}

function Row({ P, it, depth, open, now, chats, onPress, onLong }: { P: Indexed; it: Item; depth: number; open: boolean; now: number; chats: ChatSummary[]; onPress(): void; onLong(): void }) {
  const leaf = isLeaf(P, it);
  const kind = stateOf(P, it);
  const mode = modeOf(P, it);
  const kids = P.children(it.id);
  const dim = kind === 'lock';
  let sub: React.ReactNode = null;
  if (!leaf) {
    const pr = it.progress;
    const headings = kids.filter((k) => !isLeaf(P, k)).length;
    const text = kind === 'ok' ? fillP(PW.itemsN, pr?.leaves || kids.length) : open && headings ? fillP(PW.subsN, kids.length) : pr && pr.total ? `${pr.done}/${pr.total}` : fillP(PW.itemsN, kids.length);
    const waits = kind === 'lock' ? waitsFor(P, it) : [];
    sub = (
      <View style={s.subRow}>
        {mode ? <Mode mode={mode} word={open} /> : null}
        <Text style={s.sub} numberOfLines={1}>{waits.length ? fillP(P.config.depsNeed === 'done' ? PW.whenDone : PW.whenAccepted, waits.map((w) => w.number).join(', ')) : text}</Text>
      </View>
    );
  } else {
    const st = staffOf(P, it);
    const chat = st?.own ? st.chat : null;
    const live = chatOf(chats, chat?.sessionId);
    if (kind === 'ok') {
      sub = <Text style={s.sub}>{PW.acceptedSub}</Text>;
    } else if (kind === 'lock') {
      const waits = waitsFor(P, it);
      sub = <Text style={s.sub} numberOfLines={1}>{fillP(P.config.depsNeed === 'done' ? PW.whenDone : PW.whenAccepted, waits.map((w) => w.number).join(', '))}</Text>;
    } else if (chat) {
      sub = (
        <View style={s.subRow}>
          <Badge text={initials(chat.nickname)} color={live?.color ? String(live.color) : C.teal} />
          <Text style={s.sub} numberOfLines={1}>{`${chat.nickname || '—'}${chat.started ? ` · ${since(chat.started, now, PW)}` : ''}`}</Text>
        </View>
      );
    }
  }
  return (
    <Pressable testID={`row-${it.number}`} onPress={onPress} onLongPress={onLong} style={({ pressed }) => [s.row, dim && { opacity: 0.55 }, pressed && { backgroundColor: C.bg2 }]}>
      <View style={s.ind}>
        <Text style={[s.num, { paddingLeft: depth * z(10) }]} numberOfLines={1}>{it.number}</Text>
        {!leaf ? <Text style={s.tw}>{open ? '▾' : '▸'}</Text> : null}
      </View>
      <View style={{ flex: 1, minWidth: 0 }}>
        <Text style={[s.title, !leaf && { fontWeight: '600' }]} numberOfLines={1}>{it.title}</Text>
        {sub}
      </View>
      <Tag kind={kind} />
    </Pressable>
  );
}

const s = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: z(8), paddingVertical: z(9), paddingHorizontal: z(14), borderBottomWidth: 1, borderBottomColor: C.hair, minHeight: z(52) },
  ind: { width: z(62), flexDirection: 'row', alignItems: 'center', gap: z(4) },
  num: { fontFamily: MONO, fontSize: z(10.5), color: C.tx3 },
  tw: { color: C.tx3, fontSize: z(10) },
  title: { color: C.tx, fontSize: z(13) },
  subRow: { flexDirection: 'row', alignItems: 'center', gap: z(5), marginTop: 2 },
  sub: { color: C.tx3, fontSize: z(11), marginTop: 2, flexShrink: 1 },
  sticky: { position: 'absolute', left: z(10), right: z(10), bottom: z(14), borderRadius: z(18), paddingVertical: z(10), paddingHorizontal: z(12), backgroundColor: 'rgba(30,30,36,0.97)', borderWidth: 1, borderColor: C.line2, flexDirection: 'row', alignItems: 'center', gap: z(10), shadowColor: '#000', shadowOpacity: 0.9, shadowRadius: 20, shadowOffset: { width: 0, height: 18 } },
  stickyT: { color: C.tx, fontSize: z(12.5), fontWeight: '600' },
  stickyS: { color: C.tx3, fontSize: z(11.5), marginTop: 1 },
  startBtn: { backgroundColor: C.ember, borderRadius: z(10), paddingHorizontal: z(14), height: z(32), alignItems: 'center', justifyContent: 'center' },
  startText: { color: C.emberInk, fontWeight: '700', fontSize: z(13) },
});
