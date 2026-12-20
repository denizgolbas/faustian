// The accounts' limits under a computer's chats: what the editor's accounts panel shows.
import { StyleSheet, Text, View } from 'react-native';
import { fill, LOCALE, W } from './i18n';
import { levelOf, resetText, type AccountUsage, type UsageWindow } from './link/usage';
import { T } from './theme';
import { s } from './ui';

const nameOf = (w: UsageWindow) => (w.group ? `${w.group} · ${W.winShort[w.name] || W.win[w.name] || w.name}` : W.win[w.name] || w.name);

export function Limits({ accounts }: { accounts: AccountUsage[] }) {
  if (!accounts.length) { return null; }
  return (
    <View style={{ paddingHorizontal: 16, paddingTop: 22, paddingBottom: 32 }}>
      {/* Upper case in the phone's language ("LİMİTLER"): textTransform would not dot the Turkish i. */}
      <Text style={l.group}>{W.limits.toLocaleUpperCase(LOCALE)}</Text>
      {accounts.map((a) => (
        <View key={a.id} style={l.card} accessible accessibilityLabel={[`${a.toolName} ${a.label}`, ...a.usage.map((w) => `${nameOf(w)} ${Math.round(w.percent)}%`)].join(', ')}>
          <View style={l.head}>
            <View style={[s.dot, { backgroundColor: a.color || T.dim }]} />
            <Text style={[s.body, { fontWeight: '600', flexShrink: 1 }]} numberOfLines={1}>{a.toolName} · {a.label}</Text>
            {a.plan ? <Text style={l.plan} numberOfLines={1}>{a.plan}</Text> : null}
          </View>
          {a.usage.map((w, i) => (
            <View key={`${w.name}:${w.group || ''}:${i}`}>
              <View style={l.row}>
                <Text style={l.what} numberOfLines={1}>{nameOf(w)}</Text>
                <Text style={l.value}>{Math.round(w.percent)}%{w.resetsAt ? ` · ${fill(W.resets, resetText(w.resetsAt, W, LOCALE))}` : ''}</Text>
              </View>
              <View style={l.bar}><View style={[l.fill, { width: `${Math.min(w.percent, 100)}%`, backgroundColor: T[levelOf(w.percent)] }]} /></View>
            </View>
          ))}
          {a.note && W.notes[a.note] ? <Text style={l.note}>{W.notes[a.note]}</Text> : null}
        </View>
      ))}
    </View>
  );
}

const l = StyleSheet.create({
  group: { color: T.dim, fontSize: 12, fontWeight: '600', letterSpacing: 0.8, marginBottom: 8 },
  card: { padding: 14, marginBottom: 8, borderRadius: 14, borderWidth: 1, borderColor: T.line, backgroundColor: T.raise },
  head: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  plan: { marginLeft: 'auto', color: T.muted, fontSize: 12 },
  row: { flexDirection: 'row', justifyContent: 'space-between', gap: 10, marginTop: 10 },
  what: { color: T.muted, fontSize: 13, flexShrink: 1 },
  value: { color: T.text, fontSize: 13, fontVariant: ['tabular-nums'] },
  bar: { height: 6, marginTop: 5, borderRadius: 3, backgroundColor: T.line2, overflow: 'hidden' },
  fill: { height: '100%', borderRadius: 3 },
  note: { color: T.muted, fontSize: 12.5, marginTop: 8 },
});
