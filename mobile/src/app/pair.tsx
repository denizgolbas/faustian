// Pairing (direction B, pair-qr and pair-code): the camera full screen with the frame in the middle
// (the camera is asked for only here), and pasting the link always at the bottom. Then the six
// digits, large, to compare with the computer's screen while its user approves there; nothing to
// press on the phone. After the first pairing, the notification question comes once.
import { useCallback, useEffect, useRef, useState } from 'react';
import { CameraView, useCameraPermissions } from 'expo-camera';
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import { router, useLocalSearchParams } from 'expo-router';
import { KeyboardAvoidingView, Linking, Platform, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { pair, PairError, type Connection } from '../link/connection';
import { parsePairLink, type PairLink } from '../link/pairlink';
import { fill, W } from '../i18n';
import { CLIENT, deviceName, useLink } from '../state';
import { StatusBar } from 'expo-status-bar';
import { Button, computerIcon, GlassButton, Icon, PaletteScope, Spin, Txt, usePalette, DARK, TYPE } from '../b';
import { ek } from '../b/ek';
import { currentPrefs } from '../b/prefs';
import { B } from '../b/words';

const P = B.pair;

type Step = { kind: 'scan' } | { kind: 'paste'; error?: string } | { kind: 'pairing'; name: string } | { kind: 'compare'; code: string; name: string } | { kind: 'failed'; message: string };

const MESSAGES: Record<PairError['reason'], string> = { 'wrong-key': W.wrongKey, offline: W.offline, rejected: W.rejected, code: W.badCode, paired: W.paired };

/**
 * The pairing link given to faustian:///pair?link=…. The router decodes the whole address before it
 * reads it, so the link's own fragment (`#a=…&c=…&h=…`) arrives as a parameter named `#`.
 */
function givenLink(params: Record<string, string | string[] | undefined>): string {
  const link = typeof params.link === 'string' ? params.link : '';
  const hash = typeof params['#'] === 'string' ? params['#'] : '';
  return link && hash && !link.includes('#') ? `${link}#${hash}` : link;
}

/**
 * The computer's name as its local address in the link says it ("Mac mini.local" → "Mac mini"), or
 * ''. Read from the link's text: an address with a space in its name is not one the phone dials.
 */
function nameOf(raw: string): string {
  let text = raw;
  for (let i = 0; i < 3 && /%[0-9a-f]{2}/i.test(text); i++) {
    try { text = decodeURIComponent(text); } catch { break; }
  }
  const m = /:\/\/([^/:,#?&]+)\.local\b/i.exec(text);
  return m ? m[1] : '';
}

export default function Pair() {
  const params = useLocalSearchParams<{ mode?: string; link?: string; '#'?: string }>();
  const given = givenLink(params);
  const [step, setStep] = useState<Step>(() => (given && !parsePairLink(given) ? { kind: 'paste', error: W.notALink } : params.mode === 'paste' || given ? { kind: 'paste' } : { kind: 'scan' }));
  const [text, setText] = useState('');
  const [permission, requestPermission] = useCameraPermissions();
  const busy = useRef(false);
  const cancelled = useRef(false);
  const link = useLink();
  const insets = useSafeAreaInsets();

  const close = () => { cancelled.current = true; if (router.canGoBack()) { router.back(); } else { router.replace('/welcome'); } };

  const start = useCallback(async (parsed: PairLink, raw: string) => {
    if (busy.current) { return; }
    busy.current = true;
    // Already paired with this computer: the link only brings new addresses.
    const known = link.computers.find((c) => c.fp === parsed.fingerprint);
    if (known || !parsed.code) {
      busy.current = false;
      if (known) { link.select(known.fp); router.dismissTo('/'); } else { setStep({ kind: 'failed', message: W.badCode }); }
      return;
    }
    const name = nameOf(raw);
    const first = !link.computers.length;
    setStep({ kind: 'pairing', name });
    let conn: Connection | null = null;
    try {
      const done = await pair(parsed, {
        name: deviceName(),
        client: CLIENT,
        onCompare: (code) => { Haptics.notificationAsync(Haptics.NotificationFeedbackType.Warning).catch(() => {}); setStep({ kind: 'compare', code, name }); },
      });
      conn = done.connection;
      if (cancelled.current) { conn.close(); return; }
      Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
      await link.addPaired(done.computer, done.connection);
      if (first && !currentPrefs().notifyAsked) { router.dismissTo('/'); router.push('/notify'); } else { router.dismissTo('/'); }
    } catch (err) {
      if (!cancelled.current) { setStep({ kind: 'failed', message: err instanceof PairError ? MESSAGES[err.reason] : W.offline }); }
    } finally {
      busy.current = false;
    }
  }, [link]);

  // Opened with a link (faustian:///pair?link=…, from another app or a simulator): paired at once.
  useEffect(() => {
    const parsed = given && link.loaded ? parsePairLink(given) : null;
    if (!parsed) { return; }
    const timer = setTimeout(() => start(parsed, given), 0);
    return () => clearTimeout(timer);
  }, [given, link.loaded, start]);

  const onScanned = useCallback(({ data }: { data: string }) => {
    if (busy.current || step.kind !== 'scan') { return; }
    const parsed = parsePairLink(data);
    if (parsed) { start(parsed, data); }
  }, [start, step.kind]);

  const submit = (value: string) => {
    const parsed = parsePairLink(value);
    if (!parsed) { setStep({ kind: 'paste', error: W.notALink }); return; }
    start(parsed, value);
  };

  const scanning = step.kind === 'scan' && !!permission?.granted;
  return (
    <PaletteScope.Provider value={DARK}>
    <View style={{ flex: 1, backgroundColor: '#121110' }}>
      {/* The camera's screen is dark in both themes: its status bar is light. */}
      <StatusBar style="light" />
      {/* The camera, or its warm dark stand-in, behind every step. */}
      {scanning || step.kind === 'pairing' || step.kind === 'compare'
        ? <CameraView style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0 }} facing="back" barcodeScannerSettings={{ barcodeTypes: ['qr'] }} onBarcodeScanned={scanning ? onScanned : undefined} />
        : null}
      <View pointerEvents="none" style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, backgroundImage: 'radial-gradient(300px 260px at 20% 85%, rgba(255,140,80,0.18), transparent 70%)', backgroundColor: scanning ? 'transparent' : 'rgba(18,17,16,0.55)' }} />
      <View style={{ paddingTop: insets.top, height: insets.top + 56, flexDirection: 'row', alignItems: 'center', justifyContent: 'flex-end', paddingHorizontal: 16, zIndex: 2 }}>
        {step.kind !== 'compare' ? <GlassButton testID="pair-close" icon="x" label={P.close} onPress={close} /> : null}
      </View>
      {step.kind === 'scan' ? <Scan permission={permission} requestPermission={requestPermission} onPaste={() => setStep({ kind: 'paste' })} /> : null}
      {step.kind === 'paste' ? (
        <Paste text={text} setText={setText} error={step.error} onSubmit={submit} onScan={() => setStep({ kind: 'scan' })} />
      ) : null}
      {step.kind === 'pairing' || step.kind === 'compare' ? <Compare step={step} onCancel={close} /> : null}
      {step.kind === 'failed' ? (
        <View style={{ flex: 1, justifyContent: 'center', paddingHorizontal: 28, gap: 12 }}>
          <Txt v="t1" color="#fff" style={{ textAlign: 'center' }}>{P.failedTitle}</Txt>
          <Txt v="co" color="rgba(255,255,255,0.75)" style={{ textAlign: 'center', marginBottom: 12 }}>{step.message}</Txt>
          <Button kind="primary" size="wide" title={P.retry} onPress={() => setStep({ kind: 'scan' })} />
          <Button size="wide" icon="link" title={P.paste} onPress={() => setStep({ kind: 'paste' })} />
        </View>
      ) : null}
    </View>
    </PaletteScope.Provider>
  );
}

/** The viewfinder, what to open on the computer, and the paste button (pair-qr). */
function Scan({ permission, requestPermission, onPaste }: { permission: ReturnType<typeof useCameraPermissions>[0]; requestPermission: () => void; onPaste: () => void }) {
  const insets = useSafeAreaInsets();
  const asked = permission && !permission.granted;
  return (
    <View style={{ flex: 1 }}>
      <View style={{ alignItems: 'center', marginTop: 98 }}>
        <Frame />
        {asked ? (
          <View style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, alignItems: 'center', justifyContent: 'center', paddingHorizontal: 60, gap: 16 }}>
            <Text testID={permission.canAskAgain ? 'camera-why' : 'camera-denied'} style={[TYPE.co, { color: 'rgba(255,255,255,0.8)', textAlign: 'center' }]}>{permission.canAskAgain ? W.cameraWhy : W.cameraDenied}</Text>
            <Button size="sm" title={permission.canAskAgain ? W.cameraAllow : W.openSettings} onPress={() => (permission.canAskAgain ? requestPermission() : Linking.openSettings())} />
          </View>
        ) : null}
      </View>
      <View style={{ position: 'absolute', left: 28, right: 28, bottom: Math.max(insets.bottom, 14) + 116, alignItems: 'center' }}>
        <Txt v="t1" color="#fff">{P.scanTitle}</Txt>
        <Txt v="co" color="rgba(255,255,255,0.75)" style={{ marginTop: 8, textAlign: 'center' }}>{P.scanText}</Txt>
      </View>
      <View style={{ position: 'absolute', left: 28, right: 28, bottom: Math.max(insets.bottom, 14) + 14 }}>
        <Button testID="pair-paste" size="wide" icon="link" title={P.paste} onPress={onPaste} style={{ backgroundColor: 'rgba(40,40,44,0.55)', borderWidth: 1, borderColor: 'rgba(255,255,255,0.1)' }} />
      </View>
    </View>
  );
}

/** The four white corners around where the code goes (b.css .vf). */
function Frame() {
  const S = 289;
  const corner = (pos: object, radii: object) => <View style={[{ position: 'absolute', width: 54, height: 54, borderColor: '#fff' }, pos, radii]} />;
  return (
    <View style={{ width: S, height: S }}>
      {corner({ top: 0, left: 0, borderTopWidth: 4, borderLeftWidth: 4 }, { borderTopLeftRadius: 34 })}
      {corner({ top: 0, right: 0, borderTopWidth: 4, borderRightWidth: 4 }, { borderTopRightRadius: 34 })}
      {corner({ bottom: 0, left: 0, borderBottomWidth: 4, borderLeftWidth: 4 }, { borderBottomLeftRadius: 34 })}
      {corner({ bottom: 0, right: 0, borderBottomWidth: 4, borderRightWidth: 4 }, { borderBottomRightRadius: 34 })}
    </View>
  );
}

/** Pasting the pairing link, for whoever cannot or will not use the camera. */
function Paste({ text, setText, error, onSubmit, onScan }: { text: string; setText: (v: string) => void; error?: string; onSubmit: (v: string) => void; onScan: () => void }) {
  return (
    <KeyboardAvoidingView style={{ flex: 1, justifyContent: 'center', paddingHorizontal: 24 }} behavior={Platform.OS === 'ios' ? 'padding' : undefined}>
      <Txt v="t1" color="#fff">{P.pasteTitle}</Txt>
      <TextInput
        style={[TYPE.bd, { marginTop: 20, minHeight: 56, borderRadius: 17, paddingHorizontal: 16, paddingVertical: 14, color: '#fff', backgroundColor: DARK.s3 }]}
        value={text}
        onChangeText={setText}
        placeholder={P.pasteHint}
        placeholderTextColor={DARK.tx3}
        autoCapitalize="none"
        autoCorrect={false}
        keyboardType="url"
        returnKeyType="go"
        onSubmitEditing={() => onSubmit(text)}
      />
      {error ? <Txt v="sub" color={DARK.err} style={{ marginTop: 10 }}>{error}</Txt> : null}
      <Button testID="pair-go" kind="primary" size="wide" title={P.pasteGo} style={{ marginTop: 20 }} onPress={async () => { const v = text || (await Clipboard.getStringAsync()); setText(v); onSubmit(v); }} />
      <Button size="wide" kind="ghost" icon="qr" title={P.scanInstead} style={{ marginTop: 6 }} onPress={onScan} />
    </KeyboardAvoidingView>
  );
}

/** The six digits to compare (pair-code), on a sheet over the blurred camera. */
function Compare({ step, onCancel }: { step: { kind: 'pairing' | 'compare'; name: string; code?: string }; onCancel: () => void }) {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const code = step.kind === 'compare' && step.code ? `${step.code.slice(0, 3)} ${step.code.slice(3)}` : '';
  return (
    <View style={{ position: 'absolute', left: 8, right: 8, bottom: 8, borderRadius: 46, backgroundColor: p.s2, borderWidth: 1, borderColor: p.hair2, paddingTop: 14, paddingHorizontal: 22, paddingBottom: Math.max(insets.bottom, 20) + 6, boxShadow: '0 -20px 60px -20px rgba(0,0,0,0.7)' }}>
      <View style={{ alignSelf: 'center', width: 40, height: 5, borderRadius: 3, backgroundColor: p.hair2, marginBottom: 18 }} />
      <View style={{ alignItems: 'center' }}>
        <View style={{ width: 64, height: 64, borderRadius: 20, backgroundColor: p.s3, alignItems: 'center', justifyContent: 'center', marginTop: 6 }}>
          <Icon name={computerIcon(step.name)} size={28} color={p.tx} />
        </View>
        <Txt v="sub" style={{ marginTop: 14 }}>{step.name ? fill(P.found, step.name) : P.foundAny}</Txt>
        <Txt v="t1" style={{ marginTop: 4 }}>{P.same}</Txt>
      </View>
      <View style={{ marginTop: 22, paddingVertical: 24, paddingHorizontal: 10, borderRadius: 26, backgroundColor: p.s3, borderWidth: 1, borderColor: p.hair, alignItems: 'center', minHeight: 100, justifyContent: 'center' }}>
        {code ? <Text testID="pair-code" accessibilityLabel={step.code?.split('').join(' ')} style={{ fontSize: 52, lineHeight: 56, fontWeight: '700', fontFamily: 'ui-rounded', letterSpacing: 2, color: p.tx, fontVariant: ['tabular-nums'] }}>{code}</Text> : <Spin />}
      </View>
      <Txt v="co" color={p.tx2} style={{ textAlign: 'center', marginTop: 16 }}>{step.name ? fill(P.compare, ek(step.name, 'gen')) : P.compareAny}</Txt>
      <View style={{ flexDirection: 'row', justifyContent: 'center', alignItems: 'center', gap: 10, marginTop: 22 }}>
        <Spin />
        <Txt v="co">{code ? P.waiting : P.connecting}</Txt>
      </View>
      <Button testID="pair-cancel" kind="ghost" size="wide" title={P.cancel} style={{ marginTop: 12 }} onPress={onCancel} />
    </View>
  );
}
