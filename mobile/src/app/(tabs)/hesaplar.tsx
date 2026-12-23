// Hesaplar in direction B (04-isler-hesaplar.html, accounts): the computer's accounts by group (a
// segmented control when there are groups), the order the free ones come in when one fills up,
// and one card per account with a bar for each of its limits. A full one turns amber and says when
// it opens again (`accounts`, with the account's group; jobs/model byGroup).
import { useEffect, useState } from 'react';
import { Pressable, RefreshControl, ScrollView, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { accountColor, Card, Icon, LargeTitle, Note, Pill, SPACE, ToolLogo, Txt, TYPE, usePalette } from '../../b';
import { useDockInset } from '../../b/Dock';
import { useAccounts } from '../../jobs/api';
import { accountName, byGroup, clock, dayLabel, freeOrder, isFull, trAtTime, type AccountRow, type Limit } from '../../jobs/model';
import { balanceLine, IS_TR, J, meterName, pct, say } from '../../jobs/words';
import { useLink } from '../../state';

export default function Hesaplar() {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const dock = useDockInset();
  const { accounts, error, refresh } = useAccounts();
  const { chats, status, current } = useLink();
  const [group, setGroup] = useState('');
  const [now, setNow] = useState(() => Date.now());
  const [pulling, setPulling] = useState(false);
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 30000); return () => clearInterval(t); }, []);

  const groups = accounts ? byGroup(accounts, chats) : [];
  const named = groups.filter((g) => g.name);
  const shown = groups.find((g) => g.name === group) || groups[0] || null;
  const kicker = accounts ? (named.length ? say(J.accountsIn, accounts.length, named.length) : say(J.accountsInOne, accounts.length)) : '';
  const order = shown ? freeOrder(shown.accounts.map((r) => r.account)) : [];

  return (
    <View style={{ flex: 1, backgroundColor: p.bg, paddingTop: insets.top }}>
      <ScrollView
        contentContainerStyle={{ paddingBottom: dock }}
        refreshControl={<RefreshControl tintColor={p.tx3} refreshing={pulling} onRefresh={() => { setPulling(true); setNow(Date.now()); refresh(); setTimeout(() => setPulling(false), 600); }} />}
      >
        <LargeTitle kicker={kicker} title={J.accounts} />
        <View style={{ paddingHorizontal: SPACE.margin, paddingTop: 18 }}>
          {!accounts && status !== 'online' ? <Note>{J.offline}</Note> : null}
          {!accounts && error ? <Note>{error}</Note> : null}
          {accounts && !accounts.length ? <Note>{J.noAccountsHere}</Note> : null}
          {groups.length > 1 ? (
            <Segmented items={groups.map((g) => g.name || J.noGroup)} on={groups.indexOf(shown!)} onPick={(i) => setGroup(groups[i].name)} />
          ) : null}
          {order.length > 1 ? <Txt v="sub" style={{ marginTop: 14, marginHorizontal: 4 }}>{say(J.mostFreeFirst, order.map((a) => accountName(a)).join(', '))}</Txt> : null}
          <View style={{ gap: SPACE.cardGap, marginTop: 16 }}>
            {shown ? shown.accounts.map((r) => <AccountCard key={r.account.id} row={r} computer={current?.name || ''} now={now} />) : null}
          </View>
        </View>
      </ScrollView>
    </View>
  );
}

/** The iOS 26 capsule segmented control (b.css .seg). */
function Segmented({ items, on, onPick }: { items: string[]; on: number; onPick(i: number): void }) {
  const p = usePalette();
  return (
    <View style={{ flexDirection: 'row', height: 40, padding: 3, borderRadius: 20, backgroundColor: p.s3 }} accessibilityRole="tablist">
      {items.map((label, i) => (
        <Pressable key={label + i} testID={`group-${i}`} accessibilityRole="tab" accessibilityState={{ selected: i === on }} onPress={() => onPick(i)}
          style={[{ flex: 1, alignItems: 'center', justifyContent: 'center', borderRadius: 17 }, i === on && { backgroundColor: p.dark ? '#45454c' : '#ffffff', boxShadow: `0 2px 8px -2px rgba(0,0,0,${p.dark ? 0.4 : 0.18})` }]}>
          <Text style={{ fontSize: 15, fontWeight: '600', color: i === on ? p.tx : p.tx2 }} numberOfLines={1}>{label}</Text>
        </Pressable>
      ))}
    </View>
  );
}

/** "2 sa 14 dk" until a time. */
/** When a full limit opens: "15:00’te açılır", or with the day when it is not today ("yarın 08:47’de açılır"). */
function opensText(t: number, now: number): string {
  const at = IS_TR ? trAtTime(clock(t)) : clock(t);
  const day = dayLabel(t, now, J);
  if (day === J.todayLower) { return say(J.opensAt, at); }
  const text = say(J.opensOn, at, day);
  return text.charAt(0).toLocaleUpperCase(IS_TR ? 'tr' : 'en') + text.slice(1);
}

function untilWords(t: number, now: number): string {
  const min = Math.max(1, Math.round((t - now) / 60000));
  return min < 60 ? say(J.opensInMin, min) : say(J.opensIn, Math.floor(min / 60), min % 60);
}

/** An account: its tool's logo, its name, where and how many agents; a bar per limit; when a full one opens. */
function AccountCard({ row, computer, now }: { row: AccountRow; computer: string; now: number }) {
  const p = usePalette();
  const a = row.account;
  const full = isFull(a);
  const color = accountColor(a.color, p);
  const fullest = a.usage.filter((w) => w.percent >= 100).sort((x, y) => x.resetsAt - y.resetsAt).pop() || null;
  const sub = [computer, row.agents === 1 ? J.agentsOne : row.agents ? say(J.agents, row.agents) : ''].filter(Boolean).join(' · ');
  return (
    <Card testID="account-card">
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12 }}>
        <View style={{ width: 40, height: 40, borderRadius: 13, alignItems: 'center', justifyContent: 'center', backgroundColor: p.s3 }}>
          <ToolLogo tool={a.tool} size={22} color={color} />
        </View>
        <View style={{ flex: 1 }}>
          <Txt v="hl" numberOfLines={1}>{accountName(a)}</Txt>
          {sub ? <Txt v="sub" numberOfLines={1}>{sub}</Txt> : null}
        </View>
        {full ? <Pill tone="wait" text={J.full} /> : null}
      </View>
      {!a.signedIn ? <Txt v="co" color={p.wait} style={{ marginTop: 14 }}>{J.signInThere}</Txt> : null}
      {/* A zero balance is said as it is: the account still runs free models, never shown as full. */}
      {a.signedIn && a.noCredit ? <Txt v="co" color={p.tx2} style={{ marginTop: 14 }} testID="account-balance">{balanceLine(a)}</Txt> : null}
      <View style={{ marginTop: 4 }}>
        {a.usage.length
          ? a.usage.map((w, i) => <Meter key={`${w.name}${w.group || ''}${i}`} limit={w} color={color} />)
          // No reading (signed out, or a tool that does not tell): the two limits, with "—".
          : ['win5h', 'winWeek'].map((name) => <Meter key={name} limit={{ name, percent: NaN, resetsAt: 0 }} color={color} />)}
      </View>
      {fullest && fullest.resetsAt > now ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, marginTop: 12 }}>
          <Icon name="clock" size={20} color={p.wait} />
          <Text style={{ fontSize: 16, lineHeight: 22, color: p.tx, flexShrink: 1 }}>
            {opensText(fullest.resetsAt, now)}
            <Text style={{ color: p.tx2 }}>{` · ${untilWords(fullest.resetsAt, now)}`}</Text>
          </Text>
        </View>
      ) : null}
    </Card>
  );
}

/** One limit: its name, the bar in the account's colour (amber when full), the percent. */
function Meter({ limit, color }: { limit: Limit; color: string }) {
  const p = usePalette();
  const full = limit.percent >= 100;
  const known = Number.isFinite(limit.percent);
  const label = [limit.group, meterName(limit.name)].filter(Boolean).join(' · ');
  return (
    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12, marginTop: 12 }}>
      <Text style={{ width: 70, fontSize: 15, color: p.tx2 }} numberOfLines={1}>{label}</Text>
      <View style={{ flex: 1, height: 8, borderRadius: 4, backgroundColor: p.s3, overflow: 'hidden' }}>
        {known ? <View style={{ width: `${Math.min(100, Math.round(limit.percent))}%`, height: '100%', borderRadius: 4, backgroundColor: full ? p.wait : color }} /> : null}
      </View>
      <Text style={{ width: 48, textAlign: 'right', fontSize: 15, fontWeight: '600', fontFamily: TYPE.d1.fontFamily, color: full ? p.wait : known ? p.tx : p.tx3, fontVariant: ['tabular-nums'] }}>{pct(known ? limit.percent : null)}</Text>
    </View>
  );
}
