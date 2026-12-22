// Pairing: the QR scanner (the camera is asked for only here), or a pasted link when the camera
// is refused or not wanted. Then the six digits to compare with the computer's screen, while the
// computer's user approves.
import { useCallback, useEffect, useRef, useState } from 'react';
import { CameraView, useCameraPermissions } from 'expo-camera';
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import { router, useLocalSearchParams } from 'expo-router';
import { KeyboardAvoidingView, Linking, Platform, Text, TextInput, View } from 'react-native';
import { pair, PairError } from '../link/connection';
import { parsePairLink, type PairLink } from '../link/pairlink';
import { W } from '../i18n';
import { CLIENT, deviceName, useLink } from '../state';
import { T } from '../theme';
import { Button, Center, s, Spinner } from '../ui';

type Step = { kind: 'scan' } | { kind: 'paste'; error?: string } | { kind: 'pairing' } | { kind: 'compare'; code: string } | { kind: 'failed'; message: string };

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

export default function Pair() {
  const params = useLocalSearchParams<{ mode?: string; link?: string; '#'?: string }>();
  const given = givenLink(params);
  const [step, setStep] = useState<Step>(() => (given && !parsePairLink(given) ? { kind: 'paste', error: W.notALink } : params.mode === 'paste' || given ? { kind: 'paste' } : { kind: 'scan' }));
  const [text, setText] = useState('');
  const [permission, requestPermission] = useCameraPermissions();
  const busy = useRef(false);
  const link = useLink();

  const start = useCallback(async (parsed: PairLink) => {
    if (busy.current) { return; }
    busy.current = true;
    // Already paired with this computer: the link only brings new addresses.
    const known = link.computers.find((c) => c.fp === parsed.fingerprint);
    if (known || !parsed.code) {
      busy.current = false;
      if (known) { link.select(known.fp); router.replace(`/computer/${encodeURIComponent(known.fp)}`); } else { setStep({ kind: 'failed', message: W.badCode }); }
      return;
    }
    setStep({ kind: 'pairing' });
    try {
      const { computer, connection } = await pair(parsed, {
        name: deviceName(),
        client: CLIENT,
        onCompare: (code) => { Haptics.notificationAsync(Haptics.NotificationFeedbackType.Warning).catch(() => {}); setStep({ kind: 'compare', code }); },
      });
      Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success).catch(() => {});
      await link.addPaired(computer, connection);
      router.dismissTo(`/computer/${encodeURIComponent(computer.fp)}`);
    } catch (err) {
      setStep({ kind: 'failed', message: err instanceof PairError ? MESSAGES[err.reason] : W.offline });
    } finally {
      busy.current = false;
    }
  }, [link]);

  // Opened with a link (faustian:///pair?link=…, from another app or a simulator): paired at once.
  useEffect(() => {
    const parsed = given && link.loaded ? parsePairLink(given) : null;
    if (!parsed) { return; }
    const timer = setTimeout(() => start(parsed), 0);
    return () => clearTimeout(timer);
  }, [given, link.loaded, start]);

  const onScanned = useCallback(({ data }: { data: string }) => {
    if (busy.current || step.kind !== 'scan') { return; }
    const parsed = parsePairLink(data);
    if (parsed) { start(parsed); }
  }, [start, step.kind]);

  const submit = (value: string) => {
    const parsed = parsePairLink(value);
    if (!parsed) { setStep({ kind: 'paste', error: W.notALink }); return; }
    start(parsed);
  };

  if (step.kind === 'pairing') { return <Spinner label={W.pairing} />; }
  if (step.kind === 'compare') {
    return (
      <Center>
        <Text style={s.h2}>{W.pairing}</Text>
        <Text accessibilityLabel={step.code.split('').join(' ')} style={s.code}>{step.code}</Text>
        <Text style={s.note}>{W.compare}</Text>
      </Center>
    );
  }
  if (step.kind === 'failed') {
    return (
      <Center>
        <Text style={[s.body, { textAlign: 'center' }]}>{step.message}</Text>
        <Button title={W.retry} onPress={() => setStep({ kind: 'scan' })} />
        <Button kind="plain" title={W.paste} onPress={() => setStep({ kind: 'paste' })} />
      </Center>
    );
  }
  if (step.kind === 'paste') {
    return (
      <KeyboardAvoidingView style={s.screen} behavior={Platform.OS === 'ios' ? 'padding' : undefined}>
        <Center>
          <Text style={s.h2}>{W.paste}</Text>
          <TextInput
            style={s.input}
            value={text}
            onChangeText={setText}
            placeholder={W.pasteHint}
            placeholderTextColor={T.dim}
            autoCapitalize="none"
            autoCorrect={false}
            keyboardType="url"
            returnKeyType="go"
            onSubmitEditing={() => submit(text)}
          />
          {step.error ? <Text style={[s.note, { color: T.bad, marginTop: 8 }]}>{step.error}</Text> : null}
          <Button title={W.pasteGo} onPress={async () => { const v = text || (await Clipboard.getStringAsync()); setText(v); submit(v); }} />
          <Button kind="plain" title={W.scan} onPress={() => setStep({ kind: 'scan' })} />
        </Center>
      </KeyboardAvoidingView>
    );
  }
  // Scanning.
  if (!permission) { return <Spinner />; }
  if (!permission.granted) {
    return (
      <Center>
        <Text testID={permission.canAskAgain ? 'camera-why' : 'camera-denied'} style={[s.body, { textAlign: 'center' }]}>{permission.canAskAgain ? W.cameraWhy : W.cameraDenied}</Text>
        {permission.canAskAgain
          ? <Button title={W.cameraAllow} onPress={requestPermission} />
          : <Button title={W.openSettings} onPress={() => Linking.openSettings()} />}
        <Button testID="pair-paste" kind="plain" title={W.paste} onPress={() => setStep({ kind: 'paste' })} />
      </Center>
    );
  }
  return (
    <View style={s.screen}>
      <CameraView style={{ flex: 1 }} facing="back" barcodeScannerSettings={{ barcodeTypes: ['qr'] }} onBarcodeScanned={onScanned} />
      <View style={{ position: 'absolute', left: 0, right: 0, bottom: 0, padding: 20, paddingBottom: 36, backgroundColor: 'rgba(11,11,13,0.82)' }}>
        <Text style={s.note}>{W.aim}</Text>
        <Button kind="plain" title={W.paste} onPress={() => setStep({ kind: 'paste' })} />
      </View>
    </View>
  );
}
