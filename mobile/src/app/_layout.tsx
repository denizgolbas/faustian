// The app's stack: the tabs, the first start, pairing, the computers and settings, and the sheets
// (a permission, a question, all accounts full). Colours follow the system's light or dark theme,
// or the one chosen in Ayarlar; with "Open with Face ID" on, the app is locked until the owner
// unlocks it.
import { useEffect, useRef, useState } from 'react';
import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';
import { AppState, View } from 'react-native';
import { OutboxSender, setOutboxStore } from '../chat/outbox';
import { outboxFile } from '../chat/outboxfile';
import { LiveSync } from '../live/sync';
import { LinkProvider } from '../state';
import { sheetOptions, usePalette } from '../b';
import { Locked } from '../b/Locked';
import { confirmOwner } from '../b/faceid';
import { loadPrefs, prefsLoaded, usePrefs } from '../b/prefs';
import { B } from '../b/words';

export default function Layout() {
  const p = usePalette();
  const prefs = usePrefs();
  const [ready, setReady] = useState(prefsLoaded());
  const [locked, setLocked] = useState(false);

  const lockedRef = useRef(false);
  const lock = (on: boolean) => { lockedRef.current = on; setLocked(on); };
  const unlock = async () => { if (await confirmOwner(B.settings.unlock)) { lock(false); } };

  // Messages written before the app was closed, still waiting to go (chat/outbox.ts).
  useEffect(() => { setOutboxStore(outboxFile()); }, []);

  useEffect(() => {
    if (prefsLoaded()) { return; }
    loadPrefs().then((loaded) => {
      setReady(true);
      if (loaded.lockOpen) { lock(true); unlock(); }
    });
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Back from the background with the lock on: locked, and Face ID asked again.
  useEffect(() => {
    if (!prefs.lockOpen) { return; }
    const sub = AppState.addEventListener('change', (s) => {
      if (s === 'background') { lock(true); } else if (s === 'active' && lockedRef.current) { unlock(); }
    });
    return () => sub.remove();
  }, [prefs.lockOpen]); // eslint-disable-line react-hooks/exhaustive-deps

  // Pushed screens that still draw the system's header (the chat, previews, a file).
  const header = { headerShown: true, title: '', headerStyle: { backgroundColor: p.bg }, headerTintColor: p.tx, headerShadowVisible: false };
  if (!ready) { return <View style={{ flex: 1, backgroundColor: p.bg }} />; }
  return (
    <LinkProvider>
      <StatusBar style={p.dark ? 'light' : 'dark'} />
      <OutboxSender />
      <LiveSync />
      <Stack screenOptions={{ headerShown: false, contentStyle: { backgroundColor: p.bg }, headerBackButtonDisplayMode: 'minimal' }}>
        <Stack.Screen name="(tabs)" />
        <Stack.Screen name="welcome" options={{ animation: 'fade' }} />
        <Stack.Screen name="notify" options={{ animation: 'fade', gestureEnabled: false }} />
        <Stack.Screen name="pair" options={{ presentation: 'fullScreenModal', contentStyle: { backgroundColor: '#121110' } }} />
        <Stack.Screen name="computers" />
        <Stack.Screen name="settings" />
        <Stack.Screen name="permission" options={sheetOptions(p, 'fit')} />
        <Stack.Screen name="question" options={sheetOptions(p, 'full')} />
        <Stack.Screen name="full" options={sheetOptions(p, 'full')} />
        <Stack.Screen name="chat/[key]" />
        <Stack.Screen name="new" options={{ presentation: 'modal' }} />
        <Stack.Screen name="job/[id]" />
        <Stack.Screen name="previews/[key]" options={header} />
        <Stack.Screen name="file" options={header} />
      </Stack>
      {locked ? <Locked onUnlock={unlock} /> : null}
    </LinkProvider>
  );
}
