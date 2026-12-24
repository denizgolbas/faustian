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
import { Avatar, Banner, Button, Card, GlassButton, Icon, Kind, Txt, usePalette } from '../../b';
import { ek } from '../../b/ek';
import { confirmOwner } from '../../b/faceid';
import { currentPrefs } from '../../b/prefs';
import { B } from '../../b/words';
import { Composer } from '../../chat/Composer';
import { outbox, POST_TIMEOUT, useOutbox, type Waiting } from '../../chat/outbox';
import { handoverTargets, transcriptOf } from '../../chat/handover';
import { addEarlier, ahead, apply, earlierRequest, EMPTY, isAutomatic, itemsOf, modeOption, running, settingOptions, TOOL_NAMES, waitingPermission, wordsFor, type Chat as ChatState, type Item } from '../../chat/model';
import { cached, cacheKey, keep } from '../../chat/cache';
import { rowsOf, type Row } from '../../chat/rows';
import { Sheet, type Section } from '../../chat/Sheet';
import { CommandBlock, EarlierRow, optionWord, questionOf, RowView, Tail } from '../../chat/Timeline';
import { CW, fill } from '../../chat/text';
import { LOCALE, W } from '../../i18n';
import { accountName, accountsFrom, type Account } from '../../jobs/model';
import { usageLine } from '../../jobs/words';
import { ago } from '../../now/model';
import { useLastSeen } from '../../now/hooks';
import { useLink } from '../../state';
import { newCid } from '../../link/connection';
import { canMark, isImportant, isStarred, setMark, type Mark } from '../../now/follow';
import { F } from '../../now/followWords';

const WORDS = wordsFor(/^tr\b/i.test(LOCALE) ? 'tr' : 'en');
/** The page's limit for a photo sent to a chat (media/remote/app.js). */
const MAX_PHOTO = 20 * 1024 * 1024;

type SheetName = null | 'menu' | 'attach' | 'handover';

/** Sets or clears one of the owner's marks of the chat on the computer (now/follow.ts). */
async function markChat(conn: Parameters<typeof setMark>[0], chat: string, flag: Mark, on: boolean) {
  const r = await setMark(conn, chat, flag, on);
  if (r.ok) { Haptics.selectionAsync(); } else { Alert.alert(F.notSet, r.error && r.error !== 'timeout' ? r.error : undefined); }
}

export default function Chat() {
  const { key, title } = useLocalSearchParams<{ key: string; title?: string }>();
  const chatKey = String(key);
  const link = useLink();
  const p = usePalette();
  const insets = useSafeAreaInsets();
  // A chat opened before is shown as it was at once (chat/cache.ts); what the computer sends goes on top.
  const kept = cacheKey(link.current?.fp || '', chatKey);
  const [chat, setChat] = useState<ChatState | null>(() => cached(kept));
  useEffect(() => { if (chat) { keep(kept, chat); } }, [kept, chat]);
  /** A page of earlier items is on its way. */
  const [loadingEarlier, setLoadingEarlier] = useState(false);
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
  /** Messages written while the computer was out of reach: they go once it is back (OutboxSender). */
  const waitingOut = useOutbox({ chat: chatKey });
  const seen = useLastSeen();
  const { connection: conn, status, onUpdate, follow } = link;
  const meta = chat?.meta || null;

  // Followed through the app's count of followers, so Şimdi's card for the same chat keeps its updates.
  useEffect(() => {
    if (!conn || status !== 'online') { return; }
    const stop = onUpdate(chatKey, (msg) => setChat((prev) => apply(prev || EMPTY, msg)));
    const release = follow(chatKey);
    return () => { stop(); release(); };
  }, [chatKey, conn, status, onUpdate, follow]);

  /**
   * The list was scrolled up to the earliest item here: the page before it, from a computer that
   * sends a long chat as its end only. One page at a time; after one that did not come, a pause.
   */
  const asking = useRef(0);
  const loadEarlier = useCallback(async () => {
    const ask = chat && conn && conn.features.includes('earlier') ? earlierRequest(chat, chatKey) : null;
    if (!ask || !conn || asking.current > Date.now()) { return; }
    asking.current = Date.now() + 60000;
    setLoadingEarlier(true);
    const r = await conn.request(ask, 30000);
    asking.current = r.ok ? 0 : Date.now() + 3000;
    setLoadingEarlier(false);
    if (r.ok) { setChat((prev) => (prev ? addEarlier(prev, r.data) : prev)); }
  }, [chat, conn, chatKey]);

  /** Sends a chat action through the hub; says so when it did not go. */
  const post = useCallback(async (msg: Record<string, unknown>, to = chatKey) => {
    if (!conn) { Alert.alert(W.notSent); return false; }
    // Done once, and sent again over the next connection when this one is lost before the answer.
    const r = await conn.requestOnce({ t: 'post', chat: to, msg }, POST_TIMEOUT);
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
  /** An answer to a permission: Always asks for Face ID, Allow too when Ayarlar asks for it on every permission (as the permission sheet does). */
  const decide = async (item: string, option: string) => {
    const asked = items.find((i) => i.id === item);
    const kind = (Array.isArray(asked?.options) ? asked.options : []).find((o: { id: string; kind?: string }) => o.id === option)?.kind;
    const reason = kind === 'allow_always' ? B.perm.faceIdAlways : kind === 'allow_once' && currentPrefs().lockEach ? B.perm.faceIdAllow : null;
    if (reason && !(await confirmOwner(reason))) { return; }
    post({ type: 'decide', item, option });
  };
  const openFile = (path: string) => router.push({ pathname: '/file', params: { chat: chatKey, path } });
  // The rows get callbacks that stay the same, so a row is drawn again only when it changed
  // (Timeline.tsx RowView); they call the latest answers.
  const latest = useRef({ decide, openFile });
  useEffect(() => { latest.current = { decide, openFile }; });
  const onDecide = useCallback((item: string, option: string) => { latest.current.decide(item, option); }, []);
  const onOpenFile = useCallback((path: string) => { latest.current.openFile(path); }, []);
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

  const isRunning = running(meta);
  const stop = () => { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium); post({ type: 'cancel' }); };

  const send = async () => {
    const body = text.trim();
    if (!body || sending) { return; }
    if (status !== 'online') {
      if (!link.current) { return; }
      const listed = link.chats.find((c) => c.key === chatKey);
      outbox.add(link.current.fp, chatKey, body, typeof listed?.sessionId === 'string' ? listed.sessionId : '');
      setText('');
      Haptics.selectionAsync();
      return;
    }
    if (!conn || !link.current) { Alert.alert(W.notSent); return; }
    setSending(true);
    // With an id of its own: when the connection goes before the answer comes, the message waits in
    // the outbox under the same id, and the computer takes it once whether it got it the first time or not.
    const cid = newCid();
    const r = await conn.request({ t: 'post', cid, chat: chatKey, msg: { type: 'send', text: body } }, POST_TIMEOUT);
    setSending(false);
    // Only a computer that takes a message once for its id (`resume`, hub.js ONCE) is sent it again;
    // with an older one the message stays in the box, for the user to send again or not.
    if (!r.ok && (r.error === 'offline' || r.error === 'timeout') && conn.features.includes('resume')) {
      const listed = link.chats.find((c) => c.key === chatKey);
      outbox.add(link.current.fp, chatKey, body, typeof listed?.sessionId === 'string' ? listed.sessionId : '', cid, Date.now());
    } else if (!r.ok) { Alert.alert(W.notSent, r.error && r.error !== 'timeout' ? r.error : undefined); return; }
    setText('');
    Haptics.selectionAsync();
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

  /** The owner's marks (now/follow.ts): followed and important, kept by the computer. */
  const marked = { starred: isStarred(summary), important: isImportant(summary) };
  const marks = canMark(status === 'online' ? conn : null) ? [
    { label: marked.starred ? F.unfollow : F.follow, testID: 'chat-follow', checked: marked.starred, pick: () => markChat(conn, chatKey, 'starred', !marked.starred) },
    { label: F.markImportant, testID: 'chat-important', checked: marked.important, pick: () => markChat(conn, chatKey, 'important', !marked.important) },
  ] : [];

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
      { label: CW.files, testID: 'chat-files', pick: () => router.push({ pathname: '/previews/[key]', params: { key: chatKey } }) },
      { label: CW.handOver, hint: targets.length ? CW.handOverHint : CW.handOverNone, pick: () => { if (targets.length) { setTimeout(() => setSheet('handover'), 350); } } },
      ...(meta.restartable ? [{ label: CW.startAgain, pick: () => post({ type: 'restart' }) }] : []),
    ] },
    ...(marks.length ? [{ choices: marks }] : []),
  ];
  const sheets: Record<'menu' | 'attach' | 'handover', Section[]> = {
    menu,
    attach: [{ choices: [{ label: CW.photo, pick: () => photo(false) }, { label: CW.camera, pick: () => photo(true) }] }],
    handover: [{ title: CW.handOver, choices: targets.map((a) => ({ label: accountName(a), hint: [a.group, usageLine(a.usage)].filter(Boolean).join(' · '), pick: () => handOver(a) })) }],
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
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 5 }}>
                <Txt v="hl" numberOfLines={1} style={{ lineHeight: 21, flexShrink: 1 }}>{name}</Txt>
                {marked.important ? <Icon name="flag-on" size={14} color={p.err} /> : null}
                {marked.starred ? <Icon name="star-on" size={14} color={p.emberTx} /> : null}
              </View>
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 3 }}>
                <Text style={{ color: p.tx2, fontSize: 13, lineHeight: 18 }} numberOfLines={1}>{where}</Text>
                <Icon name="chev-d" size={12} color={p.tx2} />
              </View>
            </View>
          </Pressable>
          {isRunning
            ? <View style={status !== 'online' && { opacity: 0.4 }} pointerEvents={status === 'online' ? 'auto' : 'none'}><GlassButton testID="chat-stop" icon="stop" label={CW.stop} onPress={stop} /></View>
            : <GlassButton testID="chat-more" icon="more" label={CW.menu} onPress={() => setSheet('menu')} />}
        </View>
        {status !== 'online' ? (
          <View style={{ paddingHorizontal: 20, paddingTop: 4, paddingBottom: 6 }}>
            {status === 'connecting'
              ? <Banner icon="cloudoff" title={fill(B.now.connecting, ek(computer, 'dat'))} />
              : <Banner testID="chat-offline" icon="cloudoff" title={fill(B.now.offlineTitle, ek(computer, 'dat'))} text={seen ? fill(B.now.offlineSince, ago(seen, B.since)) : B.now.offlineNow} onPress={link.retry} />}
          </View>
        ) : null}
        {ahead(chat) ? <Text style={{ color: p.wait, backgroundColor: p.s1, padding: 8, textAlign: 'center', fontSize: 13 }}>{W.ahead}</Text> : null}
        <FlatList
          inverted
          style={{ flex: 1 }}
          // A short chat starts at the top, as drawn (the list is upside down: its end is the top).
          contentContainerStyle={{ flexGrow: 1, justifyContent: 'flex-end', paddingHorizontal: 20, paddingVertical: 16, gap: 18 }}
          data={rows}
          keyExtractor={(r) => r.id}
          keyboardDismissMode="interactive"
          keyboardShouldPersistTaps="handled"
          ListHeaderComponent={(
            <View style={{ gap: 18 }}>
              {meta.state === 'error' ? <Crashed name={name} onRestart={() => post({ type: 'restart' })} onSee={() => { const last = items.slice().reverse().find((i) => i.kind === 'notice' && i.text); Alert.alert(fill(B.now.crashedTitle, name), last ? String(last.text) : undefined); }} /> : null}
              {/* Out of reach, what the agent does now is not known: no live line (07-durumlar.html, offline). */}
              {status === 'online' ? <Tail meta={meta} items={items} w={WORDS} /> : null}
              {waitingOut.map((m) => <WaitingOut key={m.id} message={m} />)}
            </View>
          )}
          renderItem={({ item }: { item: Row }) => <RowView row={item} w={WORDS} locale={LOCALE} onDecide={onDecide} onOpenFile={onOpenFile} />}
          // Upside down, the list's end is its top: the earliest items, and the page before them.
          onEndReached={loadEarlier}
          onEndReachedThreshold={1.5}
          ListFooterComponent={loadingEarlier ? <EarlierRow w={WORDS} /> : undefined}
          initialNumToRender={20}
          maxToRenderPerBatch={20}
          windowSize={11}
        />
        {/* A stopped agent takes no messages: Start again is in its card (07-durumlar.html, crashed). */}
        {meta.state === 'error' ? <View style={{ height: Math.max(insets.bottom, 12) }} /> : (
        <View style={{ paddingBottom: keyboard ? 8 : Math.max(insets.bottom, 12) }}>
          <Composer
            meta={meta}
            w={WORDS}
            text={text}
            setText={setText}
            disabled={!link.current}
            offline={status !== 'online'}
            onSend={send}
            onAttach={() => setSheet('attach')}
            onUnqueue={(index) => post({ type: 'unqueue', index })}
            onSteer={(index) => post({ type: 'steerQueued', index })}
          />
        </View>
        )}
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

/** An agent stopped by an error (07-durumlar.html, crashed): what happened, Start again, and what it said. */
function Crashed({ name, onRestart, onSee }: { name: string; onRestart(): void; onSee(): void }) {
  const p = usePalette();
  return (
    <Card tone="err" testID="chat-crashed">
      <Kind icon="warn" text={B.now.kindStopped} tone="err" />
      <Txt v="t2" style={{ marginTop: 10 }}>{fill(B.now.crashedTitle, name)}</Txt>
      <Txt v="co" color={p.tx2} style={{ marginTop: 8 }}>{B.now.crashedText}</Txt>
      <Button testID="chat-restart" kind="primary" size="wide" icon="retry" title={B.now.restart} style={{ marginTop: 20 }} onPress={onRestart} />
      <Button kind="ghost" size="wide" title={B.now.seeWhat} style={{ marginTop: 4, height: 44 }} onPress={onSee} />
    </Card>
  );
}

/** A message written while out of reach (07-durumlar.html, offline): the bubble, and that it waits; a tap takes it back. */
function WaitingOut({ message }: { message: Waiting }) {
  const p = usePalette();
  // One that may have gone already (outbox.ts `stale`): sent again only when the user says so.
  const takeBack = () => (message.stale
    ? Alert.alert(CW.maybeSent, message.text, [{ text: W.cancel, style: 'cancel' }, { text: CW.sendAgain, onPress: () => outbox.resend(message.id) }, { text: CW.unqueue, style: 'destructive', onPress: () => outbox.remove(message.id) }])
    : Alert.alert(CW.unqueue, message.text, [{ text: W.cancel, style: 'cancel' }, { text: CW.unqueue, style: 'destructive', onPress: () => outbox.remove(message.id) }]));
  return (
    <Pressable testID="chat-waiting-out" accessibilityRole="button" accessibilityHint={CW.unqueue} onPress={takeBack} style={{ alignItems: 'flex-end', gap: 8 }}>
      <View style={{ maxWidth: '82%', backgroundColor: p.dark ? p.s3 : '#e9e7e2', borderTopLeftRadius: 24, borderTopRightRadius: 24, borderBottomRightRadius: 8, borderBottomLeftRadius: 24, paddingHorizontal: 16, paddingVertical: 12 }}>
        <Text style={{ color: p.tx, fontSize: 17, lineHeight: 24, letterSpacing: -0.17 }}>{message.text}</Text>
      </View>
      <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
        <Icon name="clock" size={16} color={p.tx2} />
        <Text style={{ color: p.tx2, fontSize: 14 }}>{message.stale ? CW.maybeSent : CW.waitsOffline}</Text>
      </View>
    </Pressable>
  );
}
