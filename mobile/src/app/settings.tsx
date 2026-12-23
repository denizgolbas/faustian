// Settings (direction B, settings): a plain grouped list with system switches, one decision per
// row. Which notifications to get, Face ID to open the app and for every permission, the theme.
// Notifications are kept here for when the computer can send them to the phone; when the system
// has them off for Faustian, a banner says so and opens the system's settings.
import { useEffect, useState } from 'react';
import { router } from 'expo-router';
import { ActionSheetIOS, Alert, Linking, Platform, ScrollView, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Notifications from 'expo-notifications';
import { useLink } from '../state';
import { Banner, Group, Row, usePalette } from '../b';
import { Nav } from '../b/Nav';
import { canCheck, confirmOwner } from '../b/faceid';
import { setPrefs, usePrefs, type Theme } from '../b/prefs';
import { B } from '../b/words';

const S = B.settings;
const THEMES: Theme[] = ['system', 'dark', 'light'];

export default function Settings() {
  const prefs = usePrefs();
  const link = useLink();
  const insets = useSafeAreaInsets();
  usePalette();
  const [denied, setDenied] = useState(false);
  const [lockable, setLockable] = useState(true);
  useEffect(() => {
    Notifications.getPermissionsAsync().then((s) => setDenied(s.status === 'denied')).catch(() => {});
    canCheck().then(setLockable);
  }, []);
  const notify = (key: keyof typeof prefs.notify) => ({ value: prefs.notify[key], onChange: (on: boolean) => setPrefs({ notify: { ...prefs.notify, [key]: on } }) });
  const lock = (key: 'lockOpen' | 'lockEach') => ({
    value: prefs[key],
    onChange: async (on: boolean) => { if (!on || (await confirmOwner(key === 'lockOpen' ? S.faceIdOpen : S.faceIdEach))) { setPrefs({ [key]: on }); } },
  });
  const pickTheme = () => {
    const labels = THEMES.map((t) => S.themes[t]);
    if (Platform.OS === 'ios') {
      ActionSheetIOS.showActionSheetWithOptions({ title: S.theme, options: [...labels, W_CANCEL], cancelButtonIndex: labels.length }, (i) => { if (i < THEMES.length) { setPrefs({ theme: THEMES[i] }); } });
    } else {
      Alert.alert(S.theme, undefined, THEMES.map((t) => ({ text: S.themes[t], onPress: () => setPrefs({ theme: t }) })));
    }
  };
  return (
    <View style={{ flex: 1 }}>
      <Nav title={S.title} backLabel={B.computers.title} />
      <ScrollView contentContainerStyle={{ paddingHorizontal: 20, paddingTop: 2, paddingBottom: insets.bottom + 30 }}>
        {denied ? <View style={{ marginTop: 18 }}><Banner icon="bell" title={S.notifyOff} text={S.openSettings} onPress={() => Linking.openSettings()} /></View> : null}
        <Group header={S.notifications} footer={S.notifyFoot}>
          <Row icon="term" title={S.permAndAsk} toggle={notify('perm')} />
          <Row icon="check" title={S.jobDone} toggle={notify('done')} />
          <Row icon="warn" title={S.onError} toggle={notify('error')} />
          <Row icon="bell" title={S.timeSensitive} toggle={notify('now')} />
          <Row icon="laptop" title={S.perComputer} value={String(link.computers.length)} chevron onPress={() => router.back()} />
        </Group>
        <Group header={S.security} footer={lockable ? undefined : S.faceIdNone}>
          <Row icon="faceid" title={S.faceIdOpen} toggle={lock('lockOpen')} disabled={!lockable} />
          <Row icon="shield" title={S.faceIdEach} toggle={lock('lockEach')} disabled={!lockable} />
        </Group>
        <Group header={S.look}>
          <Row testID="settings-theme" icon="moon" title={S.theme} value={S.themes[prefs.theme]} chevron onPress={pickTheme} />
        </Group>
      </ScrollView>
    </View>
  );
}

const W_CANCEL = B.pair.cancel;
