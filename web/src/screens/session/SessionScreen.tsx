import { useEffect, useState } from 'react';
import { api } from '../../api/client';
import type { Session, SessionList } from '../../api/types';
import { isCurrent } from '../../app/navigation';
import { Failure, Skeletons } from '../../components/Placeholders';
import { Screen } from '../../components/Screen';
import { t } from '../../i18n';
import { SessionView } from './SessionView';

export function SessionScreen({ sessionId, view }: { sessionId: string; view: number }) {
  const [session, setSession] = useState<Session | null>(null);
  const [error, setError] = useState<Error | null>(null);

  useEffect(function findSession() {
    api<SessionList>('/api/sessions').then(
      function found({ sessions }) {
        if (!isCurrent(view)) return;
        const found = sessions.find(candidate => candidate.id === sessionId);
        if (found) setSession(found);
        else setError(new Error(t('error.sessionNotFound')));
      },
      function failed(failure) {
        if (isCurrent(view)) setError(failure);
      },
    );
  }, [sessionId, view]);

  if (session) return <SessionView session={session} view={view} />;
  return (
    <Screen title={t('session.title')} back="#/" variant="chat-bar" chat>
      {error ? <Failure error={error} /> : <Skeletons count={3} />}
    </Screen>
  );
}
