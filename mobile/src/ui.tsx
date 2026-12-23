// Small shared pieces of the screens.
import type { ReactNode } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, Text, View, type ViewStyle } from 'react-native';
import { T } from './theme';

export function Button({ title, onPress, kind = 'primary', disabled, testID }: { title: string; onPress(): void; kind?: 'primary' | 'plain' | 'danger'; disabled?: boolean; testID?: string }) {
  return (
    <Pressable
      accessibilityRole="button"
      testID={testID}
      onPress={onPress}
      disabled={disabled}
      style={({ pressed }) => [s.button, kind === 'primary' ? s.primary : kind === 'danger' ? s.danger : s.plain, (pressed || disabled) && { opacity: 0.6 }]}
    >
      <Text style={[s.buttonText, kind === 'primary' && { color: '#fff' }, kind === 'danger' && { color: T.bad }]}>{title}</Text>
    </Pressable>
  );
}

export function Center({ children, style }: { children: ReactNode; style?: ViewStyle }) {
  return <View style={[s.center, style]}>{children}</View>;
}

export function Spinner({ label }: { label?: string }) {
  return (
    <Center>
      <ActivityIndicator color={T.emberHi} />
      {label ? <Text style={[s.note, { marginTop: 12 }]}>{label}</Text> : null}
    </Center>
  );
}

export function Dot({ color }: { color: string }) {
  return <View style={[s.dot, { backgroundColor: color }]} />;
}

export const stateColor = (state: string) => (state === 'permission' ? T.warn : state === 'running' || state === 'starting' ? T.ok : state === 'error' ? T.bad : T.dim);

export const s = StyleSheet.create({
  screen: { flex: 1, backgroundColor: T.bg },
  center: { flex: 1, alignItems: 'center', justifyContent: 'center', padding: 24, backgroundColor: T.bg },
  title: { color: T.text, fontSize: 26, fontWeight: '700', textAlign: 'center' },
  h2: { color: T.text, fontSize: 20, fontWeight: '700' },
  body: { color: T.text, fontSize: 16, lineHeight: 23 },
  note: { color: T.muted, fontSize: 14, lineHeight: 20, textAlign: 'center' },
  button: { minHeight: 50, borderRadius: 14, paddingHorizontal: 18, alignItems: 'center', justifyContent: 'center', alignSelf: 'stretch', marginTop: 12 },
  primary: { backgroundColor: T.ember },
  plain: { borderWidth: 1, borderColor: T.line2, backgroundColor: T.card },
  danger: { borderWidth: 1, borderColor: T.line2 },
  buttonText: { color: T.text, fontSize: 16, fontWeight: '600' },
  dot: { width: 9, height: 9, borderRadius: 5 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 16, paddingVertical: 14, borderBottomWidth: StyleSheet.hairlineWidth, borderBottomColor: T.line2 },
  input: { alignSelf: 'stretch', minHeight: 48, borderRadius: 12, borderWidth: 1, borderColor: T.line2, backgroundColor: T.raise, color: T.text, paddingHorizontal: 14, fontSize: 15, marginTop: 12 },
  code: { color: T.text, fontSize: 44, fontWeight: '700', letterSpacing: 6, marginVertical: 18, fontVariant: ['tabular-nums'] },
});
