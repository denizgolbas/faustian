// The composer under a chat: the message, Send (or Stop while the agent works), a photo, the
// model and mode, the context used, and the messages queued for after the turn.
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import { W } from '../i18n';
import { T } from '../theme';
import { modeOption, running, say, settingOptions, type Meta, type Words } from './model';

export interface ComposerProps {
  meta: Meta;
  w: Words;
  text: string;
  setText(text: string): void;
  onSend(): void;
  onStop(): void;
  onAttach(): void;
  onSettings(): void;
  onMode(): void;
  onUnqueue(index: number): void;
  onSteer(index: number): void;
  onRestart(): void;
  disabled?: boolean;
}

export function Composer(p: ComposerProps) {
  const { meta, w } = p;
  const settings = settingOptions(meta);
  const model = settings.find((o) => o.category === 'model') || settings[0];
  const effort = settings.find((o) => o.category === 'thought_level');
  const mode = modeOption(meta);
  const isRunning = running(meta);
  const stopNow = isRunning && !p.text.trim();
  const busyNow = ['starting', 'running', 'permission'].includes(meta.state);
  const placeholder = busyNow ? say(w, meta.canSteer && isRunning ? 'placeholderSteer' : 'placeholderBusy') : say(w, 'placeholder', meta.nickname);
  const ctx = meta.usage && meta.usage.size ? say(w, 'context', Math.round((meta.usage.used * 100) / meta.usage.size)) : '';
  return (
    <View style={c.dock}>
      {meta.queued.map((q, i) => (
        <View key={i} style={c.queued}>
          <Text style={c.queuedLabel}>{say(w, 'queued')}</Text>
          <Text style={c.queuedText} numberOfLines={2}>{q}</Text>
          {(meta.steerable || [])[i] ? <Pressable accessibilityLabel={W.steer} hitSlop={8} onPress={() => p.onSteer(i)}><Text style={c.qBtn}>↑</Text></Pressable> : null}
          <Pressable accessibilityLabel={W.unqueue} hitSlop={8} onPress={() => p.onUnqueue(i)}><Text style={c.qBtn}>✕</Text></Pressable>
        </View>
      ))}
      <View style={c.pills}>
        {model ? <Pill onPress={p.onSettings} label={model.currentName || model.current} dim={effort ? effort.currentName : ''} /> : null}
        <Pill onPress={p.onMode} label={`⚡ ${mode ? mode.currentName || mode.current : say(w, 'modeMenu')}`} dim={meta.autoApprove ? say(w, 'autoApproveTag') : ''} warn={!!meta.autoApprove} />
        {meta.restartable ? <Pill onPress={p.onRestart} label={`↻ ${say(w, 'startAgain')}`} /> : null}
        {ctx ? <Text style={c.ctx}>{ctx}</Text> : null}
      </View>
      <View style={[c.box, { borderColor: meta.account.color || T.line2 }]}>
        <Pressable testID="composer-attach" accessibilityRole="button" accessibilityLabel={W.attach} onPress={p.onAttach} style={c.icon} disabled={p.disabled}>
          <Text style={c.iconText}>+</Text>
        </Pressable>
        <TextInput
          testID="composer-input"
          style={c.input}
          value={p.text}
          onChangeText={p.setText}
          placeholder={placeholder}
          placeholderTextColor={T.dim}
          multiline
          editable={!p.disabled}
          accessibilityLabel={placeholder}
        />
        <Pressable
          testID="composer-send"
          accessibilityRole="button"
          accessibilityLabel={stopNow ? W.stop : W.send}
          disabled={p.disabled || (!stopNow && !p.text.trim())}
          onPress={stopNow ? p.onStop : p.onSend}
          style={({ pressed }) => [c.go, stopNow && { backgroundColor: T.card, borderWidth: 1, borderColor: T.line2 }, (pressed || (!stopNow && !p.text.trim())) && { opacity: 0.45 }]}
        >
          {stopNow ? <View style={c.square} /> : <Text style={c.goText}>↑</Text>}
        </Pressable>
      </View>
    </View>
  );
}

function Pill({ label, dim, onPress, warn }: { label: string; dim?: string; onPress(): void; warn?: boolean }) {
  return (
    <Pressable accessibilityRole="button" onPress={onPress} style={({ pressed }) => [c.pill, warn && { borderColor: T.warn }, pressed && { backgroundColor: T.card }]}>
      <Text style={c.pillText} numberOfLines={1}>{label}{dim ? <Text style={{ color: warn ? T.warn : T.dim }}>{`  ${dim}`}</Text> : null}</Text>
    </Pressable>
  );
}

const c = StyleSheet.create({
  dock: { paddingHorizontal: 10, paddingTop: 6, paddingBottom: 8, borderTopWidth: StyleSheet.hairlineWidth, borderTopColor: T.line2, backgroundColor: T.bg, gap: 6 },
  pills: { flexDirection: 'row', alignItems: 'center', gap: 6, flexWrap: 'wrap' },
  pill: { borderWidth: 1, borderColor: T.line2, borderRadius: 999, paddingHorizontal: 10, paddingVertical: 5, maxWidth: 220 },
  pillText: { color: T.text, fontSize: 12.5 },
  ctx: { marginLeft: 'auto', color: T.dim, fontSize: 12 },
  box: { flexDirection: 'row', alignItems: 'flex-end', gap: 6, borderWidth: 1, borderRadius: 18, backgroundColor: T.raise, padding: 5 },
  icon: { width: 36, height: 36, borderRadius: 18, alignItems: 'center', justifyContent: 'center' },
  iconText: { color: T.muted, fontSize: 24, lineHeight: 26 },
  input: { flex: 1, color: T.text, fontSize: 16, maxHeight: 150, paddingTop: 8, paddingBottom: 8 },
  go: { width: 36, height: 36, borderRadius: 18, backgroundColor: T.ember, alignItems: 'center', justifyContent: 'center' },
  goText: { color: '#fff', fontSize: 20, fontWeight: '700', marginTop: -2 },
  square: { width: 12, height: 12, borderRadius: 2, backgroundColor: T.text },
  queued: { flexDirection: 'row', alignItems: 'center', gap: 8, backgroundColor: T.raise, borderRadius: 10, paddingHorizontal: 10, paddingVertical: 6 },
  queuedLabel: { color: T.dim, fontSize: 12 },
  queuedText: { flex: 1, color: T.text, fontSize: 13.5 },
  qBtn: { color: T.muted, fontSize: 16, paddingHorizontal: 4 },
});
