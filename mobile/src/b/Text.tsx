// Text in direction B's type scale (tokens.ts TYPE), in the theme's colours: one prop picks the
// token, the colour follows the token (titles and body in the main text colour, `sub` in the
// second, `fn` in the third) unless `color` is given.
import { Text, type TextProps } from 'react-native';
import { TRACK, TYPE, usePalette } from './tokens';

export type TypeName = keyof typeof TYPE;

const TRACKS: Partial<Record<TypeName, number>> = { d1: TRACK.d1, t1: TRACK.t1, t2: TRACK.t2, section: TRACK.section, hl: TRACK.body, bd: TRACK.body, co: TRACK.body, sub: TRACK.body };

export function Txt({ v = 'bd', color, style, ...rest }: TextProps & { v?: TypeName; color?: string }) {
  const p = usePalette();
  const fallback = v === 'sub' ? p.tx2 : v === 'fn' ? p.tx3 : p.tx;
  return <Text {...rest} style={[TYPE[v], { color: color || fallback, letterSpacing: TRACKS[v] ?? 0 }, style]} />;
}
