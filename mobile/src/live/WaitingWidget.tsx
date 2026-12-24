// The "Seni bekliyor" widget (direction B, island board): on the Home Screen, how many things wait
// for the user and the first of them (an agent's permission or question, a review, a stopped
// agent); on the Lock Screen, the count. The app sends what it shows (live/model.ts waitingProps),
// with the words already in the phone's language; a tap opens Şimdi, or the chat on a row.
//
// The function marked 'widget' runs in the widget's own small runtime: it sees only its props and
// the environment, so every colour and helper is declared inside it (expo-widgets docs).
import { HStack, Image, Link, RoundedRectangle, Spacer, Text, VStack, ZStack, AccessoryWidgetBackground } from '@expo/ui/swift-ui';
import { containerBackground, font, foregroundStyle, frame, lineLimit, opacity, padding, widgetURL } from '@expo/ui/swift-ui/modifiers';
import { createWidget, type WidgetEnvironment } from 'expo-widgets';

export interface WaitingRow {
  initial: string;
  /** "Deli Recep" (the small widget has room for the name only). */
  name: string;
  color: string;
  /** "Deli Recep · izin" */
  text: string;
  /** "2 dk", at the entry's time. */
  ago: string;
  url: string;
}

export interface WaitingProps {
  title: string;
  count: number;
  rows: WaitingRow[];
  /** Shown when nothing waits. */
  empty: string;
  /** The Lock Screen's line: "3 şey seni bekliyor". */
  inline: string;
  url: string;
}

const WaitingWidget = (props: WaitingProps, env: WidgetEnvironment) => {
  'widget';
  const dark = env.colorScheme !== 'light';
  const tx = dark ? '#f5f5f7' : '#16151a';
  const tx2 = dark ? '#a7a7b0' : '#5f5e66';
  const bg = dark ? '#151518' : '#ffffff';
  const ember = dark ? '#ff8a5c' : '#c8461c';
  const rows = props.rows || [];
  const count = props.count || 0;
  const family = env.widgetFamily || 'systemMedium';

  if (family === 'accessoryInline') {
    return <Text modifiers={[widgetURL(props.url)]}>{props.inline}</Text>;
  }
  if (family === 'accessoryCircular') {
    return (
      <ZStack modifiers={[containerBackground('#00000000', 'widget'), widgetURL(props.url)]}>
        <AccessoryWidgetBackground />
        <VStack spacing={0}>
          <Image systemName="hand.raised.fill" size={13} />
          <Text modifiers={[font({ size: 24, weight: 'bold', design: 'rounded' })]}>{String(count)}</Text>
        </VStack>
      </ZStack>
    );
  }
  if (family === 'accessoryRectangular') {
    return (
      <VStack alignment="leading" spacing={1} modifiers={[containerBackground('#00000000', 'widget'), widgetURL(rows[0] ? rows[0].url : props.url), frame({ maxWidth: 400, alignment: 'leading' })]}>
        <HStack spacing={4}>
          <Image systemName="hand.raised.fill" size={12} />
          <Text modifiers={[font({ size: 15, weight: 'semibold' })]}>{props.title}</Text>
          <Spacer />
          <Text modifiers={[font({ size: 17, weight: 'bold', design: 'rounded' })]}>{String(count)}</Text>
        </HStack>
        {rows.length ? rows.slice(0, 2).map((r, i) => (
          <Text key={`r${i}`} modifiers={[font({ size: 13 }), lineLimit(1)]}>{r.text}</Text>
        )) : <Text modifiers={[font({ size: 13 }), lineLimit(1)]}>{props.empty}</Text>}
      </VStack>
    );
  }

  const avatar = (r: WaitingRow, size: number) => (
    <ZStack modifiers={[frame({ width: size, height: size })]}>
      <RoundedRectangle cornerRadius={size * 0.3} modifiers={[foregroundStyle(r.color), opacity(0.22)]} />
      <Text modifiers={[font({ size: size * 0.48, weight: 'bold', design: 'rounded' }), foregroundStyle(r.color)]}>{r.initial}</Text>
    </ZStack>
  );
  const header = (
    <HStack spacing={8}>
      <Image systemName="hand.raised.fill" size={15} color={ember} />
      <Text modifiers={[font({ size: 16, weight: 'semibold' }), foregroundStyle(tx), lineLimit(1)]}>{props.title}</Text>
      <Spacer />
      <Text modifiers={[font({ size: 30, weight: 'bold', design: 'rounded' }), foregroundStyle(count ? ember : tx2)]}>{String(count)}</Text>
    </HStack>
  );

  if (family === 'systemSmall') {
    return (
      <VStack alignment="leading" spacing={6} modifiers={[containerBackground(bg, 'widget'), widgetURL(rows[0] ? rows[0].url : props.url), frame({ maxWidth: 400, maxHeight: 400, alignment: 'topLeading' })]}>
        <HStack spacing={6}>
          <Image systemName="hand.raised.fill" size={15} color={ember} />
          <Spacer />
          <Text modifiers={[font({ size: 30, weight: 'bold', design: 'rounded' }), foregroundStyle(count ? ember : tx2)]}>{String(count)}</Text>
        </HStack>
        <Text modifiers={[font({ size: 15, weight: 'semibold' }), foregroundStyle(tx), lineLimit(1)]}>{props.title}</Text>
        <Spacer />
        {rows.length ? rows.slice(0, 2).map((r, i) => (
          <HStack key={`s${i}`} spacing={7}>
            {avatar(r, 22)}
            <Text modifiers={[font({ size: 14 }), foregroundStyle(tx), lineLimit(1)]}>{r.name}</Text>
          </HStack>
        )) : <Text modifiers={[font({ size: 14 }), foregroundStyle(tx2), lineLimit(2)]}>{props.empty}</Text>}
      </VStack>
    );
  }

  return (
    <VStack alignment="leading" spacing={10} modifiers={[containerBackground(bg, 'widget'), widgetURL(props.url), frame({ maxWidth: 800, maxHeight: 400, alignment: 'topLeading' })]}>
      {header}
      {rows.length ? rows.slice(0, 3).map((r, i) => (
        <Link key={`m${i}`} destination={r.url}>
          <HStack spacing={10}>
            {avatar(r, 28)}
            <Text modifiers={[font({ size: 16 }), foregroundStyle(tx), lineLimit(1)]}>{r.text}</Text>
            <Spacer />
            <Text modifiers={[font({ size: 13 }), foregroundStyle(tx2)]}>{r.ago}</Text>
          </HStack>
        </Link>
      )) : (
        <VStack alignment="leading" modifiers={[padding({ top: 6 })]}>
          <Text modifiers={[font({ size: 16 }), foregroundStyle(tx2)]}>{props.empty}</Text>
        </VStack>
      )}
      <Spacer />
    </VStack>
  );
};

export default createWidget<WaitingProps>('FaustianWaiting', WaitingWidget, { title: 'Faustian', count: 0, rows: [], empty: '', inline: '', url: 'faustian:///' });
