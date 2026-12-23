// An agent's Markdown drawn with native text (markdown.ts reads it). Links open in the browser,
// web pages only; code blocks scroll sideways and can be copied with a long press.
import { createContext, Fragment, useContext, useMemo, type ReactNode } from 'react';
import { Linking, Platform, ScrollView, StyleSheet, Text, View, type TextStyle } from 'react-native';
import * as Clipboard from 'expo-clipboard';
import * as Haptics from 'expo-haptics';
import { usePalette, type Palette } from '../b/tokens';
import { openable, parse, type Block, type Inline } from './mdparse';

export const MONO = Platform.select({ ios: 'Menlo', default: 'monospace' });

/** The styles of the theme in use, made once per theme. */
const Styles = createContext<ReturnType<typeof stylesOf> | null>(null);
const made = new Map<Palette, ReturnType<typeof stylesOf>>();
const styled = (p: Palette) => { let s = made.get(p); if (!s) { s = stylesOf(p); made.set(p, s); } return s; };

export function Markdown({ text }: { text: string }) {
  const p = usePalette();
  const blocks = useMemo(() => parse(text), [text]);
  return <Styles.Provider value={styled(p)}><View style={{ gap: 10 }}>{blocks.map((b, i) => <BlockView key={i} block={b} />)}</View></Styles.Provider>;
}

function BlockView({ block }: { block: Block }): ReactNode {
  const m = useContext(Styles)!;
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
              <Text style={[m.p, { color: m.muted.color, minWidth: 16 }]}>{it.task !== null ? (it.task ? '☑' : '☐') : block.ordered ? `${block.start + i}.` : '•'}</Text>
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
              <View key={r} style={[m.tr, r === 0 && m.th]}>
                {row.map((cell, c) => <Text key={c} selectable style={[m.td, r === 0 && { fontWeight: '600' }]}><Runs runs={cell} /></Text>)}
              </View>
            ))}
          </View>
        </ScrollView>
      );
    case 'hr':
      return <View style={{ height: StyleSheet.hairlineWidth, backgroundColor: m.hr.backgroundColor, marginVertical: 4 }} />;
    default:
      return null;
  }
}

function Runs({ runs, style }: { runs: Inline[]; style?: TextStyle }): ReactNode {
  const m = useContext(Styles)!;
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
          <Text key={i} style={[style, m.link]} onPress={openable(r.href) ? () => Linking.openURL(r.href) : undefined}>
            <Runs runs={r.children} />
          </Text>
        );
      default: return null;
    }
  });
}

function stylesOf(p: Palette) {
  return StyleSheet.create({
    p: { color: p.tx, fontSize: 17, lineHeight: 25, letterSpacing: -0.17 },
    muted: { color: p.tx2 },
    pre: { backgroundColor: p.dark ? p.s1 : '#f1f0ec', borderRadius: 15, borderWidth: 1, borderColor: p.hair },
    code: { fontFamily: MONO, fontSize: 13.5, lineHeight: 20, color: p.tx },
    codespan: { fontFamily: MONO, fontSize: 15, color: p.tx, backgroundColor: p.s3 },
    quote: { borderLeftWidth: 3, borderLeftColor: p.hair2, paddingLeft: 12, gap: 6 },
    table: { borderWidth: 1, borderColor: p.hair2, borderRadius: 12, overflow: 'hidden' },
    th: { backgroundColor: p.s1 },
    tr: { flexDirection: 'row' },
    td: { color: p.tx, fontSize: 15, padding: 8, minWidth: 90, maxWidth: 260, borderRightWidth: StyleSheet.hairlineWidth, borderBottomWidth: StyleSheet.hairlineWidth, borderColor: p.hair2 },
    hr: { backgroundColor: p.hair2 },
    link: { color: p.emberTx },
  });
}
