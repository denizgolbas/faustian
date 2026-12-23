// A grouped list (b.css .list): rows on one 22-round surface, with an optional grey head above
// (.lhead) and a small note below (.lfoot). The rows (Row.tsx) draw the hairlines between them;
// `flat` rows have no icon, so their lines start at the left edge. `surface` restyles the rounded
// surface itself (a group on a sheet sits on the control fill).
import { Children, createContext, isValidElement, useContext, type ReactNode } from 'react';
import { Text, View, type StyleProp, type ViewStyle } from 'react-native';
import { RADIUS, usePalette } from './tokens';

/** What a row needs from its group: whether a line goes above it, and where the line starts. */
export const GroupCtx = createContext<{ first: boolean; inset: number }>({ first: true, inset: 62 });

export function Group({ children, header, footer, flat, style, surface }: { children: ReactNode; header?: string; footer?: string; flat?: boolean; style?: StyleProp<ViewStyle>; surface?: StyleProp<ViewStyle> }) {
  const p = usePalette();
  const rows = Children.toArray(children).filter(isValidElement);
  return (
    <View style={style}>
      {header ? <Text accessibilityRole="header" style={{ fontSize: 15, fontWeight: '500', color: p.tx2, marginTop: 26, marginBottom: 8, marginHorizontal: 16 }}>{header}</Text> : null}
      <View style={[{ backgroundColor: p.s1, borderRadius: RADIUS.group, overflow: 'hidden', borderWidth: 1, borderColor: p.hair, boxShadow: p.dark ? 'inset 0 1px 0 rgba(255,255,255,0.045)' : 'inset 0 1px 0 rgba(255,255,255,0.9)' }, surface]}>
        {rows.map((row, i) => (
          <GroupCtx.Provider key={row.key ?? i} value={{ first: i === 0, inset: flat ? 16 : 62 }}>{row}</GroupCtx.Provider>
        ))}
      </View>
      {footer ? <Text style={{ fontSize: 14, lineHeight: 19, color: p.tx3, marginTop: 8, marginHorizontal: 16 }}>{footer}</Text> : null}
    </View>
  );
}

/** The row's place in its group (Row.tsx). */
export const useGroupPlace = () => useContext(GroupCtx);
