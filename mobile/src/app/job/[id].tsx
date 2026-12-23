// A job in direction B (04-isler-hesaplar.html, job): its schedule and name big, the computer and
// the account, this week's results at a glance, each run in one sentence, and the bar with Pause
// (or Resume) and Run now: running spends the account, so it is the screen's one ember button. The
// job's definition is changed on the computer (jobs.get, jobs.history, jobs.pause/resume, jobs.run).
import { useEffect, useState } from 'react';
import { Alert, ScrollView, Text, View } from 'react-native';
import { router, useLocalSearchParams } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import { alpha, Button, Card, Glass, GlassButton, Group, Icon, Note, Pill, Pulse, Row, Section, SPACE, ToolLogo, Txt, usePalette } from '../../b';
import { Sheet } from '../../chat/Sheet';
import { CW } from '../../chat/text';
import { errorOf, jobOp, useAccounts, useJob } from '../../jobs/api';
import { accountName, clock, jobsFrom, localSchedule, money, weekStrip, whenOf, type DayCell, type RunLine } from '../../jobs/model';
import { IS_TR, J, say } from '../../jobs/words';
import { useLink } from '../../state';

const DAY = 86400000;

export default function Job() {
  const { id } = useLocalSearchParams<{ id: string }>();
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const { connection, current } = useLink();
  const { job, runs, error, refresh } = useJob(String(id));
  const { accounts } = useAccounts();
  const [now, setNow] = useState(() => Date.now());
  const [busy, setBusy] = useState<'' | 'run' | 'pause'>('');
  const [menu, setMenu] = useState(false);
  const [shown, setShown] = useState<RunLine | null>(null);
  useEffect(() => { const t = setInterval(() => setNow(Date.now()), 30000); return () => clearInterval(t); }, []);

  const back = () => (router.canGoBack() ? router.back() : router.replace('/isler'));
  const summary = job ? jobsFrom([job])[0] : null;
  const account = summary ? (accounts || []).find((a) => a.id === summary.account) || null : null;
  const cron = job && job.definition && job.definition.schedule ? String(job.definition.schedule.cron || '') : '';
  const tz = job && job.definition && job.definition.schedule ? String(job.definition.schedule.tz || 'local') : 'local';
  const nextRuns: number[] = job && Array.isArray(job.nextRuns) ? job.nextRuns.filter((t: unknown) => typeof t === 'number') : [];
  // On this phone's clock, as İşler shows the runs; the schedule's own zone follows when it differs.
  const kicker = summary ? localSchedule(cron, tz, nextRuns[0] || summary.next, J, { fallback: IS_TR ? summary.scheduleTr : summary.schedule, computer: current?.name, now }) : '';
  const week = weekStrip(now, runs || [], nextRuns);
  const liveChat = summary ? summary.running.find((r) => r.chat)?.chat || null : null;

  const act = async (op: 'jobs.run' | 'jobs.pause' | 'jobs.resume') => {
    if (!connection || !summary || busy) { return; }
    Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium);
    setBusy(op === 'jobs.run' ? 'run' : 'pause');
    const r = await jobOp(connection, op, { job: summary.id });
    setBusy('');
    if (!r.ok) { Alert.alert(summary.name, errorOf(r) || J.offline); return; }
    if (op === 'jobs.run') {
      const skipped = r.data && r.data.status === 'skipped';
      Alert.alert(summary.name, skipped ? say(J.runSkipped, String(r.data.reason || '')) : J.runAsked);
    }
    setNow(() => Date.now());
    refresh();
  };

  return (
    <View style={{ flex: 1, backgroundColor: p.bg, paddingTop: insets.top }}>
      <View style={{ height: 56, flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingHorizontal: 16 }}>
        <GlassButton testID="job-back" icon="chev-l" label={CW.back} onPress={back} />
        <GlassButton testID="job-more" icon="more" label={J.jobMenu} onPress={() => setMenu(true)} />
      </View>
      {!summary ? (
        <View style={{ padding: SPACE.margin }}>{error ? <Note>{error === 'offline' ? J.offline : error}</Note> : <Txt v="sub">{J.computer}…</Txt>}</View>
      ) : (
        <ScrollView contentContainerStyle={{ paddingBottom: 190 + insets.bottom }}>
          <View style={{ paddingHorizontal: SPACE.margin }}>
            <Text style={{ color: p.tx2, fontSize: 15, lineHeight: 20, fontWeight: '500' }}>{kicker}</Text>
            <Txt v="d1" accessibilityRole="header">{summary.name}</Txt>
            <View style={{ flexDirection: 'row', gap: 8, marginTop: 14, flexWrap: 'wrap' }}>
              {current ? <Pill icon="laptop" text={current.name} /> : null}
              {account ? <Pill left={<ToolLogo tool={account.tool} size={15} color={account.color} />} text={accountName(account)} /> : null}
              {summary.paused ? <Pill tone="wait" icon="pause" text={J.paused} /> : null}
            </View>
            <Card style={{ marginTop: 20 }} padding={18}>
              <View style={{ flexDirection: 'row', justifyContent: 'space-between' }} testID="job-week">
                {week.map((c) => <DayTile key={c.start} cell={c} now={now} />)}
              </View>
            </Card>
            {summary.paused ? <Note>{J.pausedNote}</Note> : null}
            <Section title={J.runsTitle} />
            {runs && runs.length ? (
              <Group flat>
                {runs.slice(0, 20).map((r) => <RunRow key={r.run} run={r} now={now} onPress={() => (r.outcome === 'running' || r.outcome === 'needsYou') && liveChat ? router.push({ pathname: '/chat/[key]', params: { key: liveChat } }) : setShown(r)} />)}
              </Group>
            ) : <Note>{runs ? J.noRuns : J.computer + '…'}</Note>}
          </View>
        </ScrollView>
      )}
      {summary ? (
        <Glass radius={30} style={{ position: 'absolute', left: 12, right: 12, bottom: Math.max(insets.bottom, 12) + 4, padding: 14 }}>
          <Text style={{ textAlign: 'center', color: p.tx2, fontSize: 14, lineHeight: 18, marginTop: 2, marginBottom: 12 }}>{J.definedOnDesktop}</Text>
          <View style={{ flexDirection: 'row', gap: 10 }}>
            <Button testID="job-pause" title={summary.paused ? J.resume : J.pause} icon={summary.paused ? 'play' : 'pause'} loading={busy === 'pause'} onPress={() => act(summary.paused ? 'jobs.resume' : 'jobs.pause')} style={{ flex: 1 }} />
            <Button testID="job-run" title={J.runNow} icon="play" kind="primary" loading={busy === 'run'} onPress={() => act('jobs.run')} style={{ flex: 1.15 }} />
          </View>
        </Glass>
      ) : null}
      <Sheet open={menu} onClose={() => setMenu(false)} sections={[
        ...(liveChat ? [{ choices: [{ label: J.openRunChat, pick: () => router.push({ pathname: '/chat/[key]', params: { key: liveChat } }) }] }] : []),
        ...(nextRuns.length ? [{ title: J.nextRuns, choices: nextRuns.map((t) => ({ label: `${dayName(t, now)} ${clock(t)}`, pick: () => {} })) }] : []),
      ]}>
        {!liveChat && !nextRuns.length ? <Note>{J.definedOnDesktop}</Note> : null}
      </Sheet>
      <Sheet open={!!shown} onClose={() => setShown(null)} title={shown ? `${dayName(whenOf(shown), now)} ${clock(whenOf(shown))}` : undefined}>
        {shown ? <RunDetail run={shown} /> : null}
      </Sheet>
    </View>
  );
}

const startOfDay = (t: number) => { const d = new Date(t); d.setHours(0, 0, 0, 0); return d.getTime(); };

/** "Bugün", "Dün", or the weekday within the week, else the date. */
function dayName(t: number, now: number): string {
  const days = Math.round((startOfDay(now) - startOfDay(t)) / DAY);
  if (days === 0) { return J.todayShort; }
  if (days === 1) { return J.yesterday; }
  if (days === -1) { return J.tomorrowLower.charAt(0).toLocaleUpperCase(IS_TR ? 'tr-TR' : 'en-US') + J.tomorrowLower.slice(1); }
  if (Math.abs(days) < 7) { return J.daysLong[new Date(t).getDay()]; }
  return new Date(t).toLocaleDateString(IS_TR ? 'tr-TR' : 'en-GB', { day: 'numeric', month: 'short' });
}

/** A day of the week: a check for runs that went well, a cross for one that failed, outlined today. */
function DayTile({ cell, now }: { cell: DayCell; now: number }) {
  const p = usePalette();
  const bad = cell.marks.includes('bad');
  const ok = cell.marks.includes('ok');
  const you = cell.marks.includes('you');
  const run = cell.marks.includes('run');
  const future = cell.start > now;
  const empty = !bad && !ok && !you && !run;
  const bg = bad ? alpha('#ff6b6b', 0.15) : you ? alpha('#ffb547', 0.16) : ok || run ? alpha('#3ddc97', 0.16) : p.s3;
  return (
    <View style={{ alignItems: 'center', gap: 8 }}>
      <View style={[{ width: 36, height: 36, borderRadius: 12, alignItems: 'center', justifyContent: 'center', backgroundColor: bg }, cell.today && { boxShadow: `inset 0 0 0 2px ${p.tx}` }, empty && !cell.marks.includes('next') && (future || !cell.today) && { opacity: 0.4 }]}>
        {bad ? <Icon name="x" size={18} color={p.err} weight={2.6} /> : you ? <Icon name="hour" size={18} color={p.wait} weight={2.2} /> : run ? <Pulse /> : ok ? <Icon name="check" size={18} color={p.ok} weight={2.6} /> : null}
      </View>
      <Text style={{ fontSize: 13, fontWeight: cell.today ? '600' : '500', color: cell.today ? p.tx : p.tx3 }}>{J.days[cell.weekday]}</Text>
    </View>
  );
}

const minutesOf = (r: RunLine) => (r.start && r.end && r.end > r.start ? Math.max(1, Math.round((r.end - r.start) / 60000)) : 0);
const firstLine = (s: string) => s.split('\n').map((x) => x.trim()).filter(Boolean)[0] || '';

/** A run in one sentence: how it ended, when, how long, and its last words or why it stopped. */
function RunRow({ run, now, onPress }: { run: RunLine; now: number; onPress(): void }) {
  const p = usePalette();
  const failed = run.outcome === 'failed' || run.outcome === 'cancelled';
  const live = run.outcome === 'running' || run.outcome === 'queued';
  const at = whenOf(run);
  const min = minutesOf(run);
  const said = firstLine(run.reply) || (failed && run.reason ? say(J.stoppedBecause, run.reason) : J.outcomes[run.outcome] || run.outcome);
  const sentence = said.charAt(0).toLocaleUpperCase(IS_TR ? 'tr-TR' : 'en-US') + said.slice(1);
  return (
    <Row
      align="flex-start"
      onPress={onPress}
      chevron
      style={{ paddingVertical: 14 }}
      leading={<View style={{ width: 24, height: 24, marginTop: 1, alignItems: 'center', justifyContent: 'center' }}>{live ? <Pulse /> : run.outcome === 'needsYou' ? <Icon name="hour" size={22} color={p.wait} /> : failed ? <Icon name="x" size={24} color={p.err} weight={2.6} /> : run.outcome === 'done' ? <Icon name="check" size={24} color={p.ok} weight={2.6} /> : <Icon name="chev-r" size={18} color={p.tx3} />}</View>}
      title={<Text style={{ color: p.tx, fontSize: 17, lineHeight: 22, fontWeight: '600' }} numberOfLines={1}>{`${dayName(at, now)} ${clock(at)}`}{min ? <Text style={{ color: p.tx3, fontSize: 13, fontWeight: '400' }}>{`  · ${say(J.minutes, min)}`}</Text> : null}</Text>}
      sub={<Text style={{ color: failed ? p.err : run.outcome === 'needsYou' ? p.wait : p.tx2, fontSize: 16, lineHeight: 22, marginTop: 3 }} numberOfLines={2}>{sentence}</Text>}
    />
  );
}

/** A run opened: its whole last words or why it stopped, and its time, account and cost. */
function RunDetail({ run }: { run: RunLine }) {
  const p = usePalette();
  const min = minutesOf(run);
  const meta = [J.outcomes[run.outcome] || run.outcome, min ? say(J.minutes, min) : '', run.cost !== null ? money(run.cost, IS_TR) : ''].filter(Boolean).join(' · ');
  return (
    <View style={{ gap: 12, paddingBottom: 12 }}>
      <Txt v="sub">{meta}</Txt>
      {run.reply ? <Txt v="bd" selectable>{run.reply}</Txt> : null}
      {run.reason ? <Txt v="co" color={run.outcome === 'done' ? p.tx2 : p.err}>{say(J.stoppedBecause, run.reason)}</Txt> : null}
          </View>
  );
}
