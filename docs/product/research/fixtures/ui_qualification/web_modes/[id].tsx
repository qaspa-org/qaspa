import { useLocalSearchParams } from 'expo-router';
import { QualificationRoute } from '../../src/components/QualificationRoute/QualificationRoute';

export async function generateStaticParams(): Promise<{ id: string }[]> {
  return [{ id: 'alpha' }, { id: 'beta' }];
}

export default function QualificationPage() {
  const { id, subject } = useLocalSearchParams<{ id: string; subject?: string }>();
  return <QualificationRoute id={id} subject={subject ?? 'none'} />;
}
