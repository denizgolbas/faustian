// One project in the list (10b, first screen): its progress ring, where it is, how many agents
// work, what waits for you or for review, and the bars of the parts at work now.
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { LOCALE } from '../i18n';
import { agentsAtWork, countsOf, modeOf, percentOf, shares, stepOf, type Indexed } from './model';
import { C, PC, z } from './theme';
import { Bar, Ring } from './ui';
import { fillP, PW } from './words';

const base = (folder: string) => folder.split(/[\\/]/).filter(Boolean).pop() || '';
const pctText = (n: number) => (PW.locale === 'tr' ? `%${n}` : `${n}%`);

/** The parts shown under a project: those of the step at work now, or else its own top level. */
export function partsOf(P: Indexed) {
  const step = stepOf(P);
  const top = P.children(P.rootId);
  const cur = step ? top[step - 1] : null;
  const kids = cur && P.children(cur.id).length > 1 ? P.children(cur.id) : top;
  return kids.slice(0, 4);
}

/** The project's card's ring, line under its name and chips. */
export function describe(P: Indexed, now = Date.now()) {
  const counts = countsOf(P);
  const top = P.children(P.rootId);
  const complete = !!P.root.progress?.complete || P.root.status === 'accepted';
  const draftOnly = !top.length && counts.drafts > 0;
  const mode = modeOf(P, P.root);
  const agents = agentsAtWork(P);
  const step = stepOf(P);
  const bits = [base(P.folder)];
  if (complete) {
    const at = Date.parse(P.root.updated || '') || 0;
    bits.push(at ? fillP(PW.finishedOn, new Date(at).toLocaleDateString(LOCALE, { day: 'numeric', month: 'short' })) : fillP(PW.finishedOn, '').replace(/ · $/, ''));
  } else if (draftOnly) {
    bits.push(PW.draftSub);
  } else {
    if (step) { bits.push(fillP(PW.stepN, step)); } else if (mode === 'par') { bits.push(PW.together); }
    if (agents) { bits.push(agents === 1 ? PW.agentWorking : fillP(mode === 'par' && !step ? PW.agentsN : PW.agentsWorking, agents)); }
  }
  const chips: { text: string; tone: 'w' | 'r' | 'g' }[] = [];
  if (counts.you) { chips.push({ text: fillP(PW.waitsYou, counts.you), tone: 'w' }); }
  if (counts.review) { chips.push({ text: fillP(PW.inReview, counts.review), tone: 'r' }); }
  if (counts.drafts) { chips.push({ text: draftOnly ? PW.draftWaits : fillP(PW.draftsHere, counts.drafts), tone: 'w' }); }
  const pct = percentOf(P, P.root);
  return { complete, draftOnly, pct, sub: bits.filter(Boolean).join(' · '), chips, mode, now };
}

export function ProjectCard({ P, onPress }: { P: Indexed; onPress(): void }) {
  const d = describe(P);
  const ringColor = d.complete ? C.ok : d.mode === 'par' ? C.violet : C.ok;
  const parts = d.complete || d.draftOnly ? [] : partsOf(P).filter((k) => !d.complete);
  return (
    <Pressable testID={`project-${P.id}`} accessibilityRole="button" onPress={onPress} style={({ pressed }) => [s.card, d.complete && { opacity: 0.6 }, pressed && { opacity: 0.8 }]}>
      <View style={s.top}>
        <Ring size={z(46)} stroke={z(5)} parts={d.draftOnly ? [] : [{ color: ringColor, share: d.complete ? 1 : d.pct / 100 }]}>
          <Text style={[s.ringText, d.draftOnly && { color: C.tx3 }]}>{d.complete ? '✓' : d.draftOnly ? '—' : pctText(d.pct)}</Text>
        </Ring>
        <View style={{ flex: 1, minWidth: 0 }}>
          <Text style={s.name} numberOfLines={1}>{P.title}</Text>
          <Text style={s.sub} numberOfLines={1}>{d.sub}</Text>
        </View>
      </View>
      {d.chips.length ? (
        <View style={s.chips}>
          {d.chips.map((c, i) => (
            <Text key={i} style={[s.chip, c.tone === 'w' ? { color: C.wait, backgroundColor: 'rgba(255,181,71,0.1)' } : c.tone === 'r' ? { color: PC.revText, backgroundColor: 'rgba(110,168,254,0.12)' } : null]}>{c.text}</Text>
          ))}
        </View>
      ) : null}
      {parts.length ? (
        <View style={s.subs}>
          {parts.map((k) => (
            <View key={k.id} style={s.subRow}>
              <Text style={s.subName} numberOfLines={1}>{`${k.number} ${k.title}`}</Text>
              <Bar sh={shares(P, k)} style={{ width: z(90) }} />
            </View>
          ))}
        </View>
      ) : null}
    </Pressable>
  );
}

const s = StyleSheet.create({
  card: { marginHorizontal: z(12), marginBottom: z(8), borderRadius: z(18), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line, paddingVertical: z(12), paddingHorizontal: z(13) },
  top: { flexDirection: 'row', alignItems: 'center', gap: z(12) },
  ringText: { color: C.tx, fontSize: z(12), fontWeight: '700' },
  name: { color: C.tx, fontSize: z(14.5), fontWeight: '600' },
  sub: { color: C.tx3, fontSize: z(11.5), marginTop: 1 },
  chips: { flexDirection: 'row', flexWrap: 'wrap', gap: z(5), marginTop: z(9) },
  chip: { fontSize: z(11), paddingHorizontal: z(8), paddingVertical: z(2), borderRadius: z(10), overflow: 'hidden', backgroundColor: C.bg3, color: C.tx2 },
  subs: { marginTop: z(9), gap: z(5) },
  subRow: { flexDirection: 'row', alignItems: 'center', gap: z(8) },
  subName: { flex: 1, color: C.tx2, fontSize: z(12) },
});
