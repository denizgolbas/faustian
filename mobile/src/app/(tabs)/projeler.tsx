// Projeler (10b, first screen): the projects of the computer being looked at, with their progress
// rings and the bars of their parts. Those waiting for you or with a draft come first, finished
// ones last. Projects are set up on the computer; + says so.
import { router, Stack } from 'expo-router';
import { Alert, Pressable, RefreshControl, ScrollView, StyleSheet, Text, View } from 'react-native';
import { useState } from 'react';
import { useProjects } from '../../projects/data';
import { countsOf, type Indexed } from '../../projects/model';
import { ProjectCard } from '../../projects/ProjectCard';
import { C, z } from '../../projects/theme';
import { Big, Note, Screen } from '../../projects/ui';
import { PW } from '../../projects/words';
import { Spinner } from '../../ui';

/** Waiting for you or a draft first, then at work, then finished. */
function rank(P: Indexed) {
  if (P.root.progress?.complete || P.root.status === 'accepted') { return 3; }
  const c = countsOf(P);
  return c.you || c.drafts ? 0 : c.review ? 1 : 2;
}

export default function Projects() {
  const { projects, state, refresh } = useProjects();
  const [pulling, setPulling] = useState(false);
  const list = [...projects].sort((a, b) => rank(a) - rank(b) || a.title.localeCompare(b.title, PW.locale));
  return (
    <Screen>
      <Stack.Screen options={{ headerShown: false }} />
      <View style={s.ttl}>
        <Text style={s.h2}>{PW.title}</Text>
        <Pressable testID="project-new" accessibilityRole="button" accessibilityLabel={PW.newProjectTitle} hitSlop={12} onPress={() => Alert.alert(PW.newProjectTitle, PW.newProjectBody, [{ text: PW.ok }])}>
          <Text style={s.plus}>＋</Text>
        </Pressable>
      </View>
      {state === 'loading' && !list.length ? <Spinner label={PW.loading} /> : (
        <ScrollView
          contentContainerStyle={{ paddingBottom: z(100) }}
          refreshControl={<RefreshControl tintColor={C.tx3} refreshing={pulling} onRefresh={async () => { setPulling(true); await refresh(); setPulling(false); }} />}
        >
          {list.map((P) => <ProjectCard key={P.id} P={P} onPress={() => router.push({ pathname: '/project/[id]', params: { id: P.id } })} />)}
          {!list.length && state === 'ok' ? <Note text={PW.empty} /> : null}
          {!list.length && state === 'unsupported' ? <Note text={PW.older} /> : null}
          {!list.length && state === 'failed' ? <Note text={PW.failed}><Big title={PW.retry} onPress={() => refresh()} style={{ marginTop: z(12), alignSelf: 'stretch' }} /></Note> : null}
          {!list.length && state === 'offline' ? <Note text={PW.offline} /> : null}
        </ScrollView>
      )}
    </Screen>
  );
}

const s = StyleSheet.create({
  ttl: { flexDirection: 'row', alignItems: 'center', gap: z(8), paddingHorizontal: z(16), paddingTop: z(6), paddingBottom: z(10) },
  h2: { flex: 1, color: C.tx, fontSize: z(26), fontWeight: '700', letterSpacing: -0.6 },
  plus: { color: C.ember, fontSize: z(22) },
});
