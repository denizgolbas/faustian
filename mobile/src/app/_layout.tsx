import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';
import { LinkProvider } from '../state';
import { T } from '../theme';

export default function Layout() {
  return (
    <LinkProvider>
      <StatusBar style="light" />
      <Stack
        screenOptions={{
          headerStyle: { backgroundColor: T.bg },
          headerTintColor: T.emberHi,
          headerTitleStyle: { color: T.text },
          contentStyle: { backgroundColor: T.bg },
          headerBackButtonDisplayMode: 'minimal',
        }}
      >
        <Stack.Screen name="index" options={{ title: 'Faustian' }} />
        <Stack.Screen name="pair" options={{ title: '', presentation: 'modal' }} />
        <Stack.Screen name="computer/[fp]" options={{ title: '' }} />
        <Stack.Screen name="chat/[key]" options={{ title: '' }} />
        <Stack.Screen name="new" options={{ title: '' }} />
        <Stack.Screen name="previews/[key]" options={{ title: '' }} />
        <Stack.Screen name="file" options={{ title: '' }} />
      </Stack>
    </LinkProvider>
  );
}
