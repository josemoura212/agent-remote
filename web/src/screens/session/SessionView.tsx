import { useEffect, useRef, useState } from 'react';
import { api, sessionPath } from '../../api/client';
import { setLink, type OfflineError } from '../../api/link';
import type { Session, SessionList } from '../../api/types';
import { startPolling } from '../../app/polling';
import { visible } from '../../approvals/visible';
import { Dot } from '../../components/Dot';
import { Screen } from '../../components/Screen';
import { TEXT_BUTTON } from '../../components/ui';
import { t } from '../../i18n';
import { statusLabel } from '../../i18n/labels';
import { POLL_MS } from '../../lib/constants';
import { ReadOnlyPanel } from './ReadOnlyPanel';
import { SessionComposer } from './SessionComposer';
import { TakeoverButton } from './TakeoverButton';
import { TranscriptView } from './TranscriptView';
import { useTranscript } from './useTranscript';

function HeaderAction({ session }: { session: Session }) {
  if (session.bridge === true) return <TakeoverButton sessionId={session.id} className={TEXT_BUTTON} label={t('session.resume')} />;
  if (session.source !== 'terminal' || session.pane === null) return null;
  return <button className={TEXT_BUTTON} type="button" onClick={() => (location.hash = `#/p/${session.pane}`)}>{t('session.screen')}</button>;
}

export function SessionView({ session, view }: { session: Session; view: number }) {
  const [status, setStatus] = useState(session.status);
  const mainRef = useRef<HTMLElement>(null);
  const usesSessionApi = session.source === 'app' || session.bridge === true;
  const controllable = usesSessionApi || session.pane !== null;
  const { generation, transcript } = useTranscript({ path: sessionPath(session.id), sessionId: session.id, view, mainRef, onStatus: setStatus });

  // The transcript does not carry the status of a terminal session: it comes from the list.
  useEffect(function watchStatus() {
    if (!controllable || session.source === 'app') return;
    return startPolling({
      view,
      delay: POLL_MS,
      waitFirst: true,
      async work(isAlive) {
        const data = await api<SessionList>('/api/sessions').catch(function listFailed(error: OfflineError) {
          if (error.offline && isAlive()) setLink('api', false);
          return null;
        });
        if (!isAlive()) return;
        const fresh = data?.sessions.find(candidate => candidate.id === session.id);
        if (fresh) setStatus(fresh.status);
      },
    });
  }, []);

  const sub = (
    <>
      <Dot status={status} small />
      <span>{statusLabel(status)}</span>
    </>
  );

  return (
    <Screen title={visible(session.name ?? '')} sub={sub} back="#/" variant="chat-bar" chat status={status} mainRef={mainRef}
      actions={<HeaderAction session={session} />}
      footer={controllable ? <SessionComposer session={session} status={status} /> : <ReadOnlyPanel session={session} />}>
      <TranscriptView key={generation} transcript={transcript} sessionId={session.id}
        pane={controllable && session.source !== 'app' ? session.pane : null} />
    </Screen>
  );
}
