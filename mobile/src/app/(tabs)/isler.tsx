// İşler (docs/plans/redesign/10c-telefon-diger.html, the second phone): this week's runs as
// coloured squares, a run that waits for the user at the top with its question answered right
// there, today's runs and the other jobs. Jobs are set up on the computer; here they are seen,
// answered and opened (job/[id] runs and pauses them).
import { useEffect, useState } from 'react';
import { Alert, Pressable, RefreshControl, ScrollView, StyleSheet, Text, View } from 'react-native';
import { router } from 'expo-router';
import * as Haptics from 'expo-haptics';
import { waitingPermission } from '../../chat/model';
import { useAccounts, useJobs } from '../../jobs/api';
import { useChatRead } from '../../jobs/chat';
import { accountName, clock, dayWord, sinceText, todayRows, untilText, weekStrip, type Account, type JobSummary, type Mark, type RunLine } from '../../jobs/model';
import { BigTitle, Label, Note, Screen, ToolLogo, u } from '../../jobs/ui';
import { J, say } from '../../jobs/words';
import { useLink } from '../../state';
import { D } from '../../theme';

const base = (p: string) => String(p || '').split(/[\\/]/).filter(Boolean).pop() || '';

export default function Isler() {
  const { jobs, runs, upcoming, old, error, refresh } = useJobs();
  const { accounts } = useAccounts();
  const { status } = useLink();
  const [now, setNow] = useState(() => Date.now());
  const [pulling, setPulling] = useState(false);
  // The clock of the lists ("12 dk", "5 sa sonra") and the waiting question are read again with the jobs.
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 30000); return () => clearInterval(t); }, []);
  const accountOf = (id: string) => (accounts || []).find((a) => a.id === id) || null;

  const week = weekStrip(now, runs, [...upcoming.values()].flat().concat((jobs || []).filter((j) => !upcoming.has(j.id) && j.next).map((j) => j.next as number)));
  const today = jobs ? todayRows(jobs, runs, upcoming, now) : [];
  const shown = new Set(today.map((r) => r.job.id));
  const others = (jobs || []).filter((j) => !shown.has(j.id));
  const waiting = (jobs || []).filter((j) => j.needsYou && j.running.some((r) => r.needsYou && r.chat));

  return (
    <Screen>
      <BigTitle title={J.jobs} right={<Text accessibilityRole="button" accessibilityLabel={J.jobsMadeOnComputer} onPress={() => Alert.alert(J.jobs, J.jobsMadeOnComputer)} style={st.plus}>＋</Text>} />
      <ScrollView contentContainerStyle={{ paddingBottom: 110 }} refreshControl={<RefreshControl tintColor={D.tx3} refreshing={pulling} onRefresh={() => { setPulling(true); setNow(Date.now()); refresh(); setTimeout(() => setPulling(false), 600); }} />}>
        {old ? <Note>{J.jobsOld}</Note> : null}
        {!old && status !== 'online' && !jobs ? <Note>{J.offline}</Note> : null}
        {error && !jobs ? <Note>{error}</Note> : null}
        {jobs ? (
          <>
            <View style={st.wk} testID="jobs-week">
              {week.map((c) => (
                <View key={c.start} style={[st.day, c.today && st.dayToday]}>
                  <Text style={[st.dayText, c.today && { color: D.ember }]}>{c.today ? J.todayShort : J.days[c.weekday]}</Text>
                  <View style={st.marks}>{c.marks.map((m, i) => <Square key={i} mark={m} />)}</View>
                </View>
              ))}
            </View>
            {waiting.map((j) => <WaitCard key={j.id} job={j} runs={runs} account={accountOf(j.account)} again={now} onDone={() => { setNow(Date.now()); refresh(); }} />)}
            {!jobs.length ? <Note>{J.noJobs}</Note> : null}
            {today.length ? <Label>{J.today}</Label> : null}
            {today.map((r) => (
              <JobRow key={`${r.job.id}:${r.kind}:${r.at}`} job={r.job} account={accountOf(r.job.account)}
                sub={[base(r.job.folder), r.kind === 'running' ? say(J.working, sinceText(r.at, now, J)) : r.kind === 'waiting' ? J.waiting : r.kind === 'queued' ? J.queued : nameOf(accountOf(r.job.account), r.job.account)].filter(Boolean).join(' · ')}
                right={r.kind === 'next' ? <Right top={clock(r.at)} bottom={untilText(r.at, now, J)} /> : <View style={[st.live, { backgroundColor: r.kind === 'waiting' ? D.wait : D.ok }]} />} />
            ))}
            {others.length ? <Label>{J.later}</Label> : null}
            {others.map((j) => (
              <JobRow key={j.id} job={j} account={accountOf(j.account)} sub={[base(j.folder), nameOf(accountOf(j.account), j.account)].filter(Boolean).join(' · ')}
                right={j.next && !j.paused && j.enabled ? <Right top={`${dayWord(j.next, now, J)} ${clock(j.next)}`} /> : <Right top="" bottom={j.paused ? J.paused : !j.enabled ? J.off : J.manual} />} />
            ))}
          </>
        ) : null}
      </ScrollView>
    </Screen>
  );
}

const nameOf = (a: Account | null, id: string) => (a ? accountName(a) : id);

function Square({ mark }: { mark: Mark }) {
  const color = mark === 'ok' || mark === 'run' ? D.ok : mark === 'bad' ? D.err : mark === 'you' ? D.wait : 'transparent';
  return <View style={[st.sq, { backgroundColor: color }, mark === 'next' && { borderWidth: 1.3, borderColor: D.ember }]} />;
}

function Right({ top, bottom }: { top: string; bottom?: string }) {
  return (
    <View style={{ alignItems: 'flex-end' }}>
      {top ? <Text style={st.rTop}>{top}</Text> : null}
      {bottom ? <Text style={st.rBottom}>{bottom}</Text> : null}
    </View>
  );
}

function JobRow({ job, account, sub, right }: { job: JobSummary; account: Account | null; sub: string; right: React.ReactNode }) {
  return (
    <Pressable testID="job-row" accessibilityRole="button" onPress={() => router.push({ pathname: '/job/[id]', params: { id: job.id } })} style={({ pressed }) => [st.job, pressed && { backgroundColor: D.bg1 }]}>
      <View style={st.ic}><ToolLogo tool={account?.tool || ''} color={account?.color} /></View>
      <View style={{ flex: 1 }}>
        <Text style={st.n} numberOfLines={1}>{job.name}</Text>
        <Text style={st.s} numberOfLines={1}>{sub}</Text>
      </View>
      {right}
    </Pressable>
  );
}

/**
 * A run that waits for the user: the question its agent asks, answered here (the run's chat gets
 * the same `decide` as from the chat screen). A question that is not a command opens the chat.
 */
function WaitCard({ job, runs, account, again, onDone }: { job: JobSummary; runs: RunLine[]; account: Account | null; again: number; onDone(): void }) {
  const { connection } = useLink();
  const live = job.running.find((r) => r.needsYou && r.chat) || job.running[0];
  const chat = useChatRead(live?.chat || null, false, again);
  const [busy, setBusy] = useState(false);
  const question = chat ? waitingPermission(chat) : null;
  const options: { id: string; label: string; kind: string }[] = question && Array.isArray(question.options) ? question.options : [];
  const run = runs.find((r) => r.run === live?.run);
  const started = run ? run.start || run.queued : 0;
  const pick = (kind: string) => options.find((o) => o.kind === kind);
  const decide = async (option?: { id: string }) => {
    if (!connection || !question || !option || !live?.chat || busy) { return; }
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium);
    setBusy(true);
    const r = await connection.request({ t: 'post', chat: live.chat, msg: { type: 'decide', item: question.id, option: option.id } }, 15000);
    setBusy(false);
    if (!r.ok) { Alert.alert(J.offline, r.error && r.error !== 'timeout' ? r.error : undefined); }
    onDone();
  };
  const command = question && question.toolKind === 'execute' ? String(question.title || '') : '';
  return (
    <View style={st.wc} testID="job-waiting">
      <View style={st.wch}>
        <ToolLogo tool={account?.tool || ''} color={account?.color} />
        <Text style={st.wcName} numberOfLines={1}>{job.name}</Text>
        {started ? <Text style={st.wcWhen}>· {say(J.runAt, clock(started))}</Text> : null}
      </View>
      {question ? (
        <>
          <Text style={st.q}>{command ? J.wantsCommand : J.wantsOther}</Text>
          <Text style={st.code} numberOfLines={3}>{String(question.title || '')}</Text>
          <View style={st.bb}>
            <Pressable testID="job-reject" accessibilityRole="button" disabled={busy || !pick('reject_once')} onPress={() => decide(pick('reject_once'))} style={({ pressed }) => [st.btn, (pressed || busy) && { opacity: 0.6 }]}>
              <Text style={st.btnText}>{J.reject}</Text>
            </Pressable>
            <Pressable testID="job-allow" accessibilityRole="button" disabled={busy || !pick('allow_once')} onPress={() => decide(pick('allow_once'))} style={({ pressed }) => [st.btn, st.btnP, (pressed || busy) && { opacity: 0.6 }]}>
              <Text style={[st.btnText, { color: D.onEmber }]}>{J.allowOnce}</Text>
            </Pressable>
          </View>
          {pick('allow_always') ? <Text accessibilityRole="button" onPress={() => decide(pick('allow_always'))} style={st.always}>{J.allowAlways}</Text> : null}
        </>
      ) : (
        <Text accessibilityRole="button" onPress={() => live?.chat && router.push({ pathname: '/chat/[key]', params: { key: live.chat } })} style={[st.always, { marginTop: 10 }]}>{J.openChat}</Text>
      )}
    </View>
  );
}

const st = StyleSheet.create({
  plus: { color: D.ember, fontSize: 22, paddingHorizontal: 4 },
  wk: { flexDirection: 'row', gap: 4, marginHorizontal: 12, marginBottom: 10 },
  day: { flex: 1, borderRadius: 10, backgroundColor: D.bg2, borderWidth: 1, borderColor: D.line, paddingTop: 6, paddingBottom: 7, alignItems: 'center' },
  dayToday: { borderColor: D.emberLine },
  dayText: { color: D.tx3, fontSize: 10.5 },
  marks: { flexDirection: 'row', flexWrap: 'wrap', justifyContent: 'center', gap: 2, marginTop: 5, paddingHorizontal: 3, minHeight: 7 },
  sq: { width: 7, height: 7, borderRadius: 2.5 },
  wc: { marginHorizontal: 12, marginBottom: 10, borderRadius: 18, backgroundColor: D.bg2, borderWidth: 1, borderColor: D.waitLine, padding: 12 },
  wch: { flexDirection: 'row', alignItems: 'center', gap: 8 },
  wcName: { color: D.tx, fontWeight: '600', fontSize: 13, flexShrink: 1 },
  wcWhen: { color: D.tx3, fontSize: 12 },
  q: { color: D.tx2, fontSize: 12.5, marginTop: 6, marginBottom: 2, lineHeight: 18 },
  code: { ...u.mono, fontSize: 12, color: D.tx, backgroundColor: D.bg0, paddingVertical: 6, paddingHorizontal: 8, borderRadius: 8, marginTop: 6, marginBottom: 10, overflow: 'hidden' },
  bb: { flexDirection: 'row', gap: 6 },
  btn: { flex: 1, height: 38, borderRadius: 12, alignItems: 'center', justifyContent: 'center', backgroundColor: D.bg3, borderWidth: 1, borderColor: D.line2 },
  btnP: { backgroundColor: D.ember2, borderColor: 'transparent' },
  btnText: { color: D.tx, fontWeight: '600', fontSize: 13.5 },
  always: { textAlign: 'center', color: D.ember, fontSize: 12, marginTop: 8 },
  job: { flexDirection: 'row', alignItems: 'center', gap: 10, paddingVertical: 9, paddingHorizontal: 16 },
  ic: { width: 30, height: 30, borderRadius: 9, backgroundColor: D.bg2, borderWidth: 1, borderColor: D.line, alignItems: 'center', justifyContent: 'center' },
  n: { color: D.tx, fontWeight: '600', fontSize: 13.5 },
  s: { color: D.tx3, fontSize: 11.5, marginTop: 1 },
  rTop: { ...u.mono, color: D.tx2, fontSize: 11.5 },
  rBottom: { color: D.tx3, fontSize: 10.5, marginTop: 1 },
  live: { width: 8, height: 8, borderRadius: 4, marginRight: 4 },
});
