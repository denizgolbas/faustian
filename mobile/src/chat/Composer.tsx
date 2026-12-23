// The composer under a chat (02-sohbet.html .composer): the messages queued for after this step as
// dashed glass cards that can be sent now or taken back, then the glass field with "+" (photos),
// the message, and the ember Send. Stop is in the screen's header; the model and mode in its menu.
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import { EMBER, Glass, Icon, usePalette } from '../b';
import type { Meta, Words } from './model';
import { CW, fill } from './text';

export interface ComposerProps {
  meta: Meta;
  w: Words;
  text: string;
  setText(text: string): void;
  onSend(): void;
  onAttach(): void;
  onUnqueue(index: number): void;
  onSteer(index: number): void;
  disabled?: boolean;
  /** Out of reach: a message can be written (it waits in the outbox), photos cannot be sent. */
  offline?: boolean;
}

export function Composer(p: ComposerProps) {
  const c = usePalette();
  const { meta } = p;
  const busyNow = ['starting', 'running', 'permission'].includes(meta.state);
  const placeholder = busyNow ? CW.message : fill(CW.messageTo, meta.nickname);
  const can = !p.disabled && !!p.text.trim();
  return (
    <View style={s.dock}>
      {meta.queued.map((q, i) => (
        <Glass key={i} line={false} style={[s.queued, { borderColor: c.hair2 }]} radius={20}>
          <Icon name="clock" size={20} color={c.tx2} />
          <View style={{ flex: 1, minWidth: 0 }}>
            <Text style={[s.qLabel, { color: c.tx2 }]}>{CW.queued}</Text>
            <Text style={[s.qText, { color: c.tx }]} numberOfLines={2}>{q}</Text>
          </View>
          {(meta.steerable || [])[i] ? (
            <Pressable accessibilityRole="button" accessibilityLabel={CW.sendNow} hitSlop={10} onPress={() => p.onSteer(i)} style={s.qBtn}>
              <Icon name="up" size={20} color={c.tx2} />
            </Pressable>
          ) : null}
          <Pressable testID="queued-remove" accessibilityRole="button" accessibilityLabel={CW.unqueue} hitSlop={10} onPress={() => p.onUnqueue(i)} style={s.qBtn}>
            <Icon name="x" size={20} color={c.tx3} />
          </Pressable>
        </Glass>
      ))}
      <Glass style={s.field} radius={28}>
        <Pressable testID="composer-attach" accessibilityRole="button" accessibilityLabel={CW.attach} onPress={p.onAttach} disabled={p.disabled || p.offline} style={[s.round, { backgroundColor: c.s3 }, p.offline && { opacity: 0.45 }]}>
          <Icon name="plus" size={24} color={c.tx} />
        </Pressable>
        <TextInput
          testID="composer-input"
          // Empty: one line again. A multiline field on iOS keeps the height of a long message after
          // it is sent and cleared, so the height is set while there is nothing in it.
          style={[s.input, { color: c.tx }, !p.text && s.oneLine]}
          value={p.text}
          onChangeText={p.setText}
          placeholder={placeholder}
          placeholderTextColor={c.tx3}
          multiline
          editable={!p.disabled}
          accessibilityLabel={placeholder}
        />
        <Pressable
          testID="composer-send"
          accessibilityRole="button"
          accessibilityLabel={CW.message}
          disabled={!can}
          onPress={p.onSend}
          style={({ pressed }) => [s.round, s.send, pressed && can && { opacity: 0.8 }]}
        >
          <Icon name="up" size={22} color={EMBER.on} weight={2.4} />
        </Pressable>
      </Glass>
    </View>
  );
}

const s = StyleSheet.create({
  dock: { paddingHorizontal: 12, paddingTop: 8, gap: 10 },
  queued: { flexDirection: 'row', alignItems: 'center', gap: 12, marginHorizontal: 6, paddingVertical: 12, paddingHorizontal: 14, borderWidth: 1, borderStyle: 'dashed' },
  qLabel: { fontSize: 13, fontWeight: '600', lineHeight: 18 },
  qText: { fontSize: 16, lineHeight: 22 },
  qBtn: { width: 32, height: 32, alignItems: 'center', justifyContent: 'center' },
  field: { flexDirection: 'row', alignItems: 'flex-end', gap: 8, minHeight: 56, padding: 6 },
  round: { width: 44, height: 44, borderRadius: 22, alignItems: 'center', justifyContent: 'center' },
  send: { backgroundColor: EMBER.base, boxShadow: 'inset 0 1px 0 rgba(255,255,255,0.3)' },
  input: { flex: 1, fontSize: 17, lineHeight: 22, maxHeight: 150, paddingTop: 11, paddingBottom: 11, paddingLeft: 4 },
  oneLine: { height: 44 },
});
