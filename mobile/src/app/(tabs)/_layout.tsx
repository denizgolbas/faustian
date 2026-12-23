// The five areas of the drawings as tabs: Şimdi, Projeler, İşler, Hesaplar, Daha (route files
// index, projeler, isler, hesaplar, diger). Without a paired computer the welcome comes first.
/// <reference types="expo/types/metro-require" />
import { Redirect } from 'expo-router';
import { Tabs } from 'expo-router/tabs';
import { useLink } from '../../state';
import { TabBar, TABS } from '../../TabBar';
import { C } from '../../theme';
import { Spinner } from '../../ui';

// The tabs are drawn by TabBar in their fixed order; Şimdi opens first. A tab's screen is the
// file of its name here; only the files that are there are declared, so a build without one of
// them (each area lands on its own) shows that tab dim instead of warning.
const FILES = require.context('./', false, /^\.\/(index|projeler|isler|hesaplar|diger)\.tsx$/).keys();
const PRESENT = TABS.filter((t) => FILES.includes(`./${t.name}.tsx`));
export const unstable_settings = { anchor: 'index' };

export default function TabsLayout() {
  const link = useLink();
  if (!link.loaded) { return <Spinner />; }
  if (!link.computers.length) { return <Redirect href="/welcome" />; }
  const waiting = link.chats.filter((c) => c.state === 'permission').length;
  return (
    <Tabs
      backBehavior="initialRoute"
      tabBar={(props) => <TabBar {...props} badges={{ index: waiting }} />}
      screenOptions={{ headerShown: false, sceneStyle: { backgroundColor: C.bg0 } }}
    >
      {PRESENT.map((t) => <Tabs.Screen key={t.name} name={t.name} options={{ title: t.label }} />)}
    </Tabs>
  );
}
