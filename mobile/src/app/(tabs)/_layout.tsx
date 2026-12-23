// The four tabs of direction B: Şimdi, Projeler, İşler, Hesaplar (route files index, projeler,
// isler, hesaplar), drawn by the floating glass Dock with the "+" for a new agent and the live
// strip above it. Without a paired computer the welcome comes first.
/// <reference types="expo/types/metro-require" />
import { Redirect } from 'expo-router';
import { Tabs } from 'expo-router/tabs';
import { View } from 'react-native';
import { useLink } from '../../state';
import { Dock, TABS } from '../../b/Dock';
import { usePalette } from '../../b';
import { useInboxCount } from '../../now/inbox';

// A tab's screen is the file of its name here; only the files that are there are declared, so a
// build without one of them shows that tab dim instead of warning.
const FILES = require.context('./', false, /^\.\/(index|projeler|isler|hesaplar)\.tsx$/).keys();
const PRESENT = TABS.filter((t) => FILES.includes(`./${t.name}.tsx`));
export const unstable_settings = { anchor: 'index' };

export default function TabsLayout() {
  const link = useLink();
  const p = usePalette();
  const waiting = useInboxCount();
  if (!link.loaded) { return <View style={{ flex: 1, backgroundColor: p.bg }} />; }
  if (!link.computers.length) { return <Redirect href="/welcome" />; }
  return (
    <Tabs
      backBehavior="initialRoute"
      tabBar={(props) => <Dock {...props} badges={{ index: waiting }} />}
      screenOptions={{ headerShown: false, sceneStyle: { backgroundColor: p.bg } }}
    >
      {PRESENT.map((t) => <Tabs.Screen key={t.name} name={t.name} options={{ title: t.label }} />)}
    </Tabs>
  );
}
