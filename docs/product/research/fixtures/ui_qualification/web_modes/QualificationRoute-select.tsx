import { useEffect, useState } from 'react';
import { Text, View } from 'react-native';
import { QualificationSelect } from '../QualificationSelect/QualificationSelect';

/** Public synthetic values only; never pass application secrets to this route. */
export function QualificationRoute({ id, subject }: { id: string; subject: string }) {
  const [hydrated, setHydrated] = useState(false);
  useEffect(() => setHydrated(true), []);
  return (
    <View accessibilityRole="main">
      <Text accessibilityRole="header">Public route {id}</Text>
      <Text>Request subject: {subject}</Text>
      <QualificationSelect />
      <Text testID="hydration">{hydrated ? 'hydrated' : 'server-or-shell'}</Text>
    </View>
  );
}
