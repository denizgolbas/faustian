// The accounts widget (direction B, island board): how full each account on the computer is. Small
// shows the fullest account as a ring ("Claude İş · %64 · 5 saatlik"), medium up to four accounts
// with a bar each, and the Lock Screen the fullest one as a gauge. The app sends the numbers and
// words (live/model.ts accountsProps); a tap opens Hesaplar.
//
// As in every 'widget' function, colours and helpers are declared inside it.
import { AccessoryWidgetBackground, Gauge, HStack, Spacer, Text, VStack, ZStack } from '@expo/ui/swift-ui';
import { containerBackground, font, foregroundStyle, frame, gaugeStyle, lineLimit, scaleEffect, tint, widgetURL } from '@expo/ui/swift-ui/modifiers';
import { createWidget, type WidgetEnvironment } from 'expo-widgets';

export interface AccountRow {
  /** "Claude Work" */
  name: string;
  color: string;
  /** 0 to 100. */
  percent: number;
  /** "%64" or "64%". */
  pct: string;
  /** Which limit the percent is: "5 saatlik". */
  window: string;
}

export interface AccountsProps {
  title: string;
  rows: AccountRow[];
  empty: string;
  url: string;
}

const AccountsWidget = (props: AccountsProps, env: WidgetEnvironment) => {
  'widget';
  const dark = env.colorScheme !== 'light';
  const tx = dark ? '#f5f5f7' : '#16151a';
  const tx2 = dark ? '#a7a7b0' : '#5f5e66';
  const bg = dark ? '#151518' : '#ffffff';
  const red = dark ? '#ff6b6b' : '#d33a3a';
  const amber = dark ? '#ffb547' : '#b36d00';
  const rows = props.rows || [];
  const top = rows[0];
  const family = env.widgetFamily || 'systemMedium';
  // The bar's colour: the account's own, amber from 80%, red when full.
  const colorOf = (r: AccountRow) => (r.percent >= 100 ? red : r.percent >= 80 ? amber : r.color);

  if (family === 'accessoryCircular') {
    return (
      <ZStack modifiers={[containerBackground('#00000000', 'widget'), widgetURL(props.url)]}>
        <AccessoryWidgetBackground />
        {top ? (
          <Gauge value={Math.min(top.percent, 100) / 100} modifiers={[gaugeStyle('circularCapacity')]} currentValueLabel={<Text modifiers={[font({ size: 13, weight: 'bold', design: 'rounded' })]}>{top.pct}</Text>} />
        ) : <Text>–</Text>}
      </ZStack>
    );
  }
  if (family === 'accessoryRectangular') {
    return (
      <VStack alignment="leading" spacing={2} modifiers={[containerBackground('#00000000', 'widget'), widgetURL(props.url), frame({ maxWidth: 400, alignment: 'leading' })]}>
        {rows.length ? rows.slice(0, 2).map((r, i) => (
          <VStack key={`a${i}`} alignment="leading" spacing={1}>
            <HStack>
              <Text modifiers={[font({ size: 13, weight: 'semibold' }), lineLimit(1)]}>{r.name}</Text>
              <Spacer />
              <Text modifiers={[font({ size: 13, weight: 'bold', design: 'rounded' })]}>{r.pct}</Text>
            </HStack>
            <Gauge value={Math.min(r.percent, 100) / 100} modifiers={[gaugeStyle('linearCapacity')]} />
          </VStack>
        )) : <Text modifiers={[font({ size: 13 })]}>{props.empty}</Text>}
      </VStack>
    );
  }

  if (family === 'systemSmall') {
    if (!top) {
      return (
        <VStack alignment="leading" modifiers={[containerBackground(bg, 'widget'), widgetURL(props.url), frame({ maxWidth: 400, maxHeight: 400, alignment: 'topLeading' })]}>
          <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2)]}>{props.title}</Text>
          <Spacer />
          <Text modifiers={[font({ size: 14 }), foregroundStyle(tx2)]}>{props.empty}</Text>
        </VStack>
      );
    }
    return (
      <VStack alignment="leading" spacing={0} modifiers={[containerBackground(bg, 'widget'), widgetURL(props.url), frame({ maxWidth: 400, maxHeight: 400, alignment: 'topLeading' })]}>
        <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2), lineLimit(1)]}>{top.name}</Text>
        <Spacer />
        <ZStack modifiers={[frame({ width: 76, height: 76 })]}>
          <Gauge value={Math.min(top.percent, 100) / 100} modifiers={[gaugeStyle('circularCapacity'), tint(colorOf(top)), scaleEffect(1.35)]} currentValueLabel={<Text modifiers={[font({ size: 15, weight: 'bold', design: 'rounded' }), foregroundStyle(tx)]}>{top.pct}</Text>} />
        </ZStack>
        <Spacer />
        <Text modifiers={[font({ size: 13 }), foregroundStyle(tx2), lineLimit(1)]}>{top.window}</Text>
      </VStack>
    );
  }

  return (
    <VStack alignment="leading" spacing={8} modifiers={[containerBackground(bg, 'widget'), widgetURL(props.url), frame({ maxWidth: 800, maxHeight: 400, alignment: 'topLeading' })]}>
      <Text modifiers={[font({ size: 16, weight: 'semibold' }), foregroundStyle(tx)]}>{props.title}</Text>
      {rows.length ? rows.slice(0, 4).map((r, i) => (
        <VStack key={`b${i}`} alignment="leading" spacing={3}>
          <HStack spacing={6}>
            <Text modifiers={[font({ size: 14 }), foregroundStyle(tx), lineLimit(1)]}>{r.name}</Text>
            <Text modifiers={[font({ size: 12 }), foregroundStyle(tx2), lineLimit(1)]}>{r.window}</Text>
            <Spacer />
            <Text modifiers={[font({ size: 14, weight: 'bold', design: 'rounded' }), foregroundStyle(r.percent >= 100 ? red : tx)]}>{r.pct}</Text>
          </HStack>
          <Gauge value={Math.min(r.percent, 100) / 100} modifiers={[gaugeStyle('linearCapacity'), tint(colorOf(r))]} />
        </VStack>
      )) : <Text modifiers={[font({ size: 15 }), foregroundStyle(tx2)]}>{props.empty}</Text>}
      <Spacer />
    </VStack>
  );
};

export default createWidget<AccountsProps>('FaustianAccounts', AccountsWidget, { title: 'Faustian', rows: [], empty: '', url: 'faustian:///hesaplar' });
