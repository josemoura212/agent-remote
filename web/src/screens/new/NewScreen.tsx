import { useEffect, useState } from 'react';
import { api } from '../../api/client';
import { knownFolders, rememberFolders } from '../../api/folders';
import type { Profile, SessionList } from '../../api/types';
import { isCurrent } from '../../app/navigation';
import { Failure, Skeletons } from '../../components/Placeholders';
import { Screen } from '../../components/Screen';
import { CTA, TEXT_BUTTON } from '../../components/ui';
import { t } from '../../i18n';
import { NewForm } from './NewForm';
import { useNewSession } from './useNewSession';

function CancelButton() {
  return <button className={`${TEXT_BUTTON} text-muted`} type="button" onClick={() => (location.hash = '#/')}>{t('common.cancel')}</button>;
}

async function loadProfiles(view: number) {
  if (!knownFolders().length) rememberFolders((await api<SessionList>('/api/sessions')).folders);
  if (!isCurrent(view)) return null;
  return api<Profile[]>('/api/profiles');
}

function ReadyScreen({ profiles, view }: { profiles: Profile[]; view: number }) {
  const form = useNewSession(profiles, view);
  return (
    <Screen title={t('new.title')} variant="compact" actions={<CancelButton />}
      footer={<button className={`${CTA} h-13.5 w-full`} type="button" onClick={event => form.open(event.currentTarget)}>{t('new.open')}</button>}>
      <NewForm form={form} />
    </Screen>
  );
}

export function NewScreen({ view }: { view: number }) {
  const [profiles, setProfiles] = useState<Profile[] | null>(null);
  const [error, setError] = useState<Error | null>(null);

  useEffect(function loadForm() {
    loadProfiles(view).then(
      function ready(loaded) {
        if (loaded && isCurrent(view)) setProfiles(loaded);
      },
      function failed(failure) {
        if (isCurrent(view)) setError(failure);
      },
    );
  }, [view]);

  if (profiles) return <ReadyScreen profiles={profiles} view={view} />;
  return (
    <Screen title={t('new.title')} variant="compact" actions={<CancelButton />}>
      {error ? <Failure error={error} /> : <Skeletons count={3} />}
    </Screen>
  );
}
