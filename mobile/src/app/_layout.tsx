import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';
import { OutboxSender } from '../chat/outbox';
import { LinkProvider } from '../state';
import { C, T } from '../theme';

export default function Layout() {
  return (
    <LinkProvider>
      <StatusBar style="auto" />
      <OutboxSender />
      <Stack
        screenOptions={{
          headerStyle: { backgroundColor: C.bg0 },
          headerTintColor: C.ember,
          headerTitleStyle: { color: T.text },
          headerShadowVisible: false,
          contentStyle: { backgroundColor: C.bg0 },
          headerBackButtonDisplayMode: 'minimal',
        }}
      >
        <Stack.Screen name="(tabs)" options={{ headerShown: false }} />
        <Stack.Screen name="welcome" options={{ headerShown: false, animation: 'fade' }} />
        <Stack.Screen name="pair" options={{ title: '', presentation: 'modal' }} />
        <Stack.Screen name="computer/[fp]" options={{ title: '' }} />
        <Stack.Screen name="chat/[key]" options={{ title: '', headerShown: false }} />
        <Stack.Screen name="new" options={{ title: '', headerShown: false, presentation: 'modal' }} />
        <Stack.Screen name="job/[id]" options={{ title: '', headerShown: false }} />
        <Stack.Screen name="previews/[key]" options={{ title: '' }} />
        <Stack.Screen name="file" options={{ title: '' }} />
      </Stack>
    </LinkProvider>
  );
}
