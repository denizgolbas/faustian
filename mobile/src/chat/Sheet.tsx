// A sheet from the bottom of the screen: a menu of choices in sections, or any content.
import { useRef, type ReactNode } from 'react';
import { Modal, Platform, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { T } from '../theme';

export interface Choice { label: string; hint?: string; checked?: boolean; danger?: boolean; pick(): void }
export interface Section { title?: string; choices: Choice[] }

export function Sheet({ open, onClose, sections, children, title }: { open: boolean; onClose(): void; sections?: Section[]; children?: ReactNode; title?: string }) {
  const insets = useSafeAreaInsets();
  // On iOS what a choice opens (the photo picker, a question) cannot come up while the sheet is
  // still going down: the choice is acted on once the sheet is gone.
  const picked = useRef<Choice | null>(null);
  const pick = (c: Choice) => {
    if (Platform.OS === 'ios') { picked.current = c; onClose(); } else { onClose(); c.pick(); }
  };
  return (
    <Modal visible={open} transparent animationType="slide" onRequestClose={onClose} onDismiss={() => { const c = picked.current; picked.current = null; c?.pick(); }}>
      <Pressable style={sh.backdrop} onPress={onClose} accessibilityLabel="Close" />
      <View style={[sh.sheet, { paddingBottom: insets.bottom + 12 }]}>
        <View style={sh.grip} />
        {title ? <Text style={sh.title}>{title}</Text> : null}
        <ScrollView style={{ maxHeight: 520 }} contentContainerStyle={{ paddingHorizontal: 16 }}>
          {children}
          {(sections || []).map((s, i) => (
            <View key={i} style={{ marginBottom: 10 }}>
              {s.title ? <Text style={sh.section}>{s.title}</Text> : null}
              {s.choices.map((c, j) => (
                <Pressable
                  key={j}
                  accessibilityRole="button"
                  accessibilityState={{ selected: !!c.checked }}
                  onPress={() => pick(c)}
                  style={({ pressed }) => [sh.row, pressed && { backgroundColor: T.card }]}
                >
                  <Text style={[sh.check, { color: T.emberHi }]}>{c.checked ? '✓' : ''}</Text>
                  <View style={{ flex: 1 }}>
                    <Text style={[sh.label, c.danger && { color: T.bad }]}>{c.label}</Text>
                    {c.hint ? <Text style={sh.hint}>{c.hint}</Text> : null}
                  </View>
                </Pressable>
              ))}
            </View>
          ))}
        </ScrollView>
      </View>
    </Modal>
  );
}

const sh = StyleSheet.create({
  backdrop: { flex: 1, backgroundColor: 'rgba(0,0,0,0.45)' },
  sheet: { backgroundColor: T.raise, borderTopLeftRadius: 18, borderTopRightRadius: 18, borderWidth: 1, borderColor: T.line2, paddingTop: 8 },
  grip: { alignSelf: 'center', width: 38, height: 5, borderRadius: 3, backgroundColor: T.line2, marginBottom: 10 },
  title: { color: T.text, fontSize: 17, fontWeight: '700', paddingHorizontal: 16, marginBottom: 8 },
  section: { color: T.dim, fontSize: 12, fontWeight: '600', letterSpacing: 0.6, marginTop: 6, marginBottom: 4 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 8, minHeight: 46, paddingVertical: 8, paddingHorizontal: 4, borderRadius: 10 },
  check: { width: 18, fontSize: 16, fontWeight: '700' },
  label: { color: T.text, fontSize: 16 },
  hint: { color: T.muted, fontSize: 13, marginTop: 2 },
});
