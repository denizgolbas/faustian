// An agent's Markdown drawn with native text (markdown.ts reads it). Links open in the browser,
// web pages only; code blocks scroll sideways and can be copied with a long press.
import { Fragment, useMemo, type ReactNode } from 'react';
import { Linking, Platform, ScrollView, StyleSheet, Text, View, type TextStyle } from 'react-native';
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import { T } from '../theme';
import { openable, parse, type Block, type Inline } from './mdparse';

export const MONO = Platform.select({ ios: 'Menlo', default: 'monospace' });

export function Markdown({ text }: { text: string }) {
  const blocks = useMemo(() => parse(text), [text]);
  return <View style={{ gap: 8 }}>{blocks.map((b, i) => <BlockView key={i} block={b} />)}</View>;
}

function BlockView({ block }: { block: Block }): ReactNode {
  switch (block.t) {
    case 'heading':
      return <Text selectable style={[m.p, { fontWeight: '700', fontSize: block.depth <= 1 ? 20 : block.depth === 2 ? 18 : 16 }]}><Runs runs={block.children} /></Text>;
    case 'paragraph':
      return <Text selectable style={m.p}><Runs runs={block.children} /></Text>;
    case 'code':
      return (
        <ScrollView horizontal style={m.pre} contentContainerStyle={{ padding: 10 }}>
          <Text
            selectable
            style={m.code}
            onLongPress={async () => { await Clipboard.setStringAsync(block.text); Haptics.notificationAsync(Haptics.NotificationFeedbackType.Success); }}
          >
            {block.text}
          </Text>
        </ScrollView>
      );
    case 'list':
      return (
        <View style={{ gap: 4 }}>
          {block.items.map((it, i) => (
            <View key={i} style={{ flexDirection: 'row', gap: 8 }}>
              <Text style={[m.p, { color: T.muted, minWidth: 16 }]}>{it.task !== null ? (it.task ? '☑' : '☐') : block.ordered ? `${block.start + i}.` : '•'}</Text>
              <View style={{ flex: 1, gap: 4 }}>{it.blocks.map((b, j) => <BlockView key={j} block={b} />)}</View>
            </View>
          ))}
        </View>
      );
    case 'quote':
      return <View style={m.quote}>{block.blocks.map((b, i) => <BlockView key={i} block={b} />)}</View>;
    case 'table':
      return (
        <ScrollView horizontal>
          <View style={m.table}>
            {[block.header, ...block.rows].map((row, r) => (
              <View key={r} style={[m.tr, r === 0 && { backgroundColor: T.card }]}>
                {row.map((cell, c) => <Text key={c} selectable style={[m.td, r === 0 && { fontWeight: '600' }]}><Runs runs={cell} /></Text>)}
              </View>
            ))}
          </View>
        </ScrollView>
      );
    case 'hr':
      return <View style={{ height: StyleSheet.hairlineWidth, backgroundColor: T.line2, marginVertical: 4 }} />;
    default:
      return null;
  }
}

function Runs({ runs, style }: { runs: Inline[]; style?: TextStyle }): ReactNode {
  return runs.map((r, i) => {
    switch (r.t) {
      case 'text': return <Fragment key={i}>{r.text}</Fragment>;
      case 'br': return <Fragment key={i}>{'\n'}</Fragment>;
      case 'code': return <Text key={i} style={m.codespan}>{r.text}</Text>;
      case 'strong': return <Text key={i} style={{ fontWeight: '700' }}><Runs runs={r.children} /></Text>;
      case 'em': return <Text key={i} style={{ fontStyle: 'italic' }}><Runs runs={r.children} /></Text>;
      case 'del': return <Text key={i} style={{ textDecorationLine: 'line-through' }}><Runs runs={r.children} /></Text>;
      case 'link':
        return (
          <Text key={i} style={[style, { color: T.emberHi }]} onPress={openable(r.href) ? () => Linking.openURL(r.href) : undefined}>
            <Runs runs={r.children} />
          </Text>
        );
      default: return null;
    }
  });
}

const m = StyleSheet.create({
  p: { color: T.text, fontSize: 16, lineHeight: 23 },
  pre: { backgroundColor: T.raise, borderRadius: 10, borderWidth: 1, borderColor: T.line },
  code: { fontFamily: MONO, fontSize: 13, lineHeight: 19, color: T.text },
  codespan: { fontFamily: MONO, fontSize: 14, color: T.emberHi },
  quote: { borderLeftWidth: 3, borderLeftColor: T.line2, paddingLeft: 10, gap: 6 },
  table: { borderWidth: 1, borderColor: T.line2, borderRadius: 8, overflow: 'hidden' },
  tr: { flexDirection: 'row' },
  td: { color: T.text, fontSize: 14, padding: 8, minWidth: 90, maxWidth: 260, borderRightWidth: StyleSheet.hairlineWidth, borderBottomWidth: StyleSheet.hairlineWidth, borderColor: T.line2 },
});
