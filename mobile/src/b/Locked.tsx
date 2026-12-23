// What covers the app while it is locked ("Open with Face ID"): the mark and one button.
import { View } from 'react-native';
import { Button } from './Button';
import { EmptyMark } from './parts';
import { Txt } from './Text';
import { EMBER, usePalette } from './tokens';
import { B } from './words';

export function Locked({ onUnlock }: { onUnlock: () => void }) {
  const p = usePalette();
  return (
    <View style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, backgroundColor: p.bg, alignItems: 'center', justifyContent: 'center', padding: 32, gap: 28 }}>
      <EmptyMark icon="lock" color={EMBER.base} size={96} />
      <Txt v="t2">{B.settings.locked}</Txt>
      <Button kind="primary" size="sm" icon="faceid" title={B.settings.unlock} onPress={onUnlock} />
    </View>
  );
}
