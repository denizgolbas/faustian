// A new agent in direction B (02-sohbet.html, new): a sheet over the screen. What it should do comes
// first, in big words, with photos to send along; then four choices, each filled with the last one
// used: the account (with how full it is), the project, the computer, the permissions. Start opens
// the chat with the task sent. The same calls as the phone page's New agent (`accounts`, `folders`,
// `start`: extension/remote/client.js), then `upload` and `send` to the new chat.
import { useCallback, useEffect, useState } from 'react';
import { router } from 'expo-router';
import { Alert, KeyboardAvoidingView, Platform, Pressable, ScrollView, Text, TextInput, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as ImagePicker from 'expo-image-picker';
import { accountColor, Bar, Button, Dot, Group, Icon, Row, Tile, ToolLogo, Txt, usePalette } from '../b';
import { Sheet, type Section } from '../chat/Sheet';
import { CW, fill } from '../chat/text';
import { foldersOf, type FolderList } from '../files/model';
import { W } from '../i18n';
import { accountName, accountsFrom, freeOrder, isFull, readingsOf, type Account } from '../jobs/model';
import { balanceLine, meterName, pct, usageLine } from '../jobs/words';
import { useLink } from '../state';

/** The page's limit for a photo sent to a chat (media/remote/app.js). */
const MAX_PHOTO = 20 * 1024 * 1024;
const base = (p: string) => String(p || '').split(/[\\/]/).filter(Boolean).pop() || p;

type Picker = null | 'account' | 'project' | 'computer' | 'perm' | 'photo';
interface Photo { name: string; mime: string; data: string }

export default function NewAgent() {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const link = useLink();
  const { connection, status, chats, computers, current } = link;
  const [task, setTask] = useState('');
  const [accounts, setAccounts] = useState<Account[] | null>(null);
  const [account, setAccount] = useState<Account | null>(null);
  const [folder, setFolder] = useState<{ name: string; path: string } | null>(null);
  const [browse, setBrowse] = useState<FolderList | null>(null);
  const [own, setOwn] = useState(false);
  const [photos, setPhotos] = useState<Photo[]>([]);
  const [picker, setPicker] = useState<Picker>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState('');

  // The latest chat on this computer: its account and folder are the ones filled in.
  const latest = chats.slice().sort((a, b) => (Number(b.lastActivity) || 0) - (Number(a.lastActivity) || 0))[0] || null;

  useEffect(() => {
    if (!connection || status !== 'online') { return; }
    let gone = false;
    connection.request({ t: 'accounts' }, 15000).then((r) => {
      if (gone) { return; }
      if (!r.ok) { setFailed(r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline); return; }
      const list = accountsFrom(r.data);
      setAccounts(list);
      setFailed('');
      setAccount((had) => {
        if (had && list.some((a) => a.id === had.id)) { return list.find((a) => a.id === had.id)!; }
        const last = latest ? list.find((a) => a.toolName === latest.toolName && a.label === latest.accountLabel && a.signedIn && !isFull(a)) : null;
        return last || freeOrder(list)[0] || list[0] || null;
      });
    });
    connection.request({ t: 'folders', path: null }, 15000).then((r) => {
      const list = !gone && r.ok ? foldersOf(r.data) : null;
      if (!list) { return; }
      setBrowse(list);
      setFolder((had) => {
        if (had) { return had; }
        const fromChat = latest && latest.cwd ? list.projects.find((x) => x.path === latest.cwd) || { name: base(String(latest.cwd)), path: String(latest.cwd) } : null;
        return fromChat || list.projects[0] || null;
      });
    });
    return () => { gone = true; };
    // The latest chat is read once per connection: a chat that changes later does not move the choices.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [connection, status]);

  const openFolder = useCallback(async (at: string | null) => {
    if (!connection) { return; }
    const r = await connection.request({ t: 'folders', path: at }, 15000);
    const list = r.ok ? foldersOf(r.data) : null;
    if (list) { setBrowse(list); } else { Alert.alert(CW.pickProject, r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline); }
  }, [connection]);

  const addPhoto = async (camera: boolean) => {
    if (camera) { const perm = await ImagePicker.requestCameraPermissionsAsync(); if (!perm.granted) { return; } }
    const options: ImagePicker.ImagePickerOptions = { mediaTypes: ['images'], base64: true, quality: 0.85, exif: false, preferredAssetRepresentationMode: ImagePicker.UIImagePickerPreferredAssetRepresentationMode.Compatible };
    const result = camera ? await ImagePicker.launchCameraAsync(options) : await ImagePicker.launchImageLibraryAsync(options);
    const asset = result.canceled ? null : result.assets[0];
    if (!asset || !asset.base64) { return; }
    if (asset.base64.length * 0.75 > MAX_PHOTO) { Alert.alert(W.tooBig); return; }
    setPhotos((now) => [...now, { name: asset.fileName || `photo-${Date.now()}.jpg`, mime: asset.mimeType || 'image/jpeg', data: asset.base64! }]);
  };

  const pickOwn = (yes: boolean) => {
    if (!yes) { setOwn(false); return; }
    Alert.alert(W.autoAsk, undefined, [{ text: W.cancel, style: 'cancel' }, { text: W.autoYes, style: 'destructive', onPress: () => setOwn(true) }]);
  };

  const start = async () => {
    if (!connection || !account || !folder || busy) { return; }
    setBusy(true);
    const r = await connection.request({ t: 'start', account: account.id, folder: folder.path }, 30000);
    if (!r.ok || !r.data || typeof r.data.key !== 'string') {
      setBusy(false);
      Alert.alert(CW.newAgent, r.error && r.error !== 'timeout' && r.error !== 'offline' ? r.error : W.offline);
      return;
    }
    const key: string = r.data.key;
    const post = (msg: Record<string, unknown>) => connection.request({ t: 'post', chat: key, msg }, 15000);
    if (own) { await post({ type: 'autoApprove' }); }
    let text = task.trim();
    for (const ph of photos) {
      const up = await connection.request({ t: 'upload', chat: key, name: ph.name, mime: ph.mime, data: ph.data }, 60000);
      if (up.ok && up.data && typeof up.data.insert === 'string') { text = `${text}${text && !text.endsWith(' ') ? ' ' : ''}${up.data.insert}`; }
    }
    if (text.trim()) {
      const sent = await post({ type: 'send', text: text.trim() });
      if (!sent.ok) { Alert.alert(CW.newAgent, CW.startedNoText); }
    }
    setBusy(false);
    // The chat takes the place of this sheet: Back from it leads to where the sheet was opened.
    router.replace({ pathname: '/chat/[key]', params: { key } });
  };

  const close = () => (router.canGoBack() ? router.back() : router.replace('/'));
  const ready = !!account && !!folder && status === 'online' && !busy;

  const sections: Record<'account' | 'computer' | 'perm' | 'photo', Section[]> = {
    account: [{ title: CW.pickAccount, choices: (accounts || []).map((a) => ({
      label: accountName(a),
      hint: [a.group, !a.signedIn ? CW.notSignedIn : isFull(a) ? CW.full : '', a.noCredit ? balanceLine(a) : usageLine(a.usage)].filter(Boolean).join(' · '),
      checked: account?.id === a.id,
      pick: () => setAccount(a),
    })) }],
    computer: [{ title: CW.pickComputer, choices: computers.map((c) => ({ label: c.name, checked: c.fp === current?.fp, pick: () => { if (c.fp !== current?.fp) { setAccounts(null); setAccount(null); setFolder(null); link.select(c.fp); } } })) }],
    perm: [{ title: CW.permissions, choices: [
      { label: CW.askEachStep, hint: CW.askEachStepHint, checked: !own, pick: () => pickOwn(false) },
      { label: CW.onItsOwn, hint: CW.onItsOwnHint, checked: own, pick: () => pickOwn(true) },
    ] }],
    photo: [{ choices: [{ label: CW.photo, pick: () => addPhoto(false) }, { label: CW.camera, pick: () => addPhoto(true) }] }],
  };

  return (
    <KeyboardAvoidingView behavior={Platform.OS === 'ios' ? 'padding' : undefined} style={{ flex: 1, backgroundColor: p.s2 }}>
      <View style={{ alignSelf: 'center', width: 40, height: 5, borderRadius: 3, backgroundColor: p.hair2, marginTop: 10, marginBottom: 6 }} />
      <View style={{ height: 44, flexDirection: 'row', alignItems: 'center', paddingHorizontal: 20 }}>
        <Pressable testID="new-cancel" accessibilityRole="button" onPress={close} hitSlop={10} style={{ width: 80, height: 44, justifyContent: 'center' }}>
          <Text style={{ color: p.tx2, fontSize: 17 }}>{CW.cancel}</Text>
        </Pressable>
        <Txt v="hl" style={{ flex: 1, textAlign: 'center' }} accessibilityRole="header">{CW.newAgent}</Txt>
        <View style={{ width: 80 }} />
      </View>
      <ScrollView contentContainerStyle={{ paddingHorizontal: 20, paddingTop: 12, paddingBottom: 24 }} keyboardShouldPersistTaps="handled">
        <View style={{ backgroundColor: p.s3, borderRadius: 26, borderWidth: 1, borderColor: p.hair, paddingTop: 18, paddingHorizontal: 18, paddingBottom: 12 }}>
          <Text style={{ fontSize: 14, color: p.tx2 }}>{CW.whatToDo}</Text>
          <TextInput
            testID="new-task"
            value={task}
            onChangeText={setTask}
            placeholder={CW.whatHint}
            placeholderTextColor={p.tx3}
            multiline
            selectionColor="#ff6a3d"
            style={{ color: p.tx, fontSize: 22, lineHeight: 30, letterSpacing: -0.33, marginTop: 6, minHeight: 90, maxHeight: 220, padding: 0, textAlignVertical: 'top' }}
          />
          <View style={{ flexDirection: 'row', alignItems: 'center', gap: 4, marginTop: 8, marginLeft: -10 }}>
            <Pressable testID="new-photo" accessibilityRole="button" accessibilityLabel={CW.photo} onPress={() => addPhoto(false)} style={{ width: 44, height: 44, alignItems: 'center', justifyContent: 'center' }}>
              <Icon name="photo" size={24} color={p.tx2} />
            </Pressable>
            <Pressable accessibilityRole="button" accessibilityLabel={CW.camera} onPress={() => addPhoto(true)} style={{ width: 44, height: 44, alignItems: 'center', justifyContent: 'center' }}>
              <Icon name="camera" size={24} color={p.tx2} />
            </Pressable>
            {photos.length ? (
              <Pressable accessibilityRole="button" onPress={() => setPhotos([])} style={{ flexDirection: 'row', alignItems: 'center', gap: 6, marginLeft: 6, height: 30, paddingHorizontal: 12, borderRadius: 15, backgroundColor: p.s1 }}>
                <Text style={{ color: p.tx2, fontSize: 14, fontWeight: '500' }}>{photos.length === 1 ? CW.photoOne : fill(CW.photos, photos.length)}</Text>
                <Icon name="x" size={14} color={p.tx3} />
              </Pressable>
            ) : null}
          </View>
        </View>
        {failed && !accounts ? <Txt v="co" color={p.err} style={{ marginTop: 16 }}>{failed}</Txt> : null}
        <Group style={{ marginTop: 16 }} surface={{ backgroundColor: p.s3, boxShadow: undefined }}>
          <Row minHeight={64} testID="new-account" onPress={() => setPicker('account')} chevron
            leading={<Tile bg={p.s1}>{account ? <ToolLogo tool={account.tool} size={18} color={account.color} /> : <Icon name="person" size={19} color={p.tx} />}</Tile>}
            title={<Label label={CW.account} value={account ? accountName(account) : accounts && !accounts.length ? CW.noAccounts : '…'} />}
            right={account ? <Usage account={account} /> : null} />
          <Row minHeight={64} testID="new-project" onPress={() => setPicker('project')} chevron
            leading={<Tile icon="folder" bg={p.s1} />}
            title={<Label label={CW.project} value={folder ? folder.name : CW.noProject} />} />
          <Row minHeight={64} testID="new-computer" onPress={() => setPicker('computer')} chevron
            leading={<Tile icon="laptop" bg={p.s1} />}
            title={<Label label={CW.computer} value={current?.name || '—'} />}
            right={<View style={{ flexDirection: 'row', alignItems: 'center', gap: 8 }}><Dot color={status === 'online' ? p.ok : status === 'connecting' ? p.wait : p.tx3} plain={status !== 'online' && status !== 'connecting'} size={8} /><Text style={{ color: p.tx2, fontSize: 15 }}>{status === 'online' ? CW.connected : status === 'connecting' ? CW.connecting : CW.offline}</Text></View>} />
          <Row minHeight={64} testID="new-perm" onPress={() => setPicker('perm')} chevron
            leading={<Tile icon="shield" bg={p.s1} />}
            title={<Label label={CW.permissions} value={own ? CW.onItsOwn : CW.askEachStep} />} />
        </Group>
      </ScrollView>
      <View style={{ paddingHorizontal: 20, paddingBottom: Math.max(insets.bottom, 16) + 16, paddingTop: 8 }}>
        <Button testID="start-here" title={busy ? CW.starting2 : CW.start} kind="primary" size="wide" disabled={!ready} loading={busy} onPress={start} />
      </View>
      <Sheet open={picker === 'account' || picker === 'computer' || picker === 'perm' || picker === 'photo'} onClose={() => setPicker(null)} sections={picker && picker !== 'project' ? sections[picker] : []} />
      <Sheet open={picker === 'project'} onClose={() => setPicker(null)} title={CW.pickProject}>
        {browse ? <FolderPick list={browse} onOpen={openFolder} onPick={(f) => { setFolder(f); setPicker(null); }} /> : <Txt v="sub">{W.loading}</Txt>}
      </Sheet>
    </KeyboardAvoidingView>
  );
}

/** A choice's small label over its value (02-sohbet.html, the new agent's rows). */
function Label({ label, value }: { label: string; value: string }) {
  const p = usePalette();
  return (
    <View>
      <Text style={{ fontSize: 14, lineHeight: 18, color: p.tx2 }}>{label}</Text>
      <Txt v="hl" numberOfLines={1}>{value}</Txt>
    </View>
  );
}

/** The project picker: the computer's known projects, then any folder under the home folder. */
function FolderPick({ list, onOpen, onPick }: { list: FolderList; onOpen(path: string | null): void; onPick(f: { name: string; path: string }): void }) {
  const p = usePalette();
  return (
    <View style={{ gap: 12, paddingBottom: 8 }}>
      {list.projects.length ? (
        <Group surface={{ backgroundColor: p.s3, boxShadow: undefined }}>
          {list.projects.map((f) => <Row key={f.path} leading={<Tile icon="folder" bg={p.s1} />} title={f.name} bold sub={f.display} onPress={() => onPick({ name: f.name, path: f.path })} />)}
        </Group>
      ) : null}
      <Txt v="sub" style={{ marginHorizontal: 4 }} numberOfLines={2}>{list.display}</Txt>
      <Group flat surface={{ backgroundColor: p.s3, boxShadow: undefined }}>
        {list.parent ? <Row title={<Text style={{ color: p.emberTx, fontSize: 17 }}>‹ {CW.up}</Text>} onPress={() => onOpen(list.parent)} /> : null}
        {list.folders.map((f) => <Row key={f.path} title={f.name} bold chevron onPress={() => onOpen(f.path)} />)}
      </Group>
      <Button title={`${CW.here}: ${base(list.display)}`} onPress={() => onPick({ name: base(list.path), path: list.path })} />
    </View>
  );
}

/** The account's 5-hour and weekly use, each a thin bar and its percent; "—" when it cannot be read. */
function Usage({ account }: { account: Account }) {
  const p = usePalette();
  const read = readingsOf(account.usage);
  const rows = read.length ? read : [{ name: 'win5h', percent: NaN }, { name: 'winWeek', percent: NaN }];
  return (
    <View testID="new-account-usage" style={{ gap: 4 }}>
      {rows.map((w) => {
        const known = Number.isFinite(w.percent);
        return (
          <View key={w.name} style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
            <Text style={{ color: p.tx3, fontSize: 12, width: 44, textAlign: 'right' }} numberOfLines={1}>{meterName(w.name)}</Text>
            <Bar value={known ? Math.min(1, w.percent / 100) : 0} thin color={w.percent >= 100 ? p.wait : accountColor(account.color, p)} track={p.s4} style={{ width: 36 }} />
            <Text style={{ color: known ? p.tx2 : p.tx3, fontSize: 13, width: 38, textAlign: 'right', fontVariant: ['tabular-nums'] }}>{pct(known ? w.percent : null)}</Text>
          </View>
        );
      })}
    </View>
  );
}
