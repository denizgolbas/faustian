// Direction B's icons: the 24-point line drawings of b.js (docs/plans/redesign/phone-v2-B), drawn
// with react-native-svg. `currentColor` takes the icon's colour.
import { memo } from 'react';
import { SvgXml } from 'react-native-svg';

const P = {
  'chev-r': '<path d="M9.5 5.5l6.5 6.5-6.5 6.5"/>',
  'chev-l': '<path d="M15 5l-7 7 7 7"/>',
  'chev-d': '<path d="M6 9.5l6 6 6-6"/>',
  'chev-u': '<path d="M6 15l6-6 6 6"/>',
  check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
  x: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  up: '<path d="M12 19V5.5M6 11l6-6 6 6"/>',
  'arrow-r': '<path d="M5 12h14M13 6l6 6-6 6"/>',
  'arrow-l': '<path d="M19 12H5M11 6l-6 6 6 6"/>',
  stop: '<rect x="7" y="7" width="10" height="10" rx="2.5" fill="currentColor" stroke="none"/>',
  term: '<rect x="3" y="4.5" width="18" height="15" rx="3.5"/><path d="M7.5 10l3 2.5-3 2.5M13 15h4"/>',
  ask: '<path d="M4 7a3 3 0 013-3h10a3 3 0 013 3v7a3 3 0 01-3 3h-6.5L6 20.5V17h0a2 2 0 01-2-2z"/><path d="M10 8.6a2 2 0 113 1.7c-.6.4-1 .8-1 1.5M12 14.2h.01"/>',
  eye: '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>',
  laptop: '<rect x="4.5" y="5" width="15" height="10.5" rx="2"/><path d="M2.5 18.5h19"/>',
  desktop: '<rect x="3" y="4" width="18" height="12" rx="2.2"/><path d="M9 20h6M12 16v4"/>',
  mini: '<rect x="3.5" y="8" width="17" height="8" rx="2.5"/><path d="M7 12h.01"/>',
  cloudoff: '<path d="M8.5 18H17a3.5 3.5 0 001.6-6.6A6 6 0 008 8.6M5.5 9.7A4.3 4.3 0 007.3 18"/><path d="M4 4l16 16"/>',
  folder: '<path d="M3.5 7.5a2 2 0 012-2h4l2 2.5h7a2 2 0 012 2V17a2 2 0 01-2 2h-13a2 2 0 01-2-2z"/>',
  spark: '<path d="M12 3c.6 4.6 2.4 6.4 7 7-4.6.6-6.4 2.4-7 7-.6-4.6-2.4-6.4-7-7 4.6-.6 6.4-2.4 7-7z" fill="currentColor" stroke="none"/>',
  clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
  cal: '<rect x="3.5" y="5" width="17" height="15" rx="3.5"/><path d="M3.5 10h17M8 3v4M16 3v4"/>',
  play: '<path d="M8 5.8v12.4a.8.8 0 001.2.7l10-6.2a.8.8 0 000-1.4l-10-6.2A.8.8 0 008 5.8z" fill="currentColor" stroke="none"/>',
  pause: '<path d="M8.5 6v12M15.5 6v12" stroke-width="2.6"/>',
  faceid: '<path d="M4 8V6.5A2.5 2.5 0 016.5 4H8M16 4h1.5A2.5 2.5 0 0120 6.5V8M20 16v1.5a2.5 2.5 0 01-2.5 2.5H16M8 20H6.5A2.5 2.5 0 014 17.5V16M9 9.5v1.5M15 9.5v1.5M12.3 9.5v3.8h-1M9.2 15.6c1.7 1.2 3.9 1.2 5.6 0"/>',
  sliders: '<path d="M4 7h9M17 7h3M4 17h3M11 17h9"/><circle cx="15" cy="7" r="2.2"/><circle cx="9" cy="17" r="2.2"/>',
  qr: '<rect x="4" y="4" width="6" height="6" rx="1.2"/><rect x="14" y="4" width="6" height="6" rx="1.2"/><rect x="4" y="14" width="6" height="6" rx="1.2"/><path d="M14 14h2v2M20 14v.01M18 18h2v2M14 20h.01M16.5 18.5v1.5"/>',
  shield: '<path d="M12 3.5l7 2.6v5.4c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6.1z"/><path d="M9 12l2.2 2.2L15.5 10"/>',
  bolt: '<path d="M13 3L5 13.5h6L10 21l8-10.5h-6z"/>',
  file: '<path d="M6.5 3.5h7l4 4V19a1.5 1.5 0 01-1.5 1.5H6.5A1.5 1.5 0 015 19V5a1.5 1.5 0 011.5-1.5z"/><path d="M13.5 3.5V8h4"/>',
  filediff: '<path d="M6.5 3.5h7l4 4V19a1.5 1.5 0 01-1.5 1.5H6.5A1.5 1.5 0 015 19V5a1.5 1.5 0 011.5-1.5z"/><path d="M11 9v5M8.5 11.5h5M8.5 17h5"/>',
  refresh: '<path d="M19.5 12a7.5 7.5 0 11-2.2-5.3M19.5 4.5v4h-4"/>',
  more: '<circle cx="5.5" cy="12" r="1.7" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.7" fill="currentColor" stroke="none"/><circle cx="18.5" cy="12" r="1.7" fill="currentColor" stroke="none"/>',
  lock: '<rect x="5" y="10.5" width="14" height="10" rx="2.8"/><path d="M8 10.5V8a4 4 0 018 0v2.5"/>',
  photo: '<rect x="3.5" y="5" width="17" height="14" rx="3.5"/><circle cx="9" cy="10" r="1.8"/><path d="M20.5 15.5l-5-4.5-8.5 8"/>',
  camera: '<path d="M4 8.5a2 2 0 012-2h2l1.5-2h5l1.5 2h2a2 2 0 012 2V17a2 2 0 01-2 2H6a2 2 0 01-2-2z"/><circle cx="12" cy="12.5" r="3.5"/>',
  mic: '<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M6 11.5a6 6 0 0012 0M12 17.5v3"/>',
  bell: '<path d="M6 16.5V11a6 6 0 0112 0v5.5l1.5 2h-15z"/><path d="M10 20.5a2 2 0 004 0"/>',
  layers: '<path d="M12 4l8.5 4.5L12 13 3.5 8.5z"/><path d="M3.5 12.5L12 17l8.5-4.5M3.5 16.5L12 21l8.5-4.5"/>',
  gauge: '<path d="M4.2 17.5a8.5 8.5 0 1115.6 0"/><path d="M12 13.5l4-4.5"/><circle cx="12" cy="14" r="1.4" fill="currentColor" stroke="none"/>',
  inbox: '<path d="M3.5 13.5l2.6-7.2A2 2 0 018 5h8a2 2 0 011.9 1.3l2.6 7.2V18a2 2 0 01-2 2h-13a2 2 0 01-2-2z"/><path d="M3.5 13.5h5l1.5 2.5h4l1.5-2.5h5"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>',
  person: '<circle cx="12" cy="8.5" r="3.5"/><path d="M5 20c1-3.5 3.8-5.5 7-5.5s6 2 7 5.5"/>',
  link: '<path d="M10 14a4 4 0 005.7 0l3-3a4 4 0 00-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 00-5.7 0l-3 3a4 4 0 005.7 5.7l1-1"/>',
  wifi: '<path d="M2.5 9a14 14 0 0119 0M5.5 12.5a9.5 9.5 0 0113 0M8.5 16a5 5 0 017 0"/><circle cx="12" cy="19.3" r="1.2" fill="currentColor" stroke="none"/>',
  net: '<circle cx="6" cy="6" r="1.6"/><circle cx="12" cy="6" r="1.6"/><circle cx="18" cy="6" r="1.6"/><circle cx="6" cy="12" r="1.6" fill="currentColor"/><circle cx="12" cy="12" r="1.6" fill="currentColor"/><circle cx="18" cy="12" r="1.6" fill="currentColor"/><circle cx="6" cy="18" r="1.6"/><circle cx="12" cy="18" r="1.6" fill="currentColor"/><circle cx="18" cy="18" r="1.6"/>',
  moon: '<path d="M19.5 14.5A8 8 0 019.5 4.5a8 8 0 1010 10z"/>',
  warn: '<path d="M10.3 4.6L2.9 17.5A2 2 0 004.6 20.5h14.8a2 2 0 001.7-3L13.7 4.6a2 2 0 00-3.4 0z"/><path d="M12 10v4M12 17h.01"/>',
  hour: '<path d="M7 3.5h10M7 20.5h10M8 3.5c0 5 8 5 8 8.5s-8 3.5-8 8.5M16 3.5c0 5-8 5-8 8.5s8 3.5 8 8.5"/>',
  menu: '<path d="M4 7h16M4 12h16M4 17h16"/>',
  branch: '<circle cx="6.5" cy="5.5" r="2"/><circle cx="6.5" cy="18.5" r="2"/><circle cx="17.5" cy="7.5" r="2"/><path d="M6.5 7.5v9M17.5 9.5c0 4-5 3.5-10 7"/>',
  test: '<path d="M9 3.5h6M10 3.5v6L5 18.5a1.5 1.5 0 001.3 2h11.4a1.5 1.5 0 001.3-2l-5-9v-6"/><path d="M7.5 14.5h9"/>',
  pen: '<path d="M4 20l4.2-1 10.3-10.3a2 2 0 000-2.8l-.4-.4a2 2 0 00-2.8 0L5 15.8z"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
  torch: '<path d="M8 3.5h8v4l-2 3V20a1 1 0 01-1 1h-2a1 1 0 01-1-1v-9.5l-2-3z"/><path d="M12 13v2"/>',
  retry: '<path d="M4.5 12a7.5 7.5 0 0112.8-5.3L19.5 9M19.5 4.5V9H15M19.5 12a7.5 7.5 0 01-12.8 5.3L4.5 15M4.5 19.5V15H9"/>',
  globe: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c2.5 2.5 3.5 5.5 3.5 8.5s-1 6-3.5 8.5c-2.5-2.5-3.5-5.5-3.5-8.5s1-6 3.5-8.5z"/>',
  send: '<path d="M4 12l16-8-6 16-2.5-6.5z"/>',
  star: '<path d="M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.7L12 16.8l-5.1 2.7 1-5.7-4.1-4 5.7-.8z"/>',
  'star-on': '<path d="M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.7L12 16.8l-5.1 2.7 1-5.7-4.1-4 5.7-.8z" fill="currentColor"/>',
  flag: '<path d="M6 21V4M6 4.5h11.5l-2.2 4 2.2 4H6"/>',
  'flag-on': '<path d="M6 21V4"/><path d="M6 4.5h11.5l-2.2 4 2.2 4H6z" fill="currentColor"/>',
} as const;

export type IconName = keyof typeof P;

/** An icon of the drawings: `size` points square, stroked in `color` (1.8 wide unless `weight`). */
export const Icon = memo(function Icon({ name, size = 24, color, weight = 1.8 }: { name: IconName; size?: number; color: string; weight?: number }) {
  const xml = `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${weight}" stroke-linecap="round" stroke-linejoin="round">${P[name]}</svg>`;
  return <SvgXml xml={xml} width={size} height={size} color={color} />;
});

/** A Mac mini, a laptop or another computer, by its name. */
export function computerIcon(name: string): IconName {
  return /mini|studio/i.test(name) ? 'mini' : /book|laptop|dizüstü/i.test(name) ? 'laptop' : 'desktop';
}
