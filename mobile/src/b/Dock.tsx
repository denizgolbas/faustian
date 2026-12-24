// The bottom of every tab (b.css .dock, .live, .fade): the floating glass tab bar with its four
// tabs, the separate "+" for a new agent, and above them the live strip ("3 ajan çalışıyor"), the
// same on every tab. The screen fades into the background behind them.
import { router } from 'expo-router';
import type { BottomTabBarProps } from 'expo-router/tabs';
import { Pressable, Text, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import * as Haptics from 'expo-haptics';
import { fill } from '../i18n';
import type { ChatSummary } from '../link/connection';
import { nowGroups } from '../now/model';
import { useLink } from '../state';
import { Avatar } from './Avatar';
import { Icon, type IconName } from './Icon';
import { Dot, Glass } from './parts';
import { usePalette } from './tokens';
import { B } from './words';

export type TabName = 'index' | 'projeler' | 'isler' | 'hesaplar';

/** The tabs in the bar's order: the route file in src/app/(tabs)/, its word and its icon. */
export const TABS: { name: TabName; label: string; icon: IconName }[] = [
  { name: 'index', label: B.tabs.now, icon: 'inbox' },
  { name: 'projeler', label: B.tabs.projects, icon: 'layers' },
  { name: 'isler', label: B.tabs.jobs, icon: 'cal' },
  { name: 'hesaplar', label: B.tabs.accounts, icon: 'gauge' },
];

const BAR = 64;
const STRIP = 58;
const GAP = 12;

/** How far above the screen's bottom the tab bar floats. */
function barBottom(insetBottom: number) {
  return Math.max(insetBottom - 12, 12);
}

/** The agents at work on the computer being looked at, the latest first (an agent's helpers folded). */
export function useRunning(): ChatSummary[] {
  return useAtWork().running;
}

/** The agents at work, and those their agents started that work with them (counted, not listed). */
export function useAtWork(): { running: ChatSummary[]; helpers: number } {
  const link = useLink();
  // Out of reach, the last list is old news: nobody is known to be at work.
  if (link.status !== 'online') { return { running: [], helpers: 0 }; }
  const g = nowGroups(link.chats);
  return { running: g.running, helpers: g.helpers.length };
}

/**
 * The room a tab's scrolling content leaves at its bottom, so its last card clears the tab bar
 * and the live strip.
 */
export function useDockInset(): number {
  const insets = useSafeAreaInsets();
  const running = useRunning().length > 0;
  return barBottom(insets.bottom) + BAR + (running ? GAP + STRIP : 0) + 24;
}

export function Dock({ state, emitter, navigateToTab, badges }: BottomTabBarProps & { badges?: Partial<Record<TabName, number>> }) {
  const p = usePalette();
  const insets = useSafeAreaInsets();
  const bottom = barBottom(insets.bottom);
  const { running, helpers } = useAtWork();
  const current = state.routes[state.index]?.name;
  return (
    <View pointerEvents="box-none" style={{ position: 'absolute', left: 0, right: 0, bottom: 0 }}>
      <View pointerEvents="none" style={{ position: 'absolute', left: 0, right: 0, bottom: 0, height: bottom + BAR + (running.length ? GAP + STRIP : 0) + 60, backgroundImage: `linear-gradient(to bottom, ${p.bg}00, ${p.bg} 48%)` }} />
      {running.length ? <LiveStrip running={running} helpers={helpers} style={{ marginBottom: GAP }} /> : null}
      <View pointerEvents="box-none" style={{ flexDirection: 'row', gap: 10, alignItems: 'center', marginHorizontal: 16, marginBottom: bottom }}>
        <Glass radius={BAR / 2} style={{ flex: 1, height: BAR }}>
          <View style={{ flex: 1, flexDirection: 'row', padding: 4 }}>
            {TABS.map((tab) => {
              const route = state.routes.find((r) => r.name === tab.name);
              const on = current === tab.name;
              const color = on ? p.emberTx : p.tx;
              const count = badges?.[tab.name] || 0;
              return (
                <Pressable
                  key={tab.name}
                  testID={`tab-${tab.name}`}
                  accessibilityRole="tab"
                  accessibilityState={{ selected: on, disabled: !route }}
                  accessibilityLabel={count ? `${tab.label}, ${count}` : tab.label}
                  disabled={!route}
                  onPress={() => {
                    if (!route) { return; }
                    const event = emitter.emit({ type: 'tabPress', target: route.key, canPreventDefault: true });
                    if (!on && !event.defaultPrevented) { Haptics.selectionAsync().catch(() => {}); navigateToTab(route.key); }
                  }}
                  style={{ flex: 1, alignItems: 'center', justifyContent: 'center', gap: 2, borderRadius: 28, backgroundColor: on ? p.hair : 'transparent', opacity: route ? 1 : 0.4 }}
                >
                  <Icon name={tab.icon} size={26} color={color} weight={on ? 2 : 1.8} />
                  <Text numberOfLines={1} style={{ fontSize: 11.5, lineHeight: 14, fontWeight: '600', color }}>{tab.label}</Text>
                  {count ? (
                    <View style={{ position: 'absolute', top: 4, left: '50%', marginLeft: 6, minWidth: 18, height: 18, paddingHorizontal: 5, borderRadius: 9, backgroundColor: '#ff6a3d', alignItems: 'center', justifyContent: 'center' }}>
                      <Text style={{ fontSize: 11, fontWeight: '700', color: '#1c0903', fontFamily: 'ui-rounded' }}>{count > 99 ? '99+' : count}</Text>
                    </View>
                  ) : null}
                </Pressable>
              );
            })}
          </View>
        </Glass>
        <Pressable testID="new-agent" accessibilityRole="button" accessibilityLabel={B.tabs.newAgent} onPress={() => router.push('/new')} style={({ pressed }) => pressed && { opacity: 0.75 }}>
          <Glass radius={BAR / 2} style={{ width: BAR, height: BAR, alignItems: 'center', justifyContent: 'center' }}>
            <Icon name="plus" size={28} color={p.tx} weight={2} />
          </Glass>
        </Pressable>
      </View>
    </View>
  );
}

/** The live strip (b.css .live): who works, how many, and the latest one's task; opens its chat. */
export function LiveStrip({ running, helpers = 0, style }: { running: ChatSummary[]; helpers?: number; style?: object }) {
  const p = usePalette();
  const first = running[0];
  // A job's run is named after the job and titled "⏱ <job>": the name once is enough.
  const bare = (first?.title || '').replace(/^[^\p{L}\p{N}]+/u, '');
  const what = first ? [first.nickname, bare && bare !== first.nickname ? first.title : ''].filter(Boolean).join(' · ') : '';
  return (
    <Pressable
      testID="live-strip"
      accessibilityRole="button"
      accessibilityHint={B.live.open}
      onPress={() => first && router.push({ pathname: '/chat/[key]', params: { key: first.key, title: first.nickname } })}
      style={({ pressed }) => [{ marginHorizontal: 16 }, style, pressed && { opacity: 0.85 }]}
    >
      <Glass radius={STRIP / 2} style={{ height: STRIP, flexDirection: 'row', alignItems: 'center', gap: 12, paddingLeft: 10, paddingRight: 16 }}>
        <View style={{ flexDirection: 'row' }}>
          {running.slice(0, 3).map((c, i) => (
            <View key={c.key} style={{ marginLeft: i ? -7 : 0 }}>
              <Avatar name={c.nickname} color={c.color} size="s" ring={p.dark ? '#222226' : '#ffffff'} />
            </View>
          ))}
        </View>
        <View style={{ flex: 1, minWidth: 0 }}>
          <Text numberOfLines={1} style={{ fontSize: 16, lineHeight: 20, fontWeight: '600', color: p.tx }}>{[running.length === 1 ? B.live.one : fill(B.live.many, String(running.length)), helpers ? fill(B.live.helpers, String(helpers)) : ''].filter(Boolean).join(' · ')}</Text>
          <Text numberOfLines={1} style={{ fontSize: 14, lineHeight: 18, color: p.tx2 }}>{what}</Text>
        </View>
        <Dot color={p.ok} pulse size={10} />
      </Glass>
    </Pressable>
  );
}
