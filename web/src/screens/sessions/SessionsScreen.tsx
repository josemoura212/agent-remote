import { memo } from 'react';
import { offlineStore } from '../../api/link';
import type { Session } from '../../api/types';
import { Dot } from '../../components/Dot';
import { IconButton } from '../../components/IconButton';
import { EMPTY_ACTION, EMPTY_BOX, Failure, Skeletons } from '../../components/Placeholders';
import { Screen } from '../../components/Screen';
import { t } from '../../i18n';
import { useStore } from '../../lib/store';
import { SessionRow } from './SessionRow';
import { WaitingCard } from './WaitingCard';
import { useSessionList, type Answer, type ListSnapshot } from './useSessionList';

interface ListProps {
  snapshot: ListSnapshot;
  onAnswer: Answer;
}

function Group({ title, sessions }: { title: string; sessions: Session[] }) {
  if (!sessions.length) return null;
  return (
    <>
      <h2 className="mx-2 mt-7 mb-1 text-14 font-medium text-muted">{title}</h2>
      <ul className="m-0 list-none px-2 py-0">{sessions.map(session => <SessionRow key={session.id} session={session} />)}</ul>
    </>
  );
}

const List = memo(function List({ snapshot, onAnswer }: ListProps) {
  const { cards, open, closed } = snapshot;
  if (!cards.length && !open.length && !closed.length) {
    return (
      <div className={EMPTY_BOX}>
        <p className="m-0">{t('list.empty')}</p>
        <a className={EMPTY_ACTION} href="#/new">{t('list.open')}</a>
      </div>
    );
  }
  return (
    <>
      {cards.map(card => <WaitingCard key={card.key} card={card} onAnswer={onAnswer} />)}
      <Group title={t('list.active')} sessions={open} />
      <Group title={t('list.closed')} sessions={closed} />
    </>
  );
});

export function SessionsScreen({ view }: { view: number }) {
  const { snapshot, error, machine, answer } = useSessionList(view);
  const online = !useStore(offlineStore);

  function content() {
    if (snapshot) return <List snapshot={snapshot} onAnswer={answer} />;
    if (error) return <Failure error={error} />;
    return <Skeletons />;
  }

  const sub = (
    <span className="flex items-center gap-2">
      {machine === null ? null : (
        <>
          <Dot status={online ? 'online' : 'idle'} small />
          {t(online ? 'list.connected' : 'list.disconnected', { machine })}
        </>
      )}
    </span>
  );

  return (
    <Screen title={t('nav.sessions')} sub={sub} tab="sessions" actions={<IconButton label={t('list.newSession')} icon="plus" extra="bg-fg text-canvas" onClick={() => (location.hash = '#/new')} />}>
      {content()}
    </Screen>
  );
}
