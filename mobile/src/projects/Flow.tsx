// Akış (10d, first screen): the start order as one sentence and a vertical line of steps; the parts
// that run together side by side. A part picked below sets how its children start (Sırayla /
// Birlikte, the hub's item.mode); when the next one starts is the project's setting.
import { useState } from 'react';
import { Alert, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { LOCALE } from '../i18n';
import type { Reply } from '../link/connection';
import { isLeaf, modeOf, shares, stateOf, storyOf, waitsFor, type Indexed, type Item } from './model';
import { C, MONO, PC, z } from './theme';
import { Bar, Card, H4, Mode, Seg, Tag } from './ui';
import { fillP, PW } from './words';

/** The part shown in the card at first: one waiting for you, or else one at work. */
function firstPick(P: Indexed): string {
  const top = P.children(P.rootId);
  const lanes = top.flatMap((k) => P.children(k.id).filter((x) => !isLeaf(P, x)));
  const all = [...lanes, ...top.filter((k) => !isLeaf(P, k))];
  return (all.find((x) => stateOf(P, x) === 'you') || all.find((x) => stateOf(P, x) === 'run') || all[0] || P.root).id;
}

export function Flow({ P, op }: { P: Indexed; op(name: string, args: Record<string, unknown>): Promise<Reply> }) {
  const [pick, setPick] = useState(() => firstPick(P));
  const [busy, setBusy] = useState(false);
  const top = P.children(P.rootId);
  const rootMode = modeOf(P, P.root) || 'par';
  const story = storyOf(P, P.root, PW.story);
  const picked = P.byId.get(pick) || P.root;
  const pmode = modeOf(P, picked);
  const kids = P.children(picked.id);

  const setMode = async (mode: 'seq' | 'par') => {
    if (mode === pmode || kids.length < 2) { return; }
    setBusy(true);
    const r = await op('item.mode', { project: P.id, item: picked.id, mode });
    setBusy(false);
    if (!r.ok) { Alert.alert(PW.modeFailed, r.error || ''); }
  };

  return (
    <ScrollView contentContainerStyle={{ paddingBottom: z(40) }}>
      <View style={s.story}>
        <Text style={s.storyText}>{story.map((x, i) => <Text key={i} style={x.b ? s.storyB : null}>{x.t}</Text>)}</Text>
      </View>
      <View style={s.flow}>
        {top.map((k, n) => (
          <Step key={k.id} P={P} it={k} n={n} last={n === top.length - 1} seq={rootMode === 'seq'} picked={pick} onPick={setPick} />
        ))}
      </View>
      <Card style={{ marginTop: 2 }}>
        <H4>{`${picked.id === P.rootId ? P.title : `${picked.number} ${picked.title}`}`}</H4>
        <Seg
          style={{ marginHorizontal: 0, marginBottom: z(8), opacity: kids.length < 2 || busy ? 0.5 : 1 }}
          items={[{ key: 'seq', label: PW.seqSeg }, { key: 'par', label: PW.parSeg }]}
          on={pmode || 'par'}
          onPick={(k) => setMode(k as 'seq' | 'par')}
        />
        {kids.length < 2 ? <Text style={s.note}>{PW.modeNeedsTwo}</Text> : null}
        <Text style={s.gate}>{PW.gate}<Text style={s.gateB}>{P.config.depsNeed === 'done' ? PW.gateDone : PW.gateAccepted}</Text></Text>
        <Text style={[s.note, { marginTop: z(4) }]}>{PW.gateNote}</Text>
      </Card>
    </ScrollView>
  );
}

function Step({ P, it, n, last, seq, picked, onPick }: { P: Indexed; it: Item; n: number; last: boolean; seq: boolean; picked: string; onPick(id: string): void }) {
  const kind = stateOf(P, it);
  const mode = modeOf(P, it);
  const lanes = P.children(it.id).filter((x) => !isLeaf(P, x));
  const running = kind === 'run' || kind === 'you' || kind === 'rev';
  const done = kind === 'ok';
  let sub = '';
  if (done) {
    const at = Date.parse(it.updated || '') || 0;
    sub = [fillP(PW.stepItems, it.progress?.leaves || P.children(it.id).length), at ? fillP(PW.finishedDay, new Date(at).toLocaleDateString(LOCALE, { day: 'numeric', month: 'short' })) : ''].filter(Boolean).join(' · ');
  } else if (kind === 'lock') {
    const w = waitsFor(P, it);
    sub = fillP(P.config.depsNeed === 'done' ? PW.whenDone : PW.whenAccepted, w.map((x) => x.number).join(', '));
  } else if (!lanes.length) {
    const pr = it.progress;
    sub = pr && pr.total ? `${pr.done}/${pr.total}` : '';
  }
  return (
    <View style={s.fstep}>
      {!last ? <View style={s.line} /> : null}
      <View style={[s.k, done && s.kOk, running && s.kRun]}>
        <Text style={[s.kText, done && { color: C.ok }, running && { color: C.emberInk }]}>{done ? '✓' : seq ? String(n + 1) : '⇉'}</Text>
      </View>
      <Pressable onPress={() => onPick(it.id)} style={[s.b, running && { borderColor: PC.emberLine }, kind === 'lock' && { opacity: 0.6 }, picked === it.id && !running && { borderColor: C.line2 }]}>
        <View style={s.t}>
          <Text style={s.tText} numberOfLines={1}>{it.title}</Text>
          {mode ? <Mode mode={mode} word={running && lanes.length > 0} /> : null}
          <View style={{ flex: 1 }} />
          {!running || !lanes.length ? <Tag kind={kind} /> : null}
        </View>
        {sub ? <Text style={s.s}>{sub}</Text> : null}
        {running && lanes.length ? (
          <View style={s.lanes}>
            {lanes.map((l) => {
              const lm = modeOf(P, l);
              const pr = l.progress;
              return (
                <Pressable key={l.id} testID={`lane-${l.number}`} onPress={() => onPick(l.id)} style={[s.lane, picked === l.id && { borderColor: PC.emberLine }]}>
                  <Text style={s.laneT} numberOfLines={2}>{`${l.number} ${l.title}`}</Text>
                  <View style={s.laneRow}>
                    {lm ? <Mode mode={lm} /> : null}
                    <Text style={s.laneN}>{pr && pr.total ? `${pr.done}/${pr.total}` : ''}</Text>
                  </View>
                  <Bar sh={shares(P, l)} height={z(4)} style={{ marginTop: z(5) }} />
                </Pressable>
              );
            })}
          </View>
        ) : null}
      </Pressable>
    </View>
  );
}

const s = StyleSheet.create({
  story: { marginHorizontal: z(12), marginBottom: z(10), paddingVertical: z(10), paddingHorizontal: z(12), borderRadius: z(14), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line },
  storyText: { color: C.tx2, fontSize: z(12.5), lineHeight: z(19) },
  storyB: { color: C.tx, fontWeight: '600' },
  flow: { marginHorizontal: z(12) },
  fstep: { flexDirection: 'row', gap: z(10), paddingBottom: z(10) },
  line: { position: 'absolute', left: z(12), top: z(26), bottom: 0, width: 2, backgroundColor: C.line2 },
  k: { width: z(26), height: z(26), borderRadius: z(8), alignItems: 'center', justifyContent: 'center', backgroundColor: C.bg3 },
  kOk: { backgroundColor: 'rgba(61,220,151,0.15)' },
  kRun: { backgroundColor: C.ember },
  kText: { fontFamily: MONO, fontSize: z(12), fontWeight: '600', color: C.tx2 },
  b: { flex: 1, borderRadius: z(14), backgroundColor: C.bg2, borderWidth: 1, borderColor: C.line, paddingVertical: z(9), paddingHorizontal: z(11) },
  t: { flexDirection: 'row', alignItems: 'center', gap: z(6) },
  tText: { color: C.tx, fontSize: z(13.5), fontWeight: '600', flexShrink: 1 },
  s: { color: C.tx3, fontSize: z(11.5), marginTop: 2 },
  lanes: { flexDirection: 'row', gap: z(5), marginTop: z(8) },
  lane: { flex: 1, borderRadius: z(10), backgroundColor: C.bg1, borderWidth: 1, borderColor: C.line, paddingVertical: z(6), paddingHorizontal: z(7) },
  laneT: { color: C.tx, fontSize: z(11.5), fontWeight: '600' },
  laneRow: { flexDirection: 'row', alignItems: 'center', gap: z(4), marginTop: 2 },
  laneN: { color: C.tx, fontSize: z(11) },
  note: { color: C.tx3, fontSize: z(11.5) },
  gate: { color: C.tx2, fontSize: z(12), lineHeight: z(18) },
  gateB: { color: C.tx, fontWeight: '600' },
});
