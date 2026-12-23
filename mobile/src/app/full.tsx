// The accounts that are full (direction B, full): when each opens again, by the clock, the first
// first; how long until then. Agents on a full account wait and go on by themselves when it
// opens. From here: the accounts (Hesaplar), or close.
import { router } from 'expo-router';
import { Image, View } from 'react-native';
import { fill, LOCALE } from '../i18n';
import { useAccounts } from '../now/hooks';
import { accountCards } from '../now/model';
import { Button, EmptyMark, Group, GlassButton, Row, Sheet, Spin, TOOL_LOGOS, Txt, usePalette } from '../b';
import { B } from '../b/words';
import { accountName } from '../jobs/model';
import { usageLine } from '../jobs/words';

const F = B.full;

/** "2 sa 14 dk": how long from now until `ms`. */
function until(ms: number, now = Date.now()): string {
  const min = Math.max(1, Math.round((ms - now) / 60000));
  const h = Math.floor(min / 60);
  return h ? fill(F.hm, String(h), String(min % 60)) : fill(F.m, String(min));
}

const clock = (ms: number) => new Date(ms).toLocaleTimeString(LOCALE, { hour: '2-digit', minute: '2-digit' });

export default function Full() {
  const p = usePalette();
  const accounts = useAccounts(true);
  const full = accountCards(accounts)
    .filter((c) => c.kind === 'full')
    .map((c) => ({ ...c, name: accountName(c.account), at: Number(c.window?.resetsAt) || 0 }))
    .sort((a, b) => (a.at || Infinity) - (b.at || Infinity));
  const first = full.find((c) => c.at);
  const all = full.length > 0 && full.length === accounts.length;
  return (
    <Sheet
      full
      footer={(
        <>
          <Button kind="primary" size="wide" title={F.accounts} onPress={() => { router.back(); router.navigate('/hesaplar'); }} />
          <Button kind="ghost" size="wide" title={F.close} style={{ marginTop: 6, height: 48 }} onPress={() => router.back()} />
        </>
      )}
    >
      <View style={{ alignItems: 'flex-start' }}><GlassButton icon="x" label={F.close} solid onPress={() => router.back()} /></View>
      <View style={{ alignItems: 'center', paddingHorizontal: 4, marginTop: 20 }}>
        <EmptyMark icon="hour" color={p.wait} glow="255,181,71" size={96} />
        <Txt v="t1" style={{ marginTop: 24, textAlign: 'center' }}>{all ? F.title : full[0] ? fill(B.now.fullTitle, full[0].name) : F.title}</Txt>
        {full.length ? (
          <Txt v="bd" color={p.tx2} style={{ marginTop: 10, textAlign: 'center' }}>{first ? fill(F.first, first.name, clock(first.at), until(first.at)) : F.firstNoTime}</Txt>
        ) : null}
      </View>
      {!accounts.length ? <View style={{ marginTop: 30 }}><Spin /></View> : (
        <Group flat footer={F.note} style={{ marginTop: 26 }}>
          {full.map((c) => (
            <Row
              key={c.account.id}
              leading={(
                <View style={{ width: 36, height: 36, borderRadius: 12, backgroundColor: p.s3, alignItems: 'center', justifyContent: 'center' }}>
                  {TOOL_LOGOS[c.account.tool] ? <Image source={TOOL_LOGOS[c.account.tool]} style={{ width: 20, height: 20 }} /> : null}
                </View>
              )}
              title={c.name}
              sub={usageLine(c.account.usage)}
              bold
              value={c.at ? clock(c.at) : '—'}
            />
          ))}
        </Group>
      )}
    </Sheet>
  );
}
