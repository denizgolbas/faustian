// Asking for notifications (direction B, notify), once, after the first pairing and before the
// system's own question: what would come, shown with the new computer's own agents, and why it is
// safe. "Turn on" asks the system; "Not now" leaves it for Ayarlar.
import { router } from 'expo-router';
import { Image, ScrollView, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Notifications from 'expo-notifications';
import { fill } from '../i18n';
import { useLink } from '../state';
import { Button, Pill, Txt, shadowOf, usePalette } from '../b';
import { setPrefs } from '../b/prefs';
import { B } from '../b/words';

const N = B.notify;

export default function Notify() {
  const link = useLink();
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const computer = link.current?.name || '';
  const names = link.chats.map((c) => c.nickname).filter(Boolean);
  const samples = [
    { title: fill(N.sampleAsk, names[0] || B.tabs.newAgent), text: fill(N.sampleAskText, computer), time: N.now },
    { title: fill(N.sampleQ, names[1] || names[0] || B.tabs.newAgent), text: N.sampleQText, time: N.min2 },
    { title: N.sampleDone, text: N.sampleDoneText, time: '09:02' },
  ];
  const done = () => { setPrefs({ notifyAsked: true }); router.replace('/'); };
  return (
    <View style={{ flex: 1, backgroundColor: p.bg }}>
      <ScrollView contentContainerStyle={{ paddingTop: insets.top + 40, paddingBottom: 200 }}>
        <View style={{ paddingHorizontal: 28 }}>
          {computer ? <Pill big tone="ok" icon="check" text={fill(N.added, computer)} /> : null}
          <Txt v="t1" accessibilityRole="header" style={{ marginTop: 22, fontSize: 32, lineHeight: 38 }}>{N.title}</Txt>
          <Txt v="bd" color={p.tx2} style={{ marginTop: 14 }}>{N.text}</Txt>
        </View>
        <View style={{ marginTop: 36, marginHorizontal: 16, gap: 10 }} accessibilityElementsHidden importantForAccessibility="no-hide-descendants">
          {samples.map((s, i) => (
            <View key={i} style={{ flexDirection: 'row', gap: 12, borderRadius: 24, paddingVertical: 14, paddingHorizontal: 16, backgroundColor: i ? p.s1 : p.s2, borderWidth: 1, borderColor: i ? p.hair : p.hair2, opacity: [1, 0.75, 0.45][i], boxShadow: i ? undefined : shadowOf(p) }}>
              <Image source={require('../../assets/icon.png')} style={{ width: 38, height: 38, borderRadius: 10 }} />
              <View style={{ flex: 1, minWidth: 0 }}>
                <View style={{ flexDirection: 'row', justifyContent: 'space-between', gap: 8 }}>
                  <Txt v="hl" style={{ fontSize: 16, flexShrink: 1 }} numberOfLines={1}>{s.title}</Txt>
                  <Txt v="fn">{s.time}</Txt>
                </View>
                <Txt v="sub" style={{ fontSize: 16, lineHeight: 21, marginTop: 2 }} numberOfLines={2}>{s.text}</Txt>
              </View>
            </View>
          ))}
        </View>
      </ScrollView>
      <View style={{ position: 'absolute', left: 24, right: 24, bottom: Math.max(insets.bottom, 20) + 6 }}>
        <Button testID="notify-on" kind="primary" size="wide" title={N.turnOn} onPress={async () => { try { await Notifications.requestPermissionsAsync(); } catch { /* asked again from Ayarlar */ } done(); }} />
        <Button testID="notify-later" kind="ghost" size="wide" title={N.notNow} style={{ marginTop: 6, height: 48 }} onPress={done} />
      </View>
    </View>
  );
}
