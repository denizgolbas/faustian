// Swipe a permission card to answer it (b.css .swipe): right to allow, left to deny. Under the card
// the answer shows in green or red as it moves; past the line the phone taps once, and letting go
// there answers. Short of the line the card springs back. The card's buttons do the same.
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Animated, PanResponder, Text, View } from 'react-native';
import * as Haptics from 'expo-haptics';
import { Icon } from '../b/Icon';
import { RADIUS } from '../b/tokens';

const LINE = 110;

export function Swipe({ children, onAllow, onDeny, allowText, denyText, enabled = true }: {
  children: ReactNode;
  onAllow: () => void;
  onDeny: () => void;
  allowText: string;
  denyText: string;
  enabled?: boolean;
}) {
  const [x] = useState(() => new Animated.Value(0));
  // The latest answers, for the responder made once; it reads them only when a swipe ends.
  const handlersRef = useRef({ onAllow, onDeny });
  useEffect(() => { handlersRef.current = { onAllow, onDeny }; }, [onAllow, onDeny]);
  // eslint-disable-next-line react-hooks/refs -- the ref is read in the responder's callbacks, never while rendering
  const [pan] = useState(() => {
    let past = false;
    return PanResponder.create({
    onMoveShouldSetPanResponder: (_, g) => Math.abs(g.dx) > 12 && Math.abs(g.dx) > Math.abs(g.dy) * 1.6,
    onPanResponderTerminationRequest: () => false,
    onPanResponderMove: (_, g) => {
      x.setValue(g.dx);
      const over = Math.abs(g.dx) > LINE;
      if (over !== past) { past = over; if (over) { Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Medium).catch(() => {}); } }
    },
    onPanResponderRelease: (_, g) => {
      past = false;
      if (Math.abs(g.dx) > LINE || Math.abs(g.vx) > 1.2) {
        const allow = g.dx > 0;
        Animated.timing(x, { toValue: allow ? 520 : -520, duration: 180, useNativeDriver: true }).start(() => {
          if (allow) { handlersRef.current.onAllow(); } else { handlersRef.current.onDeny(); }
          x.setValue(0);
        });
        return;
      }
      Animated.spring(x, { toValue: 0, useNativeDriver: true, bounciness: 6 }).start();
    },
    onPanResponderTerminate: () => { past = false; Animated.spring(x, { toValue: 0, useNativeDriver: true }).start(); },
    });
  });

  const allowOpacity = x.interpolate({ inputRange: [0, 30], outputRange: [0, 1], extrapolate: 'clamp' });
  const denyOpacity = x.interpolate({ inputRange: [-30, 0], outputRange: [1, 0], extrapolate: 'clamp' });
  const rotate = x.interpolate({ inputRange: [-400, 0, 400], outputRange: ['-4deg', '0deg', '4deg'] });
  if (!enabled) { return <View>{children}</View>; }
  return (
    <View>
      <Animated.View pointerEvents="none" style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: RADIUS.card, flexDirection: 'row', alignItems: 'center', gap: 12, paddingHorizontal: 26, backgroundImage: 'linear-gradient(90deg, #22b877, #3ddc97)', opacity: allowOpacity }}>
        <Icon name="check" size={30} color="#04281a" weight={2.6} />
        <Text style={{ fontSize: 19, fontWeight: '600', fontFamily: 'ui-rounded', color: '#04281a' }}>{allowText}</Text>
      </Animated.View>
      <Animated.View pointerEvents="none" style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: RADIUS.card, flexDirection: 'row', alignItems: 'center', justifyContent: 'flex-end', gap: 12, paddingHorizontal: 26, backgroundImage: 'linear-gradient(270deg, #e04848, #ff6b6b)', opacity: denyOpacity }}>
        <Text style={{ fontSize: 19, fontWeight: '600', fontFamily: 'ui-rounded', color: '#2b0606' }}>{denyText}</Text>
        <Icon name="x" size={30} color="#2b0606" weight={2.6} />
      </Animated.View>
      <Animated.View {...pan.panHandlers} style={{ transform: [{ translateX: x }, { rotate }] }}>{children}</Animated.View>
    </View>
  );
}
