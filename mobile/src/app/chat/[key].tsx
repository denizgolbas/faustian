// A chat, followed live: the native timeline, the composer, the permission question as a sheet,
// Stop in the header, the model and mode. What it sends goes through the hub's `post` allowlist
// (remote/hub.js POSTABLE), as the phone page's chat frame does.
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ComponentRef } from 'react';
import { router, useLocalSearchParams, useNavigation } from 'expo-router';
import { Alert, FlatList, Keyboard, KeyboardAvoidingView, Platform, Pressable, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import * as ImagePicker from 'expo-image-picker';
import { Composer } from '../../chat/Composer';
import { ahead, apply, EMPTY, isAutomatic, itemsOf, modeOption, running, say, settingOptions, waitingPermission, wordsFor, type Chat as ChatState, type Item } from '../../chat/model';
import { Sheet, type Section } from '../../chat/Sheet';
import { ItemView, PermissionCard, Tail } from '../../chat/Timeline';
import { LOCALE, W } from '../../i18n';
import { useLink } from '../../state';
import { T } from '../../theme';
import { Spinner } from '../../ui';

const WORDS = wordsFor(/^tr\b/i.test(LOCALE) ? 'tr' : 'en');
/** The page's limit for a photo sent to a chat (media/remote/app.js). */
const MAX_PHOTO = 20 * 1024 * 1024;

export default function Chat() {
  const { key, title } = useLocalSearchParams<{ key: string; title?: string }>();
  const chatKey = String(key);
  const link = useLink();
  const navigation = useNavigation();
  const insets = useSafeAreaInsets();
  const [chat, setChat] = useState<ChatState | null>(null);
  const [text, setText] = useState('');
  const [sheet, setSheet] = useState<null | 'settings' | 'mode' | 'attach'>(null);
  /** Permission questions put off with Later: their sheet stays closed (the card in the timeline still answers). */
  const [later, setLater] = useState<Set<string>>(() => new Set());
  const [sending, setSending] = useState(false);
  /** The keyboard is up: it covers the home bar, so the composer leaves no room for it. */
  const [keyboard, setKeyboard] = useState(false);
  /** Where the screen starts under the header: the keyboard's height is counted from there. */
  const root = useRef<ComponentRef<typeof View>>(null);
  const [top, setTop] = useState(0);
  useEffect(() => {
    const up = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillShow' : 'keyboardDidShow', () => setKeyboard(true));
    const down = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillHide' : 'keyboardDidHide', () => setKeyboard(false));
    return () => { up.remove(); down.remove(); };
  }, []);
  const summary = link.chats.find((c) => c.key === chatKey);
  const { connection: conn, status, onUpdate } = link;
  const meta = chat?.meta || null;

  useEffect(() => {
    if (!conn || status !== 'online') { return; }
    const stop = onUpdate(chatKey, (msg) => setChat((prev) => apply(prev || EMPTY, msg)));
    conn.request({ t: 'follow', chat: chatKey });
    return () => { stop(); conn.send({ t: 'unfollow', chat: chatKey }); };
  }, [chatKey, conn, status, onUpdate]);

  /** Sends a chat action through the hub; says so when it did not go. */
  const post = useCallback(async (msg: Record<string, unknown>) => {
    if (!conn) { Alert.alert(W.notSent); return false; }
    const r = await conn.request({ t: 'post', chat: chatKey, msg }, 15000);
    if (!r.ok) { Alert.alert(W.notSent, r.error && r.error !== 'timeout' ? r.error : undefined); }
    return r.ok;
  }, [conn, chatKey]);

  const isRunning = running(meta);
  useLayoutEffect(() => {
    navigation.setOptions({
      title: meta?.nickname || summary?.nickname || title || '',
      headerRight: () => (
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 16 }}>
          <Text testID="chat-files" accessibilityRole="button" style={{ color: T.emberHi, fontSize: 15 }} onPress={() => router.push({ pathname: '/previews/[key]', params: { key: chatKey } })}>
            {W.files}
          </Text>
          {isRunning ? (
            <Text accessibilityRole="button" style={{ color: T.bad, fontSize: 15, fontWeight: '600' }} onPress={() => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); post({ type: 'cancel' }); }}>
              {W.stop}
            </Text>
          ) : null}
        </View>
      ),
    });
  }, [navigation, meta?.nickname, summary?.nickname, title, isRunning, post, chatKey]);

  const items = useMemo(() => (chat ? itemsOf(chat) : []), [chat]);
  // Newest at the bottom: the list is drawn upside down, so it stays at the end as items come.
  const reversed = useMemo(() => [...items].reverse(), [items]);
  const waiting = chat ? waitingPermission(chat) : null;

  if (!chat || !meta) { return <Spinner label={status === 'online' ? W.loading : W.connecting} />; }

  const decide = (item: string, option: string) => { post({ type: 'decide', item, option }); };
  const openFile = (path: string) => router.push({ pathname: '/file', params: { chat: chatKey, path } });

  const send = async () => {
    const body = text.trim();
    if (!body || sending) { return; }
    setSending(true);
    const ok = await post({ type: 'send', text: body });
    setSending(false);
    if (ok) { setText(''); Haptics.selectionAsync(); }
  };

  /** A choice of model, effort or mode; one that lets the agent act without asking asks first. */
  const choose = (id: string, value: string) => {
    if (isAutomatic(meta.options, id, value)) {
      Alert.alert(W.autoAsk, undefined, [{ text: W.cancel, style: 'cancel' }, { text: W.autoYes, style: 'destructive', onPress: () => post({ type: 'option', id, value }) }]);
      return;
    }
    post({ type: 'option', id, value });
  };

  const autoApprove = () => {
    if (meta.autoApprove) { post({ type: 'autoApprove' }); return; }
    Alert.alert(W.autoAsk, undefined, [{ text: W.cancel, style: 'cancel' }, { text: W.autoYes, style: 'destructive', onPress: () => post({ type: 'autoApprove' }) }]);
  };

  const photo = async (camera: boolean) => {
    if (camera) {
      const p = await ImagePicker.requestCameraPermissionsAsync();
      if (!p.granted) { return; }
    }
    // An iPhone's own format (HEIC) is asked for as a JPEG: the agents' tools read JPEG and PNG.
    const options: ImagePicker.ImagePickerOptions = { mediaTypes: ['images'], base64: true, quality: 0.85, exif: false, preferredAssetRepresentationMode: ImagePicker.UIImagePickerPreferredAssetRepresentationMode.Compatible };
    const result = camera ? await ImagePicker.launchCameraAsync(options) : await ImagePicker.launchImageLibraryAsync(options);
    const asset = result.canceled ? null : result.assets[0];
    if (!asset || !asset.base64 || !conn) { return; }
    if (asset.base64.length * 0.75 > MAX_PHOTO) { Alert.alert(W.tooBig); return; }
    const name = asset.fileName || `photo-${Date.now()}.jpg`;
    const r = await conn.request({ t: 'upload', chat: chatKey, name, mime: asset.mimeType || 'image/jpeg', data: asset.base64 }, 60000);
    if (r.ok && r.data && typeof r.data.insert === 'string') { setText((now) => (now && !now.endsWith(' ') ? now + ' ' : now) + r.data.insert); }
    else { Alert.alert(W.notSent, r.error && r.error !== 'timeout' ? r.error : undefined); }
  };

  const mode = modeOption(meta);
  const sheets: Record<'settings' | 'mode' | 'attach', Section[]> = {
    settings: settingOptions(meta).map((o) => ({ title: o.name, choices: o.choices.map((c) => ({ label: c.name, checked: c.value === o.current, pick: () => choose(o.id, c.value) })) })),
    mode: [
      ...(mode ? [{ title: mode.name, choices: mode.choices.map((c) => ({ label: c.name, checked: c.value === mode.current, pick: () => choose(mode.id, c.value) })) }] : []),
      { title: 'Faustian', choices: [{ label: say(WORDS, 'autoApproveItem'), hint: say(WORDS, 'autoApproveHint'), checked: !!meta.autoApprove, pick: autoApprove }] },
    ],
    attach: [{ choices: [{ label: W.photoLibrary, pick: () => photo(false) }, { label: W.takePhoto, pick: () => photo(true) }] }],
  };

  return (
    <View ref={root} onLayout={() => root.current?.measureInWindow((_x: number, y: number) => setTop(y))} style={{ flex: 1, backgroundColor: T.bg }}>
    <KeyboardAvoidingView style={{ flex: 1 }} behavior="padding" keyboardVerticalOffset={top}>
      {status !== 'online' ? <Text style={{ color: T.muted, backgroundColor: T.raise, padding: 8, textAlign: 'center' }}>{status === 'connecting' ? W.connecting : W.offline}</Text> : null}
      {ahead(chat) ? <Text style={{ color: T.warn, backgroundColor: T.raise, padding: 8, textAlign: 'center', fontSize: 13 }}>{W.ahead}</Text> : null}
      <FlatList
        inverted
        style={{ flex: 1 }}
        contentContainerStyle={{ paddingHorizontal: 14, paddingVertical: 12, gap: 12 }}
        data={reversed}
        keyExtractor={(it) => it.id}
        keyboardDismissMode="interactive"
        keyboardShouldPersistTaps="handled"
        ListHeaderComponent={<Tail meta={meta} items={items} w={WORDS} />}
        renderItem={({ item }: { item: Item }) => <ItemView item={item} w={WORDS} locale={LOCALE} onDecide={decide} onOpenFile={openFile} />}
        initialNumToRender={20}
        maxToRenderPerBatch={20}
        windowSize={11}
      />
      <View style={{ paddingBottom: keyboard ? 0 : insets.bottom, backgroundColor: T.bg }}>
        <Composer
          meta={meta}
          w={WORDS}
          text={text}
          setText={setText}
          disabled={status !== 'online'}
          onSend={send}
          onStop={() => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); post({ type: 'cancel' }); }}
          onAttach={() => setSheet('attach')}
          onSettings={() => setSheet('settings')}
          onMode={() => setSheet('mode')}
          onUnqueue={(index) => post({ type: 'unqueue', index })}
          onSteer={(index) => post({ type: 'steerQueued', index })}
          onRestart={() => post({ type: 'restart' })}
        />
      </View>
      <Sheet open={!!sheet} onClose={() => setSheet(null)} sections={sheet ? sheets[sheet] : []} title={sheet === 'settings' ? W.settings : sheet === 'mode' ? W.mode : sheet === 'attach' ? W.attach : undefined} />
      <Sheet open={!!waiting && !later.has(waiting.id)} onClose={() => { if (waiting) { setLater(new Set([...later, waiting.id])); } }} title={W.permissionNow}>
        {waiting ? (
          <View style={{ gap: 10 }}>
            <PermissionCard big item={waiting} w={WORDS} onDecide={decide} />
            <Pressable testID="permission-later" accessibilityRole="button" onPress={() => setLater(new Set([...later, waiting.id]))} style={{ alignSelf: 'center', padding: 10 }}>
              <Text style={{ color: T.muted, fontSize: 15 }}>{W.later}</Text>
            </Pressable>
          </View>
        ) : null}
      </Sheet>
    </KeyboardAvoidingView>
    </View>
  );
}
