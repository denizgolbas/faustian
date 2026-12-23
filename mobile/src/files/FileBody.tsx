// A file of the chat, drawn natively and read only: text in lines, Markdown through the chat's
// own reader, a picture, a table. Nothing received is run, and there is no web view.
// Colours follow the theme (direction B's palette).
import { FlatList, Image, ScrollView, StyleSheet, Text, View } from 'react-native';
import { usePalette, type Palette } from '../b';
import { Markdown, MONO } from '../chat/Markdown';
import { fill, W } from '../i18n';
import type { FileView } from './model';

const kb = (n: number) => String(Math.max(1, Math.round(n / 1024)));

function Cut({ cut }: { cut?: { shown: number; total: number } }) {
  const f = styles(usePalette());
  return cut ? <Text style={f.cut}>{fill(W.fileCut, kb(cut.shown), kb(cut.total))}</Text> : null;
}

export function FileBody({ view }: { view: FileView }) {
  const p = usePalette();
  const f = styles(p);
  if (view.kind === 'message') {
    return <View style={{ flex: 1, alignItems: 'center', justifyContent: 'center', padding: 24 }}><Text style={{ color: p.tx2, fontSize: 15, lineHeight: 20, textAlign: 'center' }}>{fill(W.fileWhy[view.why] || W.fileWhy.other, String(Math.round((view.limit || 0) / 1048576)))}</Text></View>;
  }
  if (view.kind === 'image') {
    return <Image accessibilityLabel={view.name} source={{ uri: view.uri }} resizeMode="contain" style={{ flex: 1, backgroundColor: p.bg }} />;
  }
  if (view.kind === 'markdown') {
    return (
      <ScrollView style={{ flex: 1 }} contentContainerStyle={{ padding: 16 }}>
        <Cut cut={view.cut} />
        <Markdown text={view.text} />
      </ScrollView>
    );
  }
  if (view.kind === 'table') {
    return (
      <ScrollView style={{ flex: 1 }}>
        {view.sheets.map((sheet, n) => (
          <View key={n} style={{ paddingVertical: 10 }}>
            {view.sheets.length > 1 || sheet.total ? (
              <Text style={[f.cut, { paddingHorizontal: 16 }]}>{[view.sheets.length > 1 ? sheet.name : '', sheet.total && sheet.total > sheet.rows.length ? fill(W.fileRows, String(sheet.rows.length), String(sheet.total)) : ''].filter(Boolean).join(' · ')}</Text>
            ) : null}
            <ScrollView horizontal contentContainerStyle={{ paddingHorizontal: 16 }}>
              <View>
                {sheet.rows.map((row, i) => (
                  <View key={i} style={{ flexDirection: 'row' }}>
                    {row.map((cell, j) => <Text key={j} numberOfLines={2} style={[f.cell, i === 0 && { fontWeight: '700', backgroundColor: p.s1 }]}>{cell}</Text>)}
                  </View>
                ))}
              </View>
            </ScrollView>
          </View>
        ))}
      </ScrollView>
    );
  }
  // Text: one row per line, so a long file costs only the lines on the screen.
  const width = String(view.lines.length).length;
  return (
    <ScrollView horizontal style={{ flex: 1 }} contentContainerStyle={{ minWidth: '100%' }}>
      <FlatList
        data={view.lines}
        keyExtractor={(_, i) => String(i)}
        ListHeaderComponent={<Cut cut={view.cut} />}
        contentContainerStyle={{ paddingVertical: 10 }}
        initialNumToRender={60}
        maxToRenderPerBatch={80}
        windowSize={9}
        renderItem={({ item, index }) => (
          <View style={{ flexDirection: 'row', paddingHorizontal: 10 }}>
            <Text style={[f.line, { color: p.tx3, width: width * 8.5 + 10 }]}>{index + 1}</Text>
            <Text selectable style={f.line}>{item || ' '}</Text>
          </View>
        )}
      />
    </ScrollView>
  );
}

const styles = (p: Palette) => StyleSheet.create({
  line: { color: p.tx, fontFamily: MONO, fontSize: 13, lineHeight: 19 },
  cut: { color: p.tx2, fontSize: 13, paddingHorizontal: 10, paddingBottom: 8 },
  cell: { color: p.tx, fontSize: 13, width: 140, paddingHorizontal: 8, paddingVertical: 6, borderWidth: StyleSheet.hairlineWidth, borderColor: p.hair2 },
});
