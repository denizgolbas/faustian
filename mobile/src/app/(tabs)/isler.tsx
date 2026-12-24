// İşler in direction B (04-isler-hesaplar.html, jobs): the jobs of the computer in view. A run that
// waits for a permission comes first as the hero card and is answered right there; then the jobs
// working now; then the runs to come, their times big. Jobs are set up on the computer; a row opens
// the job (job/[id]: its week, its runs, Pause and Run now).
import { useEffect, useState } from 'react';
import { Alert, RefreshControl, ScrollView, Text, View } from 'react-native';
import { router } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import { Button, Card, Group, Icon, LargeTitle, Note, Pulse, Row, Section, SPACE, Txt, TYPE, usePalette } from '../../b';
import { useDockInset } from '../../b/Dock';
import { confirmOwner } from '../../b/faceid';
import { currentPrefs } from '../../b/prefs';
import { B } from '../../b/words';
import { waitingPermission } from '../../chat/model';
import { CW } from '../../chat/text';
import { CommandBlock, questionOf } from '../../chat/Timeline';
import { useAccounts, useJobs } from '../../jobs/api';
import { useChatRead } from '../../jobs/chat';
import { accountName, clock, dayLabel, nextRows, shortSchedule, sinceText, trLocative, type JobSummary, type RunLine } from '../../jobs/model';
import { IS_TR, J, say } from '../../jobs/words';
import { useLink } from '../../state';

export default function Isler() {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const dock = useDockInset();
  const { jobs, runs, upcoming, old, error, refresh } = useJobs();
  const { accounts } = useAccounts();
  const { status, current } = useLink();
  const [now, setNow] = useState(() => Date.now());
  const [pulling, setPulling] = useState(false);
  // The times of the lists ("bugün", "12 dk") and the waiting question are read again with the jobs.
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 30000); return () => clearInterval(t); }, []);
  const nameOf = (id: string) => { const a = (accounts || []).find((x) => x.id === id); return a ? accountName(a) : ''; };

  const waiting = (jobs || []).filter((j) => j.needsYou && j.running.some((r) => r.needsYou && r.chat));
  const working = (jobs || []).filter((j) => !waiting.includes(j) && (j.running.length || j.queued.length));
  const next = jobs ? nextRows(jobs, upcoming, now).filter((r) => !waiting.includes(r.job) && !working.includes(r.job)) : [];
  const listed = new Set([...waiting, ...working, ...next.map((r) => r.job)]);
  const rest = (jobs || []).filter((j) => !listed.has(j));
  const computer = current?.name || '';
  const loc = IS_TR ? trLocative(computer) : '';
  const kicker = jobs && computer ? (jobs.length === 1 ? say(J.jobsOnOne, computer, loc) : say(J.jobsOn, jobs.length, computer, loc)) : '';
  const open = (j: JobSummary) => router.push({ pathname: '/job/[id]', params: { id: j.id } });
  let sections = waiting.length;

  return (
    <View style={{ flex: 1, backgroundColor: p.bg, paddingTop: insets.top }}>
      <ScrollView
        contentContainerStyle={{ paddingBottom: dock }}
        refreshControl={<RefreshControl tintColor={p.tx3} refreshing={pulling} onRefresh={() => { setPulling(true); setNow(Date.now()); refresh(); setTimeout(() => setPulling(false), 600); }} />}
      >
        <LargeTitle kicker={kicker} title={J.jobs} />
        <View style={{ paddingHorizontal: SPACE.margin, paddingTop: 22 }}>
          {old ? <Note>{J.jobsOld}</Note> : null}
          {!old && status !== 'online' && !jobs ? <Note>{J.offline}</Note> : null}
          {error && !jobs ? <Note>{error}</Note> : null}
          {jobs && !jobs.length ? <Note>{J.noJobs}</Note> : null}
          <View style={{ gap: SPACE.cardGap }}>
            {waiting.map((j) => <WaitCard key={j.id} job={j} runs={runs} again={now} onDone={() => { setNow(Date.now()); refresh(); }} />)}
          </View>
          {working.length ? (
            <>
              <Section title={J.workingNow} style={sections++ ? undefined : { marginTop: 0 }} />
              <Group flat>
                {working.map((j) => {
                  const run = runs.find((r) => r.run === j.running[0]?.run);
                  const what = j.running.length ? (run && run.start ? say(J.working, sinceText(run.start, now, J)) : J.workingNow.toLocaleLowerCase(IS_TR ? 'tr-TR' : 'en-US')) : J.queued;
                  return (
                    <Row key={j.id} testID="job-row" bold minHeight={72} onPress={() => open(j)} chevron
                      leading={<View style={{ width: 64, paddingLeft: 6 }}><Pulse /></View>}
                      title={j.name}
                      sub={[what, nameOf(j.account)].filter(Boolean).join(' · ')} />
                  );
                })}
              </Group>
            </>
          ) : null}
          {next.length ? (
            <>
              <Section title={J.upNext} style={sections++ ? undefined : { marginTop: 0 }} />
              <Group flat>
                {next.map((r) => (
                  <Row key={r.job.id} testID="job-row" bold minHeight={72} onPress={() => open(r.job)} chevron
                    leading={<When at={r.at} now={now} />}
                    title={r.job.name}
                    sub={[shortSchedule(r.job, IS_TR, J), nameOf(r.job.account)].filter(Boolean).join(' · ')} />
                ))}
              </Group>
            </>
          ) : null}
          {rest.length ? (
            <>
              <Section title={J.noSchedule} style={sections++ ? undefined : { marginTop: 0 }} />
              <Group flat>
                {rest.map((j) => (
                  <Row key={j.id} testID="job-row" bold minHeight={64} onPress={() => open(j)} chevron
                    title={j.name}
                    sub={[j.paused ? J.paused : !j.enabled ? J.off : J.manual, nameOf(j.account)].filter(Boolean).join(' · ')} />
                ))}
              </Group>
            </>
          ) : null}
        </View>
      </ScrollView>
    </View>
  );
}

/** A run's time, big, with its day under it (b.css .when). */
function When({ at, now }: { at: number; now: number }) {
  const p = usePalette();
  return (
    <View style={{ width: 64 }}>
      <Text style={{ fontFamily: TYPE.d1.fontFamily, fontSize: 22, lineHeight: 26, fontWeight: '700', color: p.tx, letterSpacing: -0.2, fontVariant: ['tabular-nums'] }}>{clock(at)}</Text>
      <Text style={{ fontSize: 13, lineHeight: 16, color: p.tx3 }}>{dayLabel(at, now, J)}</Text>
    </View>
  );
}

/**
 * A run that waits for a permission (the hero card): the job, when it started, the question in
 * big words, the command, Deny and Allow. The run's chat gets the same `decide` as from the chat
 * screen. A run that waits for something else opens its chat.
 */
function WaitCard({ job, runs, again, onDone }: { job: JobSummary; runs: RunLine[]; again: number; onDone(): void }) {
  const p = usePalette();
  const { connection } = useLink();
  const live = job.running.find((r) => r.needsYou && r.chat) || job.running[0];
  const chat = useChatRead(live?.chat || null, false, again);
  const [busy, setBusy] = useState(false);
  const item = chat ? waitingPermission(chat) : null;
  const options: { id: string; label: string; kind: string }[] = item && Array.isArray(item.options) ? item.options : [];
  const run = runs.find((r) => r.run === live?.run);
  const started = run ? run.start || run.queued : 0;
  const pick = (kind: string) => options.find((o) => o.kind === kind);
  const decide = async (option?: { id: string }) => {
    if (!connection || !item || !option || !live?.chat || busy) { return; }
    if (option === pick('allow_once') && currentPrefs().lockEach && !(await confirmOwner(B.perm.faceIdAllow))) { return; }
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium);
    setBusy(true);
    const r = await connection.requestOnce({ t: 'post', chat: live.chat, msg: { type: 'decide', item: item.id, option: option.id } }, 15000);
    setBusy(false);
    if (!r.ok) { Alert.alert(J.offline, r.error && r.error !== 'timeout' ? r.error : undefined); }
    onDone();
  };
  const { question, command } = item ? questionOf(item) : { question: '', command: '' };
  return (
    <Card tone="hero" testID="job-waiting">
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        <Icon name="term" size={16} color={p.wait} />
        <Text style={{ flex: 1, color: p.wait, fontSize: 14, lineHeight: 18, fontWeight: '600' }} numberOfLines={1}>{say(J.wantsPermission, job.name)}</Text>
        {started ? <Txt v="fn">{clock(started)}</Txt> : null}
      </View>
      {item ? (
        <>
          <Txt v="t2" style={{ marginTop: 12 }}>{question}</Txt>
          {command ? <View style={{ marginTop: 12 }}><CommandBlock command={command} /></View> : null}
          <View style={{ flexDirection: 'row', gap: 10, marginTop: 18 }}>
            <Button testID="job-reject" title={J.reject} disabled={busy || !pick('reject_once')} onPress={() => decide(pick('reject_once'))} style={{ flex: 1 }} />
            <Button testID="job-allow" title={CW.allow} kind="primary" disabled={busy || !pick('allow_once')} onPress={() => decide(pick('allow_once'))} style={{ flex: 1 }} />
          </View>
        </>
      ) : (
        <Button title={J.openChat} style={{ marginTop: 16 }} onPress={() => live?.chat && router.push({ pathname: '/chat/[key]', params: { key: live.chat } })} />
      )}
    </Card>
  );
}
