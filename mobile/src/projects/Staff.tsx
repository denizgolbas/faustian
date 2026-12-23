// Kadro (10d, second screen): who works on each part, with which account, group and model; what
// comes from above is marked ↑. A part nobody is set for says so. What happens when a limit fills
// is said as the desktop's Kadro says it. Changing the staff is done on the desktop.
import type { ReactNode } from 'react';
import { ScrollView, StyleSheet, Text, View } from 'react-native';
import type { ChatSummary } from '../link/connection';
import { chatOf, modelOf, type Account } from './data';
import { initials, isLeaf, lastChat, stateOf, staffOf, type Indexed, type Item } from './model';
import { C, MONO, PC, z } from './theme';
import { Badge, GroupTag, SoftTag, Tag, ToolMark } from './ui';
import { fillP, PW } from './words';

/** What two group names are compared by (accountgroups.js): "İş" is "iş". */
const gkey = (g: string) => String(g || '').replace(/\s+/g, ' ').trim().toLocaleLowerCase('tr-TR');

/** The emptiest other account of the same group, the same tool first (the desktop's "Limit dolarsa"). */
export function fallbackOf(accounts: Account[], acc: Account | null): Account | null {
  if (!acc) { return null; }
  const others = accounts.filter((a) => a.id !== acc.id && a.used < 100 && gkey(a.group) === gkey(acc.group))
    .sort((x, y) => (x.tool === acc.tool ? 0 : 1) - (y.tool === acc.tool ? 0 : 1) || x.used - y.used);
  return others[0] || null;
}

/** The rows: the parts to three levels down, without the finished ones. */
function rowsOf(P: Indexed): { it: Item; depth: number }[] {
  const out: { it: Item; depth: number }[] = [];
  const walk = (id: string, depth: number) => {
    for (const it of P.children(id)) {
      const kind = stateOf(P, it);
      const leaf = isLeaf(P, it);
      if (kind !== 'ok' && (!leaf || lastChat(it) || depth === 0)) { out.push({ it, depth }); }
      if (!leaf && depth < 2 && kind !== 'ok') { walk(it.id, depth + 1); }
    }
  };
  walk(P.rootId, 0);
  return out;
}

export function Staff({ P, chats, accounts }: { P: Indexed; chats: ChatSummary[]; accounts: Account[] }) {
  const acc = (id: string) => accounts.find((a) => a.id === id) || null;
  const tool = P.config.defaults?.tool || '';
  const defAcc = accounts.find((a) => a.tool === tool) || null;
  const rows = rowsOf(P);
  const accName = (a: Account | null, id: string) => (a ? `${a.toolName} ${a.label}`.trim() : id);
  const fb = fallbackOf(accounts, defAcc);
  return (
    <ScrollView contentContainerStyle={{ paddingBottom: z(40) }}>
      <View style={[s.kr, { backgroundColor: PC.emberFaint }]}>
        <View style={s.t}><Text style={s.tText}>{PW.defaultRow}</Text><Text style={s.by}>{PW.defaultBy}</Text></View>
        <View style={s.w}>
          {tool ? <ToolMark tool={tool} color={defAcc?.color || undefined} /> : null}
          <Text style={s.wText} numberOfLines={1}>{defAcc ? defAcc.toolName : tool || '—'}</Text>
          {defAcc ? <GroupTag name={defAcc.group} /> : null}
          <Text style={s.wText} numberOfLines={1}>{` · ${PW.defaultWho}`}</Text>
        </View>
      </View>
      {rows.map(({ it, depth }) => {
        const leaf = isLeaf(P, it);
        const kind = stateOf(P, it);
        const st = staffOf(P, it);
        let right: ReactNode;
        let who: ReactNode;
        if (!leaf) {
          // A heading: the agents and accounts of the parts under it.
          const own = [...new Map(P.under(it.id).map((x) => lastChat(x)).filter((c): c is NonNullable<typeof c> => !!c).map((c) => [c.sessionId, c])).values()];
          const accs = [...new Set(own.map((c) => c.account).filter(Boolean))].map((id) => ({ id, a: acc(id) }));
          right = own.length ? <Tag kind="run" text={own.length === 1 ? PW.oneAgentTag : fillP(PW.agentsTag, own.length)} /> : kind === 'lock' ? <Tag kind="todo" text={PW.queued} /> : <Tag kind="you" text={PW.unassigned} />;
          who = accs.length ? (
            <View style={s.w}>
              {accs.slice(0, 3).map(({ id, a }, i) => (
                <View key={id} style={s.wPart}>
                  {i ? <Text style={s.wText}> · </Text> : null}
                  <ToolMark tool={a?.tool || ''} color={a?.color || undefined} />
                  <Text style={s.wText} numberOfLines={1}>{accName(a, id)}</Text>
                  {a ? <GroupTag name={a.group} /> : null}
                </View>
              ))}
            </View>
          ) : st && !st.own ? (
            <View style={s.w}><Text style={[s.wText, { color: C.tx3 }]}>{`↑ ${accName(acc(st.account), st.account)}`}</Text></View>
          ) : <View style={s.w}><Text style={[s.wText, { color: kind === 'lock' ? C.tx3 : C.wait }]}>{PW.noStaff}</Text></View>;
        } else {
          right = <Tag kind={kind} />;
          const a = st ? acc(st.account) : null;
          const live = st?.chat ? chatOf(chats, st.chat.sessionId) : null;
          const model = modelOf(live);
          who = st ? (
            <View style={s.w}>
              {st.own && st.chat ? <Badge text={initials(st.chat.nickname)} color={live?.color ? String(live.color) : a?.color || C.teal} size={z(18)} /> : null}
              {st.own && st.chat ? <Text style={s.wText} numberOfLines={1}>{st.chat.nickname}</Text> : null}
              <ToolMark tool={a?.tool || ''} color={a?.color || undefined} />
              <Text style={[s.wText, !st.own && { color: C.tx3 }]} numberOfLines={1}>{`${st.own ? '' : '↑ '}${accName(a, st.account)}`}</Text>
              {a && st.own ? <GroupTag name={a.group} /> : null}
              {model ? <Text style={s.wText} numberOfLines={1}>{` · ${model}`}</Text> : null}
            </View>
          ) : <View style={s.w}><Text style={[s.wText, { color: C.wait }]}>{PW.noStaff}</Text></View>;
        }
        return (
          <View key={it.id} style={[s.kr, { paddingLeft: z(14) + depth * z(8) }]}>
            <View style={s.t}>
              <Text style={s.num}>{it.number}</Text>
              <Text style={s.tText} numberOfLines={1}>{it.title}</Text>
              <View style={{ flex: 1 }} />
              {right}
            </View>
            {who}
          </View>
        );
      })}
      <View style={s.card}>
        <Text style={s.h4}>{PW.limitTitle}</Text>
        {PW.limitRules.map((r, i) => <Text key={i} style={s.rule}>{`${i + 1} · ${r}`}</Text>)}
        {defAcc ? <Text style={[s.rule, { color: C.tx3 }]}>{fb ? fillP(PW.limitTo, `${fb.toolName} ${fb.label}`) : PW.limitNone}</Text> : null}
      </View>
    </ScrollView>
  );
}

/** "DEVİR": kept for a handed-over item, when the hub tells it (the desktop reads it from the chat). */
export const HandoverTag = () => <SoftTag text={PW.handover} color={C.ember} bg={C.emberSoft} />;

const s = StyleSheet.create({
  kr: { paddingVertical: z(9), paddingHorizontal: z(14), borderBottomWidth: 1, borderBottomColor: C.hair, gap: z(4) },
  t: { flexDirection: 'row', alignItems: 'center', gap: z(6) },
  tText: { color: C.tx, fontSize: z(13), fontWeight: '600', flexShrink: 1 },
  num: { fontFamily: MONO, fontSize: z(10.5), color: C.tx3 },
  by: { fontSize: z(9.5), color: C.tx3, borderWidth: 1, borderColor: C.line2, borderRadius: z(4), paddingHorizontal: z(4) },
  w: { flexDirection: 'row', alignItems: 'center', gap: z(6), flexWrap: 'wrap' },
  wPart: { flexDirection: 'row', alignItems: 'center', gap: z(5) },
  wText: { color: C.tx2, fontSize: z(11.5), flexShrink: 1 },
  card: { marginHorizontal: z(12), marginTop: z(10), borderRadius: z(18), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line, paddingVertical: z(12), paddingHorizontal: z(13) },
  h4: { color: C.tx3, fontSize: z(10.5), fontWeight: '700', letterSpacing: 0.6, textTransform: 'uppercase', marginBottom: z(8) },
  rule: { color: C.tx2, fontSize: z(12), lineHeight: z(19) },
});
