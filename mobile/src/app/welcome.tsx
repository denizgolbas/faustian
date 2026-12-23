// The first start (direction B, welcome): what the app is in two lines, the tools it works with,
// and the one main way in, the QR code; pasting a link is always there too (for App Review and
// for whoever cannot use the camera).
import { Redirect, router } from 'expo-router';
import { Image, ScrollView, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { useLink } from '../state';
import { Button, Icon, TOOL_LOGOS, Txt, usePalette } from '../b';
import { B } from '../b/words';

const TOOLS = ['claude', 'codex', 'gemini', 'antigravity'];

export default function Welcome() {
  const link = useLink();
  const p = usePalette();
  const insets = useSafeAreaInsets();
  if (link.loaded && link.computers.length) { return <Redirect href="/" />; }
  return (
    <View style={{ flex: 1, backgroundColor: p.bg, backgroundImage: 'radial-gradient(420px 380px at 50% 22%, rgba(255,106,61,0.22), transparent 70%)' }}>
      <ScrollView contentContainerStyle={{ flexGrow: 1, paddingTop: insets.top + 85, paddingBottom: Math.max(insets.bottom, 20) + 20 }}>
        <View style={{ alignItems: 'center' }}>
          {/* icon.png has a transparent 100/1024 margin: crop it so the glow follows the icon's own shape */}
          <View style={{ width: 120, height: 120, borderRadius: 27, boxShadow: '0 20px 50px -6px rgba(255,106,61,0.5)' }}>
            <Image source={require('../../assets/icon.png')} style={{ width: 149, height: 149, margin: -14.5 }} accessibilityIgnoresInvertColors />
          </View>
        </View>
        <View style={{ paddingHorizontal: 32, marginTop: 52 }}>
          <Txt v="d1" accessibilityRole="header" style={{ fontSize: 38, lineHeight: 44, textAlign: 'center' }}>{B.welcome.title}</Txt>
          <Txt v="bd" color={p.tx2} style={{ marginTop: 14, textAlign: 'center' }}>{B.welcome.text}</Txt>
        </View>
        <View style={{ flexDirection: 'row', justifyContent: 'center', gap: 10, marginTop: 26 }}>
          {TOOLS.map((t) => (
            <View key={t} style={{ width: 40, height: 40, borderRadius: 13, backgroundColor: p.s3, alignItems: 'center', justifyContent: 'center' }}>
              <Image source={TOOL_LOGOS[t]} style={{ width: 22, height: 22 }} />
            </View>
          ))}
        </View>
        <View style={{ flex: 1, minHeight: 40 }} />
        <View style={{ paddingHorizontal: 24 }}>
          <View style={{ flexDirection: 'row', justifyContent: 'center', alignItems: 'center', gap: 8, marginBottom: 18 }}>
            <Icon name="lock" size={20} color={p.tx3} />
            <Txt v="sub">{B.welcome.secure}</Txt>
          </View>
          <Button testID="welcome-scan" kind="primary" size="wide" icon="qr" title={B.welcome.scan} onPress={() => router.push('/pair')} />
          <Button testID="welcome-paste" size="wide" icon="link" title={B.welcome.paste} style={{ marginTop: 10 }} onPress={() => router.push({ pathname: '/pair', params: { mode: 'paste' } })} />
        </View>
      </ScrollView>
    </View>
  );
}
