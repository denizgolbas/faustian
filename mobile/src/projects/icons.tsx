// The few line icons the project screens use (b.js's set, with the shared set's names and
// props), drawn with views on a 24-point grid: this build has no SVG library.
import type { ReactNode } from 'react';
import { Text, View } from 'react-native';

export type IconName = 'search' | 'eye' | 'spark' | 'check' | 'chev-l' | 'chev-r' | 'more' | 'filediff' | 'x';

export function Icon({ name, size = 24, color, weight = 1.8 }: { name: IconName; size?: number; color: string; weight?: number }) {
  const k = size / 24;
  const u = (n: number) => n * k;
  const sw = weight * k * 1.2;
  const box = (key: string, x: number, y: number, w: number, h: number, r: number, fill?: boolean) => (
    <View key={key} style={{ position: 'absolute', left: u(x) - sw / 2, top: u(y) - sw / 2, width: u(w) + sw, height: u(h) + sw, borderRadius: u(r) + sw / 2, borderWidth: fill ? 0 : sw, borderColor: color, backgroundColor: fill ? color : 'transparent' }} />
  );
  const line = (key: string, x1: number, y1: number, x2: number, y2: number) => {
    const len = Math.hypot(u(x2 - x1), u(y2 - y1));
    const angle = Math.atan2(y2 - y1, x2 - x1);
    return <View key={key} style={{ position: 'absolute', left: u((x1 + x2) / 2) - (len + sw) / 2, top: u((y1 + y2) / 2) - sw / 2, width: len + sw, height: sw, borderRadius: sw / 2, backgroundColor: color, transform: [{ rotate: `${angle}rad` }] }} />;
  };
  let parts: ReactNode;
  switch (name) {
    case 'search': parts = [box('c', 4, 4, 12.5, 12.5, 6.25), line('l', 15.2, 15.2, 20, 20)]; break;
    case 'eye': parts = [box('o', 2.5, 6, 19, 12, 6), box('p', 9.5, 9.5, 5, 5, 2.5, true)]; break;
    case 'check': parts = [line('a', 5, 12.5, 9.8, 17.3), line('b', 9.8, 17.3, 19, 7)]; break;
    case 'chev-l': parts = [line('a', 15, 5, 8, 12), line('b', 8, 12, 15, 19)]; break;
    case 'chev-r': parts = [line('a', 9, 5, 16, 12), line('b', 16, 12, 9, 19)]; break;
    case 'x': parts = [line('a', 6.5, 6.5, 17.5, 17.5), line('b', 17.5, 6.5, 6.5, 17.5)]; break;
    case 'more': parts = [5, 12, 19].map((x) => box(`d${x}`, x - 1.7, 10.3, 3.4, 3.4, 1.7, true)); break;
    case 'filediff': parts = [box('f', 5, 3, 14, 18, 2.5), line('h', 9.5, 10, 14.5, 10), line('v', 12, 7.5, 12, 12.5), line('m', 9.5, 16, 14.5, 16)]; break;
    case 'spark': parts = <Text allowFontScaling={false} style={{ color, fontSize: size * 0.82, lineHeight: size, width: size, textAlign: 'center' }}>✦</Text>; break;
  }
  return <View style={{ width: size, height: size }} pointerEvents="none">{parts}</View>;
}
