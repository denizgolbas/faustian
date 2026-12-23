// A chat, followed live, in direction B (02-sohbet.html, chat-dark / chat-light): a bar with Back,
// the agent (its avatar, name, model and computer: a tap opens the model and mode menu, with the
// hand-over to another account) and Stop; the timeline with steps folded; the queued messages and
// the glass composer. A permission question comes up as a sheet. What it sends goes through the
// hub's `post` allowlist (remote/hub.js POSTABLE), as the phone page's chat frame does.
import { useCallback, useEffect, useMemo, useRef, useState, type ComponentRef } from 'react';
import { router, Stack, useLocalSearchParams } from 'expo-router';
import { Alert, FlatList, Keyboard, KeyboardAvoidingView, Platform, Pressable, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import * as ImagePicker from 'expo-image-picker';
import { Avatar, Button, GlassButton, Icon, Txt, usePalette } from '../../b';
import { confirmOwner } from '../../b/faceid';
import { currentPrefs } from '../../b/prefs';
import { B } from '../../b/words';
import { Composer } from '../../chat/Composer';
import { handoverTargets, transcriptOf } from '../../chat/handover';
import { ahead, apply, EMPTY, isAutomatic, itemsOf, modeOption, running, settingOptions, TOOL_NAMES, waitingPermission, wordsFor, type Chat as ChatState, type Item } from '../../chat/model';
import { rowsOf, type Row } from '../../chat/rows';
import { Sheet, type Section } from '../../chat/Sheet';
import { CommandBlock, optionWord, questionOf, RowView, Tail } from '../../chat/Timeline';
import { CW, fill } from '../../chat/text';
import { LOCALE, W } from '../../i18n';
import { accountName, accountsFrom, type Account } from '../../jobs/model';
import { useLink } from '../../state';

const WORDS = wordsFor(/^tr\b/i.test(LOCALE) ? 'tr' : 'en');
/** The page's limit for a photo sent to a chat (media/remote/app.js). */
const MAX_PHOTO = 20 * 1024 * 1024;

type SheetName = null | 'menu' | 'attach' | 'handover';

export default function Chat() {
  const { key, title } = useLocalSearchParams<{ key: string; title?: string }>();
  const chatKey = String(key);
  const link = useLink();
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const [chat, setChat] = useState<ChatState | null>(null);
  const [text, setText] = useState('');
  const [sheet, setSheet] = useState<SheetName>(null);
  const [accounts, setAccounts] = useState<Account[]>([]);
  /** Permission questions put off with Later: their sheet stays closed (the card in the timeline still answers). */
  const [later, setLater] = useState<Set<string>>(() => new Set());
  const [sending, setSending] = useState(false);
  /** The keyboard is up: it covers the home bar, so the composer leaves no room for it. */
  const [keyboard, setKeyboard] = useState(false);
  /** Where the screen starts: the keyboard's height is counted from there. */
  const root = useRef<ComponentRef<typeof View>>(null);
  const [top, setTop] = useState(0);
  useEffect(() => {
    const up = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillShow' : 'keyboardDidShow', () => setKeyboard(true));
    const down = Keyboard.addListener(Platform.OS === 'ios' ? 'keyboardWillHide' : 'keyboardDidHide', () => setKeyboard(false));
    return () => { up.remove(); down.remove(); };
  }, []);
  const summary = link.chats.find((c) => c.key === chatKey);
  const { connection: conn, status, onUpdate, follow } = link;
  const meta = chat?.meta || null;

  // Followed through the app's count of followers, so Şimdi's card for the same chat keeps its updates.
  useEffect(() => {
    if (!conn || status !== 'online') { return; }
    const stop = onUpdate(chatKey, (msg) => setChat((prev) => apply(prev || EMPTY, msg)));
    const release = follow(chatKey);
    return () => { stop(); release(); };
  }, [chatKey, conn, status, onUpdate, follow]);

  /** Sends a chat action through the hub; says so when it did not go. */
  const post = useCallback(async (msg: Record<string, unknown>, to = chatKey) => {
    if (!conn) { Alert.alert(W.notSent); return false; }
    const r = await conn.request({ t: 'post', chat: to, msg }, 15000);
    if (!r.ok) { Alert.alert(W.notSent, r.error && r.error !== 'timeout' ? r.error : undefined); }
    return r.ok;
  }, [conn, chatKey]);

  // The accounts, for the hand-over: read when the menu opens.
  useEffect(() => {
    if (sheet !== 'menu' || !conn || status !== 'online') { return; }
    let gone = false;
    conn.request({ t: 'accounts' }, 15000).then((r) => { if (!gone && r.ok) { setAccounts(accountsFrom(r.data)); } });
    return () => { gone = true; };
  }, [sheet, conn, status]);

  const items = useMemo(() => (chat ? itemsOf(chat) : []), [chat]);
  // Newest at the bottom: the list is drawn upside down, so it stays at the end as items come.
  const rows = useMemo(() => rowsOf(items, meta).reverse(), [items, meta]);
  const waiting = chat ? waitingPermission(chat) : null;
  const stack = <Stack.Screen options={{ headerShown: false }} />;

  if (!chat || !meta) {
    return (
      <View style={{ flex: 1, backgroundColor: p.bg, paddingTop: insets.top }}>
        {stack}
        <View style={{ flexDirection: 'row', paddingHorizontal: 16, height: 56, alignItems: 'center' }}>
          <GlassButton icon="chev-l" label={CW.back} onPress={() => (router.canGoBack() ? router.back() : router.replace('/'))} />
        </View>
        <Txt v="sub" style={{ textAlign: 'center', marginTop: 40 }}>{status === 'online' ? W.loading : W.connecting}</Txt>
      </View>
    );
  }

  /** An answer to a permission: Always asks for Face ID, Allow too when Ayarlar asks for it on every permission (as the permission sheet does). */
  const decide = async (item: string, option: string) => {
    const asked = items.find((i) => i.id === item);
    const kind = (Array.isArray(asked?.options) ? asked.options : []).find((o: { id: string; kind?: string }) => o.id === option)?.kind;
    const reason = kind === 'allow_always' ? B.perm.faceIdAlways : kind === 'allow_once' && currentPrefs().lockEach ? B.perm.faceIdAllow : null;
    if (reason && !(await confirmOwner(reason))) { return; }
    post({ type: 'decide', item, option });
  };
  const openFile = (path: string) => router.push({ pathname: '/file', params: { chat: chatKey, path } });
  const isRunning = running(meta);
  const stop = () => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); post({ type: 'cancel' }); };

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
      const perm = await ImagePicker.requestCameraPermissionsAsync();
      if (!perm.granted) { return; }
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

  /** A new chat with the other account, in the same folder, from this chat's transcript; it opens in place of this one. */
  const handOver = (to: Account) => {
    const target = accountName(to);
    Alert.alert(fill(CW.handOverAsk, target), CW.handOverHint, [
      { text: W.cancel, style: 'cancel' },
      {
        text: CW.handOverYes,
        onPress: async () => {
          const folder = meta.cwd || summary?.cwd;
          if (!conn || !folder) { Alert.alert(W.notSent); return; }
          const r = await conn.request({ t: 'start', account: to.id, folder }, 30000);
          if (!r.ok || !r.data || typeof r.data.key !== 'string') { Alert.alert(W.notSent, r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : undefined); return; }
          const from = `${TOOL_NAMES[meta.account.tool] || meta.account.tool} · ${meta.account.label}`;
          await post({ type: 'send', text: fill(CW.handOverPrompt, from, transcriptOf(items)) }, r.data.key);
          Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success);
          router.replace({ pathname: '/chat/[key]', params: { key: r.data.key } });
        },
      },
    ]);
  };

  const settings = settingOptions(meta);
  const model = settings.find((o) => o.category === 'model') || settings[0];
  const mode = modeOption(meta);
  const targets = handoverTargets(accounts, meta.account.id);
  const menu: Section[] = [
    ...settings.map((o) => ({ title: o.category === 'model' ? CW.model : o.category === 'thought_level' ? CW.effort : o.name, choices: o.choices.map((c) => ({ label: c.name, checked: c.value === o.current, pick: () => choose(o.id, c.value) })) })),
    { title: CW.mode, choices: [
      ...(mode ? mode.choices.map((c) => ({ label: c.name, checked: c.value === mode.current, pick: () => choose(mode.id, c.value) })) : []),
      { label: CW.autoApprove, hint: CW.autoApproveHint, checked: !!meta.autoApprove, pick: autoApprove },
    ] },
    { choices: [
      { label: CW.files, pick: () => router.push({ pathname: '/previews/[key]', params: { key: chatKey } }) },
      { label: CW.handOver, hint: targets.length ? CW.handOverHint : CW.handOverNone, pick: () => { if (targets.length) { setTimeout(() => setSheet('handover'), 350); } } },
      ...(meta.restartable ? [{ label: CW.startAgain, pick: () => post({ type: 'restart' }) }] : []),
    ] },
  ];
  const sheets: Record<'menu' | 'attach' | 'handover', Section[]> = {
    menu,
    attach: [{ choices: [{ label: CW.photo, pick: () => photo(false) }, { label: CW.camera, pick: () => photo(true) }] }],
    handover: [{ title: CW.handOver, choices: targets.map((a) => ({ label: accountName(a), hint: a.group || undefined, pick: () => handOver(a) })) }],
  };
  const computer = link.current?.name || '';
  const where = [model ? model.currentName || model.current : meta.account.label, computer].filter(Boolean).join(' · ');
  const name = meta.nickname || summary?.nickname || title || '';
  const permOpen = !!waiting && !later.has(waiting.id);

  return (
    <View ref={root} onLayout={() => root.current?.measureInWindow((_x: number, y: number) => setTop(y))} style={{ flex: 1, backgroundColor: p.bg, paddingTop: insets.top }}>
      {stack}
      <KeyboardAvoidingView style={{ flex: 1 }} behavior="padding" keyboardVerticalOffset={top}>
        <View style={{ height: 56, flexDirection: 'row', alignItems: 'center', gap: 10, paddingHorizontal: 16 }}>
          <GlassButton testID="chat-back" icon="chev-l" label={CW.back} onPress={() => (router.canGoBack() ? router.back() : router.replace('/'))} />
          <Pressable testID="chat-menu" accessibilityRole="button" accessibilityLabel={`${name}, ${where}. ${CW.menu}`} onPress={() => setSheet('menu')} style={{ flex: 1, flexDirection: 'row', justifyContent: 'center', alignItems: 'center', gap: 10, minWidth: 0 }}>
            <Avatar name={name} color={meta.account.color || summary?.color} tool={meta.account.tool} size="s" />
            <View style={{ flexShrink: 1 }}>
              <Txt v="hl" numberOfLines={1} style={{ lineHeight: 21 }}>{name}</Txt>
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 3 }}>
                <Text style={{ color: p.tx2, fontSize: 13, lineHeight: 18 }} numberOfLines={1}>{where}</Text>
                <Icon name="chev-d" size={12} color={p.tx2} />
              </View>
            </View>
          </Pressable>
          {isRunning
            ? <GlassButton testID="chat-stop" icon="stop" label={CW.stop} onPress={stop} />
            : <GlassButton testID="chat-more" icon="more" label={CW.menu} onPress={() => setSheet('menu')} />}
        </View>
        {status !== 'online' ? <Text style={{ color: p.tx2, backgroundColor: p.s1, padding: 8, textAlign: 'center' }}>{status === 'connecting' ? W.connecting : W.offline}</Text> : null}
        {ahead(chat) ? <Text style={{ color: p.wait, backgroundColor: p.s1, padding: 8, textAlign: 'center', fontSize: 13 }}>{W.ahead}</Text> : null}
        <FlatList
          inverted
          style={{ flex: 1 }}
          contentContainerStyle={{ paddingHorizontal: 20, paddingVertical: 16, gap: 18 }}
          data={rows}
          keyExtractor={(r) => r.id}
          keyboardDismissMode="interactive"
          keyboardShouldPersistTaps="handled"
          ListHeaderComponent={<Tail meta={meta} items={items} w={WORDS} />}
          renderItem={({ item }: { item: Row }) => <RowView row={item} w={WORDS} locale={LOCALE} onDecide={decide} onOpenFile={openFile} />}
          initialNumToRender={20}
          maxToRenderPerBatch={20}
          windowSize={11}
        />
        <View style={{ paddingBottom: keyboard ? 8 : Math.max(insets.bottom, 12) }}>
          <Composer
            meta={meta}
            w={WORDS}
            text={text}
            setText={setText}
            disabled={status !== 'online'}
            onSend={send}
            onAttach={() => setSheet('attach')}
            onUnqueue={(index) => post({ type: 'unqueue', index })}
            onSteer={(index) => post({ type: 'steerQueued', index })}
          />
        </View>
        <Sheet testID="chat-sheet" open={sheet === 'menu' || sheet === 'attach' || sheet === 'handover'} onClose={() => setSheet(null)} sections={sheet ? sheets[sheet] : []} />
        <Sheet open={permOpen} onClose={() => { if (waiting) { setLater(new Set([...later, waiting.id])); } }}>
          {waiting ? <PermissionSheetBody item={waiting} name={name} color={meta.account.color} tool={meta.account.tool} where={[meta.project || summary?.project, computer, `${TOOL_NAMES[meta.account.tool] || meta.account.tool} ${meta.account.label}`].filter(Boolean).join(' · ')} onDecide={decide} onLater={() => setLater(new Set([...later, waiting.id]))} /> : null}
        </Sheet>
      </KeyboardAvoidingView>
    </View>
  );
}

/** The permission question as a sheet (01-simdi.html, perm): who asks, the question, the command, Allow, Always and Deny. */
function PermissionSheetBody({ item, name, color, tool, where, onDecide, onLater }: { item: Item; name: string; color?: string | null; tool: string; where: string; onDecide(item: string, option: string): void; onLater(): void }) {
  const p = usePalette();
  const options: { id: string; label: string; kind: string }[] = Array.isArray(item.options) ? item.options : [];
  const { question, command } = questionOf(item);
  const allow = options.find((o) => o.kind === 'allow_once');
  const always = options.find((o) => o.kind === 'allow_always');
  const deny = options.find((o) => o.kind === 'reject_once');
  const rest = options.filter((o) => o !== allow && o !== always && o !== deny);
  const decide = (o: { id: string }) => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); onDecide(item.id, o.id); };
  return (
    <View style={{ paddingBottom: 8 }}>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 14 }}>
        <Avatar name={name} color={color} tool={tool} size="l" ring={p.s2} />
        <View style={{ flex: 1 }}>
          <Txt v="hl">{name}</Txt>
          <Txt v="sub" numberOfLines={2}>{where}</Txt>
        </View>
        <Pressable testID="permission-later" accessibilityRole="button" accessibilityLabel={CW.later} onPress={onLater} hitSlop={8} style={{ width: 36, height: 36, borderRadius: 18, backgroundColor: p.s3, alignItems: 'center', justifyContent: 'center' }}>
          <Icon name="x" size={20} color={p.tx} />
        </Pressable>
      </View>
      <Txt v="t1" style={{ marginTop: 24 }}>{question}</Txt>
      {command ? <View style={{ marginTop: 16 }}><CommandBlock command={command} lines={4} /></View> : null}
      <View style={{ gap: 10, marginTop: 24 }}>
        {allow ? <Button testID={`sheet-option-${allow.id}`} title={optionWord(allow)} kind="primary" size="wide" onPress={() => decide(allow)} /> : null}
        <View style={{ flexDirection: 'row', gap: 10 }}>
          {always ? <Button testID={`sheet-option-${always.id}`} title={optionWord(always)} kind="plain" icon="faceid" onPress={() => decide(always)} style={{ flex: 1 }} /> : null}
          {deny ? <Button testID={`sheet-option-${deny.id}`} title={optionWord(deny)} kind="danger" onPress={() => decide(deny)} style={{ flex: 1 }} /> : null}
        </View>
        {rest.map((o) => <Button key={o.id} testID={`sheet-option-${o.id}`} title={o.label} kind={/reject/.test(o.kind) ? 'danger' : 'plain'} onPress={() => decide(o)} />)}
      </View>
    </View>
  );
}
