// A sheet from the bottom of the screen, as iOS 26 draws them (b.css .sheet): inset 8 from the
// screen's edges, 46 round, on the raised surface, with the grab bar. A menu of choices in
// sections, or any content, opened over a screen (src/b/Sheet.tsx is the sheet that is a route).
import { useRef, type ReactNode } from 'react';
import { Modal, Platform, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Icon, usePalette } from '../b';

export interface Choice { label: string; hint?: string; checked?: boolean; danger?: boolean; testID?: string; pick(): void }
export interface Section { title?: string; choices: Choice[] }

export function Sheet({ open, onClose, sections, children, title, testID }: { open: boolean; onClose(): void; sections?: Section[]; children?: ReactNode; title?: string; testID?: string }) {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  // On iOS what a choice opens (the photo picker, a question) cannot come up while the sheet is
  // still going down: the choice is acted on once the sheet is gone.
  const picked = useRef<Choice | null>(null);
  const pick = (c: Choice) => {
    if (Platform.OS === 'ios') { picked.current = c; onClose(); } else { onClose(); c.pick(); }
  };
  return (
    <Modal visible={open} transparent animationType="slide" onRequestClose={onClose} onDismiss={() => { const c = picked.current; picked.current = null; c?.pick(); }}>
      <Pressable style={[sh.backdrop, { backgroundColor: p.dark ? 'rgba(0,0,0,0.52)' : 'rgba(20,16,12,0.28)' }]} onPress={onClose} accessibilityLabel="Close" />
      <View testID={testID} style={[sh.sheet, { backgroundColor: p.s2, borderColor: p.hair2, paddingBottom: Math.max(insets.bottom, 22) }]}>
        <View style={[sh.grab, { backgroundColor: p.hair2 }]} />
        {title ? <Text style={[sh.title, { color: p.tx }]}>{title}</Text> : null}
        <ScrollView style={{ maxHeight: 560 }} contentContainerStyle={{ paddingHorizontal: 22 }} bounces={false}>
          {children}
          {(sections || []).map((s, i) => (
            <View key={i} style={{ marginBottom: 12 }}>
              {s.title ? <Text style={[sh.section, { color: p.tx2 }]}>{s.title}</Text> : null}
              <View style={{ backgroundColor: p.s3, borderRadius: 20, overflow: 'hidden' }}>
                {s.choices.map((c, j) => (
                  <Pressable
                    key={j}
                    testID={c.testID}
                    accessibilityRole="button"
                    accessibilityState={{ selected: !!c.checked }}
                    onPress={() => pick(c)}
                    style={({ pressed }) => [sh.row, pressed && { backgroundColor: p.hair }]}
                  >
                    {j > 0 ? <View style={[sh.line, { backgroundColor: p.hair }]} /> : null}
                    <View style={{ flex: 1 }}>
                      <Text style={[sh.label, { color: c.danger ? p.err : p.tx }]}>{c.label}</Text>
                      {c.hint ? <Text style={[sh.hint, { color: p.tx2 }]}>{c.hint}</Text> : null}
                    </View>
                    {c.checked ? <Icon name="check" size={22} color={p.emberTx} weight={2.4} /> : null}
                  </Pressable>
                ))}
              </View>
            </View>
          ))}
        </ScrollView>
      </View>
    </Modal>
  );
}

const sh = StyleSheet.create({
  backdrop: { flex: 1 },
  sheet: { marginHorizontal: 8, marginBottom: 8, borderRadius: 46, borderWidth: 1, paddingTop: 14, boxShadow: '0 -20px 60px -20px rgba(0,0,0,0.7)' },
  grab: { alignSelf: 'center', width: 40, height: 5, borderRadius: 3, marginBottom: 14 },
  title: { fontSize: 22, lineHeight: 28, fontWeight: '600', fontFamily: Platform.select({ ios: 'ui-rounded' }), letterSpacing: -0.33, paddingHorizontal: 22, marginBottom: 14 },
  section: { fontSize: 15, fontWeight: '500', marginTop: 4, marginBottom: 8, marginHorizontal: 4 },
  row: { flexDirection: 'row', alignItems: 'center', gap: 12, minHeight: 52, paddingVertical: 12, paddingHorizontal: 18 },
  line: { position: 'absolute', top: 0, left: 18, right: 0, height: 1 },
  label: { fontSize: 17, lineHeight: 22 },
  hint: { fontSize: 14, lineHeight: 19, marginTop: 2 },
});
