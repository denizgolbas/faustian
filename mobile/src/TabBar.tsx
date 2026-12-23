// The tab bar of the drawings (telefon.css .tb, telefon.js): five areas, an icon over a word, the
// area on screen in ember, a count of what waits on an icon. The five tabs are always drawn in the
// same order; one whose screen is not in this build yet is drawn dim and does nothing.
import type { ReactNode } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import type { BottomTabBarProps } from 'expo-router/tabs';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { C, z } from './theme';
import { U } from './words';

export type TabName = 'index' | 'projeler' | 'isler' | 'hesaplar' | 'diger';

/** The route file of each tab in src/app/(tabs)/, in the bar's order. */
export const TABS: { name: TabName; label: string; icon: (color: string) => ReactNode }[] = [
  { name: 'index', label: U.tabs.now, icon: (c) => <NowIcon color={c} /> },
  { name: 'projeler', label: U.tabs.projects, icon: (c) => <ProjectsIcon color={c} /> },
  { name: 'isler', label: U.tabs.jobs, icon: (c) => <JobsIcon color={c} /> },
  { name: 'hesaplar', label: U.tabs.accounts, icon: (c) => <AccountsIcon color={c} /> },
  { name: 'diger', label: U.tabs.more, icon: (c) => <MoreIcon color={c} /> },
];

export function TabBar({ state, emitter, navigateToTab, badges }: BottomTabBarProps & { badges?: Partial<Record<TabName, number>> }) {
  const insets = useSafeAreaInsets();
  const current = state.routes[state.index]?.name;
  return (
    <View style={[b.bar, { paddingBottom: Math.max(insets.bottom, z(10)) }]}>
      {TABS.map((tab) => {
        const route = state.routes.find((r) => r.name === tab.name);
        const on = current === tab.name;
        const color = on ? C.ember : C.tx3;
        const count = badges?.[tab.name] || 0;
        return (
          <Pressable
            key={tab.name}
            testID={`tab-${tab.name}`}
            accessibilityRole="tab"
            accessibilityState={{ selected: on, disabled: !route }}
            accessibilityLabel={count ? `${tab.label}, ${count}` : tab.label}
            disabled={!route}
            style={[b.tab, !route && { opacity: 0.45 }]}
            onPress={() => {
              if (!route) { return; }
              const event = emitter.emit({ type: 'tabPress', target: route.key, canPreventDefault: true });
              if (!on && !event.defaultPrevented) { navigateToTab(route.key); }
            }}
          >
            <View style={b.icon}>
              {tab.icon(color)}
              {count ? <Text style={b.badge}>{count > 99 ? '99+' : count}</Text> : null}
            </View>
            <Text style={[b.label, { color }]} numberOfLines={1}>{tab.label}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}

// The icons of telefon.js, drawn with views on a 24-point grid (no SVG library in the app).
const U24 = z(24) / 24;
const u = (n: number) => n * U24;
const SW = u(1.7);

function Box({ x, y, w, h, r = 0, color, fill, opacity }: { x: number; y: number; w: number; h: number; r?: number; color: string; fill?: boolean; opacity?: number }) {
  return <View style={{ position: 'absolute', left: u(x) - SW / 2, top: u(y) - SW / 2, width: u(w) + SW, height: u(h) + SW, borderRadius: u(r) + SW / 2, borderWidth: fill ? 0 : SW, borderColor: color, backgroundColor: fill ? color : 'transparent', opacity }} />;
}
function Line({ x1, y1, x2, y2, color }: { x1: number; y1: number; x2: number; y2: number; color: string }) {
  const len = Math.hypot(u(x2 - x1), u(y2 - y1));
  const angle = Math.atan2(y2 - y1, x2 - x1);
  const cx = u((x1 + x2) / 2);
  const cy = u((y1 + y2) / 2);
  return <View style={{ position: 'absolute', left: cx - (len + SW) / 2, top: cy - SW / 2, width: len + SW, height: SW, borderRadius: SW / 2, backgroundColor: color, transform: [{ rotate: `${angle}rad` }] }} />;
}

function NowIcon({ color }: { color: string }) {
  return <><Box x={3.5} y={3.5} w={17} h={17} r={8.5} color={color} /><Line x1={12} y1={7.5} x2={12} y2={12} color={color} /><Line x1={12} y1={12} x2={15} y2={14} color={color} /></>;
}
function ProjectsIcon({ color }: { color: string }) {
  return (
    <>
      <Box x={3.5} y={3.5} w={7} h={6} r={1.5} color={color} />
      <Box x={13.5} y={9} w={7} h={5} r={1.5} color={color} />
      <Box x={13.5} y={16} w={7} h={5} r={1.5} color={color} />
      <Line x1={7} y1={9.5} x2={7} y2={18.5} color={color} />
      <Line x1={7} y1={18.5} x2={13.5} y2={18.5} color={color} />
      <Line x1={7} y1={11.5} x2={13.5} y2={11.5} color={color} />
    </>
  );
}
function JobsIcon({ color }: { color: string }) {
  return (
    <>
      <Box x={3.5} y={5} w={17} h={15} r={2.5} color={color} />
      <Line x1={3.5} y1={10} x2={20.5} y2={10} color={color} />
      <Line x1={8} y1={3} x2={8} y2={7} color={color} />
      <Line x1={16} y1={3} x2={16} y2={7} color={color} />
    </>
  );
}
function AccountsIcon({ color }: { color: string }) {
  return (
    <>
      <Box x={3.5} y={3.5} w={17} h={17} r={8.5} color={color} />
      <View style={{ position: 'absolute', left: u(12), top: u(3.5), width: u(8.5), height: u(8.5), borderTopRightRadius: u(8.5), backgroundColor: color, opacity: 0.55 }} />
    </>
  );
}
function MoreIcon({ color }: { color: string }) {
  return <>{[5.5, 12, 18.5].map((x) => <Box key={x} x={x - 1.6} y={10.4} w={3.2} h={3.2} r={1.6} color={color} />)}</>;
}

const b = StyleSheet.create({
  bar: { flexDirection: 'row', justifyContent: 'space-around', paddingTop: z(8), paddingHorizontal: z(18), backgroundColor: C.tabBar, borderTopWidth: StyleSheet.hairlineWidth, borderTopColor: C.line2 },
  tab: { width: z(60), alignItems: 'center', gap: z(3) },
  icon: { width: z(24), height: z(24) },
  label: { fontSize: z(10) },
  badge: { position: 'absolute', top: -z(4), right: -z(8), minWidth: z(14), textAlign: 'center', overflow: 'hidden', fontSize: z(9), fontWeight: '700', color: C.waitInk, backgroundColor: C.ember, borderRadius: z(7), paddingHorizontal: z(4) },
});
