// The computers (direction B, computers): one card each, saying whether it can be reached and how
// (the same network, Tailscale, a tunnel). The phone talks to one at a time: the others say a tap
// switches to them. One out of reach shows the messages waiting for it. A long press forgets a
// computer. Settings open from the top right; a new computer is added with the QR code.
import { router } from 'expo-router';
import { Alert, ScrollView, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useOutbox } from '../chat/outbox';
import { fill, W } from '../i18n';
import type { Computer } from '../link/connection';
import { ago, routeOf } from '../now/model';
import { useLastSeen } from '../now/hooks';
import { useLink } from '../state';
import { Button, Card, computerIcon, GlassButton, Icon, Txt, usePalette } from '../b';
import { Nav } from '../b/Nav';
import { B } from '../b/words';

const K = B.computers;

export default function Computers() {
  const link = useLink();
  const insets = useSafeAreaInsets();
  return (
    <View style={{ flex: 1 }}>
      <Nav kicker={K.kicker} title={K.title} backLabel={B.tabs.now} right={<GlassButton testID="settings" icon="sliders" label={K.settings} onPress={() => router.push('/settings')} />} />
      <ScrollView contentContainerStyle={{ paddingHorizontal: 20, paddingTop: 22, paddingBottom: insets.bottom + 120, gap: 14 }}>
        {[...link.computers].sort((a, b) => Number(b.fp === link.current?.fp) - Number(a.fp === link.current?.fp)).map((c) => <ComputerCard key={c.fp} computer={c} />)}
      </ScrollView>
      <View style={{ position: 'absolute', left: 20, right: 20, bottom: Math.max(insets.bottom, 20) }}>
        <Button testID="computer-add" kind="primary" size="wide" icon="qr" title={K.add} onPress={() => router.push('/pair')} />
      </View>
    </View>
  );
}

function ComputerCard({ computer }: { computer: Computer }) {
  const link = useLink();
  const p = usePalette();
  const seen = useLastSeen();
  const queued = useOutbox({ fp: computer.fp }).length;
  const here = link.current?.fp === computer.fp;
  const online = here && link.status === 'online';
  const route = online && link.connection ? routeOf(link.connection.url) : null;
  const agents = here ? link.chats.filter((c) => c.state !== 'closed').length : 0;
  const sub = !here ? K.notLooking
    : online ? fill(K.online, K.routes[route || 'lan'] || '')
      : link.status === 'connecting' ? K.connecting
        : seen ? fill(K.offlineSince, ago(seen, B.since)) : K.offline;
  const name = computer.name || computer.addresses[0] || '';
  return (
    <Card
      testID="computer-row"
      padding={0}
      style={{ paddingVertical: 18, paddingHorizontal: 20 }}
      onPress={() => { if (here) { router.back(); } else { link.select(computer.fp); router.back(); } }}
      onLongPress={() => Alert.alert(W.forget, fill(W.forgetAsk, name), [
        { text: W.cancel, style: 'cancel' },
        { text: W.forgetYes, style: 'destructive', onPress: () => link.forget(computer.fp) },
      ])}
    >
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14 }}>
        <View style={{ width: 40, height: 40, borderRadius: 13, backgroundColor: p.s3, alignItems: 'center', justifyContent: 'center', opacity: here && !online && link.status !== 'connecting' ? 0.6 : 1 }}>
          <Icon name={computerIcon(name)} size={24} color={p.tx} />
        </View>
        <View style={{ flex: 1, minWidth: 0 }}>
          <Txt v="hl" numberOfLines={1}>{name}</Txt>
          <Txt v="sub" color={online ? p.ok : undefined} numberOfLines={1}>{sub}</Txt>
        </View>
        {online && agents ? <Txt v="sub">{agents === 1 ? K.agents1 : fill(K.agents, String(agents))}</Txt> : null}
      </View>
      {queued ? (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 10, marginTop: 14, paddingVertical: 12, paddingHorizontal: 14, borderRadius: 16, backgroundColor: p.s3 }}>
          <Icon name="clock" size={20} color={p.tx2} />
          <Txt v="co" style={{ flex: 1 }}>{queued === 1 ? K.queued1 : fill(K.queued, String(queued))}</Txt>
        </View>
      ) : null}
    </Card>
  );
}
