// An agent's avatar (b.css .av): one initial in the account colour on a tinted squircle, with the
// tool's logo (Claude, Codex, Gemini…) as a badge at the corner. `ring` draws a ring around it in a
// given colour, for avatars stacked over each other (the live strip).
import { Image, Text, View } from 'react-native';
import { accountColor, alpha, mix, usePalette } from './tokens';

/** The tools' logos (assets/tools). */
export const TOOL_LOGOS: Record<string, number> = {
  claude: require('../../assets/tools/claude.png'),
  codex: require('../../assets/tools/codex.png'),
  gemini: require('../../assets/tools/gemini.png'),
  antigravity: require('../../assets/tools/antigravity.png'),
  grok: require('../../assets/tools/grok.png'),
  opencode: require('../../assets/tools/opencode.png'),
  deepseek: require('../../assets/tools/deepseek.png'),
};

const SIZES = {
  s: { box: 32, r: 11, font: 15, badge: 16, pad: 2.5, br: 6, off: -4 },
  m: { box: 44, r: 15, font: 19, badge: 21, pad: 3.5, br: 8, off: -5 },
  l: { box: 56, r: 19, font: 24, badge: 24, pad: 3.5, br: 8, off: -5 },
} as const;

export type AvatarSize = keyof typeof SIZES;

/** The first letter of a name, in the phone's locale (i → İ in Turkish). */
export function initialOf(name: string): string {
  const ch = Array.from(String(name || '?').trim())[0] || '?';
  return ch.toLocaleUpperCase();
}

export function Avatar({ name, color, tool, size = 'm', ring }: { name: string; color?: string | null; tool?: string | null; size?: AvatarSize; ring?: string }) {
  const p = usePalette();
  const d = SIZES[size];
  const c = accountColor(color, p);
  const logo = tool ? TOOL_LOGOS[tool] : undefined;
  return (
    <View
      accessibilityElementsHidden
      importantForAccessibility="no-hide-descendants"
      style={{
        width: d.box, height: d.box, borderRadius: d.r, alignItems: 'center', justifyContent: 'center',
        backgroundColor: mix(c, p.s2, 0.17),
        boxShadow: `${ring ? `0 0 0 2.5px ${ring}, ` : ''}inset 0 0 0 1px ${alpha(c, 0.28)}`,
      }}
    >
      <Text allowFontScaling={false} style={{ color: c, fontSize: d.font, fontWeight: '700', fontFamily: 'ui-rounded' }}>{initialOf(name)}</Text>
      {logo ? (
        <View style={{ position: 'absolute', right: d.off, bottom: d.off, width: d.badge, height: d.badge, borderRadius: d.br, padding: d.pad, backgroundColor: p.dark ? '#101013' : '#ffffff', boxShadow: `0 0 0 2.5px ${p.s1}` }}>
          <Image source={logo} style={{ width: '100%', height: '100%' }} resizeMode="contain" />
        </View>
      ) : null}
    </View>
  );
}
