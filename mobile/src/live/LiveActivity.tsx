// The Live Activity (direction B: the lock screen's project card and the Dynamic Island): what is
// going on on the computer while the phone is locked or in another app. One activity at a time, in
// one of three moods (live/model.ts liveProps chooses): an agent waits for the user, a project is
// under way, or agents are working. The app starts it in the foreground and updates it while the
// link is alive; a tap opens the chat or the project.
//
// As in every 'widget' function, colours and helpers are declared inside it.
import { Capsule, Gauge, HStack, Image, RoundedRectangle, Spacer, Text, VStack, ZStack } from '@expo/ui/swift-ui';
import { activityBackgroundTint, fixedSize, font, foregroundStyle, frame, gaugeStyle, lineLimit, opacity, padding, tint, widgetURL } from '@expo/ui/swift-ui/modifiers';
import { createLiveActivity, type LiveActivityEnvironment } from 'expo-widgets';

export interface LiveProps {
  /** wait: an agent waits for the user; project: a project is under way; run: agents are working. */
  mode: 'wait' | 'project' | 'run';
  /** The agent's initial and colour; '' for the app's own mark (a project, several agents). */
  initial: string;
  color: string;
  /** "Deli Recep izin istiyor", "Saha satış v2", "3 ajan çalışıyor". */
  title: string;
  /** "npm install zustand", "makierp · Rapor filtreleri". */
  sub: string;
  /** The number on the right: "%58", "3". */
  big: string;
  /** Next to it, dim: "ajan", "". */
  small: string;
  /** 0 to 100; -1 for no bar. */
  percent: number;
  /** One share per step (0 to 1), drawn as segments instead of the bar. */
  segs: number[];
  /** Under the bar: "2. adım · 3 ajan birlikte" and "1 inceleme". */
  left: string;
  right: string;
  /** The compact island's right side: "3", "%58", "1". */
  compact: string;
  /** Shown when the content is old (the link was lost). */
  stale: string;
  /** What a tap opens: the waiting chat, the project, the working agent's chat or Şimdi. */
  url: string;
}

const FaustianLive = (props: LiveProps, env: LiveActivityEnvironment) => {
  'widget';
  const ok = '#3ddc97';
  const ember = '#ff8a5c';
  const tx = '#f5f5f7';
  const tx2 = 'rgba(255,255,255,0.62)';
  const track = 'rgba(255,255,255,0.16)';
  const accent = props.mode === 'wait' ? ember : ok;
  const old = !!env.isStale;
  const segs = props.segs || [];

  const avatar = (size: number) => (props.initial ? (
    <ZStack modifiers={[frame({ width: size, height: size })]}>
      <RoundedRectangle cornerRadius={size * 0.32} modifiers={[foregroundStyle(props.color || accent), opacity(0.25)]} />
      <Text modifiers={[font({ size: size * 0.46, weight: 'bold', design: 'rounded' }), foregroundStyle(props.color || accent)]}>{props.initial}</Text>
    </ZStack>
  ) : (
    <ZStack modifiers={[frame({ width: size, height: size })]}>
      <RoundedRectangle cornerRadius={size * 0.32} modifiers={[foregroundStyle(accent), opacity(0.22)]} />
      <Image systemName={props.mode === 'project' ? 'square.stack.3d.up.fill' : 'sparkles'} size={size * 0.5} color={accent} />
    </ZStack>
  ));

  const bar = segs.length ? (
    <HStack spacing={4}>
      {segs.map((s, i) => (
        <ZStack key={`g${i}`} modifiers={[frame({ maxWidth: 400, minHeight: 6, maxHeight: 6 })]}>
          <Capsule modifiers={[foregroundStyle(s >= 1 ? ok : track)]} />
          {s > 0 && s < 1 ? <Capsule modifiers={[foregroundStyle(ok), opacity(0.55)]} /> : null}
        </ZStack>
      ))}
    </HStack>
  ) : props.percent >= 0 ? (
    <Gauge value={Math.min(props.percent, 100) / 100} modifiers={[gaugeStyle('linearCapacity'), tint(accent)]} />
  ) : null;

  const footer = props.left || props.right || old ? (
    <HStack>
      <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2), lineLimit(1)]}>{old ? props.stale : props.left}</Text>
      <Spacer />
      <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2), lineLimit(1)]}>{props.right}</Text>
    </HStack>
  ) : null;

  const number = (size: number) => (
    <HStack spacing={3} alignment="firstTextBaseline">
      <Text modifiers={[font({ size, weight: 'bold', design: 'rounded' }), foregroundStyle(props.mode === 'wait' ? ember : tx), lineLimit(1), fixedSize()]}>{props.big}</Text>
      {props.small ? <Text modifiers={[font({ size: size * 0.62, weight: 'semibold', design: 'rounded' }), foregroundStyle(tx2), lineLimit(1), fixedSize()]}>{props.small}</Text> : null}
    </HStack>
  );

  return {
    banner: (
      <VStack alignment="leading" spacing={12} modifiers={[padding({ all: 18 }), activityBackgroundTint('#141417'), opacity(old ? 0.7 : 1), widgetURL(props.url)]}>
        <HStack spacing={12}>
          {avatar(30)}
          <VStack alignment="leading" spacing={1}>
            <Text modifiers={[font({ size: 17, weight: 'semibold' }), foregroundStyle(tx), lineLimit(1)]}>{props.title}</Text>
            {props.sub ? <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2), lineLimit(1)]}>{props.sub}</Text> : null}
          </VStack>
          <Spacer />
          {number(24)}
        </HStack>
        {bar}
        {footer}
      </VStack>
    ),
    compactLeading: props.initial ? (
      <ZStack modifiers={[frame({ width: 22, height: 22 })]}>
        <RoundedRectangle cornerRadius={7} modifiers={[foregroundStyle(props.color || accent), opacity(0.3)]} />
        <Text modifiers={[font({ size: 12, weight: 'bold', design: 'rounded' }), foregroundStyle(props.color || accent)]}>{props.initial}</Text>
      </ZStack>
    ) : <Image systemName={props.mode === 'project' ? 'square.stack.3d.up.fill' : 'sparkles'} size={14} color={accent} />,
    compactTrailing: <Text modifiers={[font({ size: 14, weight: 'bold', design: 'rounded' }), foregroundStyle(accent)]}>{props.compact}</Text>,
    minimal: <Text modifiers={[font({ size: 13, weight: 'bold', design: 'rounded' }), foregroundStyle(accent)]}>{props.compact}</Text>,
    expandedLeading: (
      <VStack modifiers={[padding({ leading: 6, top: 6 })]}>{avatar(44)}</VStack>
    ),
    expandedCenter: (
      <VStack alignment="leading" spacing={1} modifiers={[frame({ maxWidth: 400, alignment: 'leading' }), padding({ top: 6 }), widgetURL(props.url)]}>
        <Text modifiers={[font({ size: 17, weight: 'semibold' }), foregroundStyle(tx), lineLimit(1)]}>{props.title}</Text>
        {props.sub ? <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2), lineLimit(1)]}>{props.sub}</Text> : null}
      </VStack>
    ),
    expandedTrailing: (
      <VStack modifiers={[padding({ trailing: 6, top: 10 })]}>{number(24)}</VStack>
    ),
    expandedBottom: (
      <VStack alignment="leading" spacing={8} modifiers={[padding({ horizontal: 6, top: 8 })]}>
        {bar}
        {footer}
      </VStack>
    ),
  };
};

export default createLiveActivity<LiveProps>('FaustianLive', FaustianLive);
