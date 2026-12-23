// The parts only the project screens draw (b.css): the progress ring, the step segments, the top
// bar with a title in the middle, the action bar at the bottom, the quiet empty note, the fade
// under a floating bar, a short menu, and opening a chat. Everything else is the shared set in
// src/b/.
import { useEffect, useState, type ReactNode } from 'react';
import { ActionSheetIOS, Alert, Keyboard, Platform, StyleSheet, Text, View } from 'react-native';
import { router } from 'expo-router';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { alpha, GlassButton, TYPE, usePalette } from '../b';

/** A progress ring (.ring), `value` 0 to 1, drawn with two clipped half rings. */
export function Ring({ value, size = 72, width = 8, children }: { value: number; size?: number; width?: number; children?: ReactNode }) {
  const pal = usePalette();
  const deg = Math.max(0, Math.min(1, value)) * 360;
  const half = (side: 'l' | 'r') => {
    const rot = side === 'r' ? -135 + Math.min(deg, 180) : 45 + Math.max(0, deg - 180);
    return (
      <View style={{ position: 'absolute', top: 0, left: side === 'r' ? size / 2 : 0, width: size / 2, height: size, overflow: 'hidden' }}>
        <View style={{ position: 'absolute', top: 0, left: side === 'r' ? -size / 2 : 0, width: size, height: size, borderRadius: size / 2, borderWidth: width, borderColor: 'transparent', borderTopColor: pal.ok, borderRightColor: pal.ok, transform: [{ rotate: `${rot}deg` }] }} />
      </View>
    );
  };
  return (
    <View style={{ width: size, height: size }}>
      <View style={{ position: 'absolute', inset: 0, borderRadius: size / 2, borderWidth: width, borderColor: pal.s3 }} />
      {deg > 0 ? half('r') : null}
      {deg > 180 ? half('l') : null}
      <View style={[StyleSheet.absoluteFill, { alignItems: 'center', justifyContent: 'center' }]}>{children}</View>
    </View>
  );
}

/** The segments of a project's steps (.segs): one per step, each filled by how much of it is done. */
export function Segs({ parts, dim }: { parts: number[]; dim?: boolean }) {
  const pal = usePalette();
  const c = dim ? alpha(pal.ok, 0.75) : pal.ok;
  return (
    <View style={{ flex: 1, flexDirection: 'row', gap: 4 }}>
      {parts.map((v, i) => (
        <View key={i} style={{ flex: 1, height: 6, borderRadius: 3, backgroundColor: pal.s3, overflow: 'hidden' }}>
          <View style={{ width: `${Math.round(Math.max(0, Math.min(1, v)) * 100)}%`, height: 6, borderRadius: 3, backgroundColor: c }} />
        </View>
      ))}
    </View>
  );
}

/** A pushed screen's top bar (.nav): back, a title in the middle (or nothing), a right button. */
export function Nav({ title, sub, right }: { title?: string; sub?: string; right?: ReactNode }) {
  const pal = usePalette();
  return (
    <View style={k.nav}>
      <GlassButton icon="chev-l" label="Back" testID="nav-back" onPress={() => (router.canGoBack() ? router.back() : router.replace('/projeler'))} />
      <View style={{ flex: 1, minWidth: 0, alignItems: 'center' }}>
        {title ? <Text style={[TYPE.hl, { color: pal.tx, lineHeight: 21 }]} numberOfLines={1}>{title}</Text> : null}
        {sub ? <Text style={[TYPE.fn, { color: pal.tx2, marginTop: 1 }]} numberOfLines={1}>{sub}</Text> : null}
      </View>
      {right || <View style={{ width: 44 }} />}
    </View>
  );
}

/** The glass bar at the bottom of a screen with its choices (.actbar): a line saying what happens, then buttons. */
export function ActionBar({ note, children }: { note?: string; children: ReactNode }) {
  const pal = usePalette();
  const insets = useSafeAreaInsets();
  const kb = useKeyboardHeight();
  return (
    <View style={[k.actbar, { bottom: kb ? kb + 8 : Math.max(insets.bottom - 8, 12), backgroundColor: pal.dark ? 'rgba(28,28,32,0.94)' : 'rgba(255,255,255,0.95)', borderColor: pal.glassLine, shadowOpacity: pal.dark ? 0.6 : 0.2 }]}>
      {note ? <Text style={[k.actNote, { color: pal.tx2 }]}>{note}</Text> : null}
      <View style={{ flexDirection: 'row', gap: 10 }}>{children}</View>
    </View>
  );
}

/** The keyboard's height while it is up, else 0, so a bar at the bottom can sit above it. */
function useKeyboardHeight(): number {
  const [h, setH] = useState(0);
  useEffect(() => {
    const show = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillShow' : 'keyboardDidShow', (e) => setH(e.endCoordinates.height));
    const hide = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillHide' : 'keyboardDidHide', () => setH(0));
    return () => { show.remove(); hide.remove(); };
  }, []);
  return h;
}

/** A quiet, centred note for a screen with nothing to show, with an optional button. */
export function Empty({ title, text, action }: { title: string; text?: string; action?: ReactNode }) {
  const pal = usePalette();
  return (
    <View style={{ paddingHorizontal: 12, paddingTop: 40, alignItems: 'center', gap: 8 }}>
      <Text style={[TYPE.hl, { color: pal.tx, textAlign: 'center' }]}>{title}</Text>
      {text ? <Text style={[TYPE.sub, { color: pal.tx2, textAlign: 'center' }]}>{text}</Text> : null}
      {action ? <View style={{ marginTop: 12, alignSelf: 'stretch' }}>{action}</View> : null}
    </View>
  );
}

/** The bottom fade that lets the list pass under a floating bar (.fade). */
export function Fade({ height = 150 }: { height?: number }) {
  const pal = usePalette();
  return <View pointerEvents="none" style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height, backgroundImage: `linear-gradient(180deg, ${alpha(pal.bg, 0)}, ${pal.bg} 48%)` }} />;
}

const k = StyleSheet.create({
  nav: { height: 56, flexDirection: 'row', alignItems: 'center', gap: 10, paddingHorizontal: 16 },
  actbar: { position: 'absolute', left: 12, right: 12, padding: 14, borderRadius: 30, borderWidth: 1, shadowColor: '#000', shadowRadius: 20, shadowOffset: { width: 0, height: 12 } },
  actNote: { textAlign: 'center', fontSize: 14, lineHeight: 18, marginTop: 2, marginBottom: 12 },
});

/** A short menu of choices: the iOS action sheet, an alert elsewhere. The last choice is Cancel. */
export function menu(title: string | undefined, choices: { title: string; run(): void; destructive?: boolean }[], cancel: string) {
  if (Platform.OS === 'ios') {
    ActionSheetIOS.showActionSheetWithOptions(
      { title, options: [...choices.map((c) => c.title), cancel], cancelButtonIndex: choices.length, destructiveButtonIndex: choices.findIndex((c) => c.destructive) },
      (i) => { if (i < choices.length) { choices[i].run(); } },
    );
    return;
  }
  Alert.alert(title || '', undefined, [...choices.map((c) => ({ text: c.title, onPress: c.run, style: c.destructive ? 'destructive' as const : 'default' as const })), { text: cancel, style: 'cancel' as const }]);
}

/** Opens a chat of the computer by its summary. */
export function openChat(chat: { key: string; nickname?: string }) {
  router.push({ pathname: '/chat/[key]', params: { key: chat.key, title: chat.nickname || '' } });
}
