import { useEffect, useState } from 'react';
import { api } from '../../api/client';
import { clearToken } from '../../api/token';
import type { Device, Profile, SessionList } from '../../api/types';
import { isCurrent, showPairing } from '../../app/navigation';
import { Skeletons } from '../../components/Placeholders';
import { Screen } from '../../components/Screen';
import { t } from '../../i18n';
import { localeStore } from '../../i18n/locale';
import { act } from '../../lib/act';
import { useStore } from '../../lib/store';
import { LanguageGroup } from './LanguageGroup';
import { NotificationsGroup } from './NotificationsGroup';
import { Group, Setting } from './parts';

interface Loaded {
  list: SessionList | null;
  devices: Device[] | null;
  profiles: Profile[] | null;
}

function disconnect(button: HTMLButtonElement) {
  if (!confirm(t('settings.disconnectConfirm'))) return;
  // The token only leaves this device after the server has revoked it.
  act(button, async function revokeSelf() {
    await api('/api/disconnect', 'POST', {});
    clearToken();
    showPairing();
  });
}

export function SettingsScreen({ view }: { view: number }) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  // Redraws in place when the language changes, without reloading the screen.
  useStore(localeStore);

  useEffect(function loadSettings() {
    Promise.all([
      api<SessionList>('/api/sessions').catch(() => null),
      api<Device[]>('/api/devices').catch(() => null),
      api<Profile[]>('/api/profiles').catch(() => null),
    ]).then(function ready([list, devices, profiles]) {
      if (isCurrent(view)) setLoaded({ list, devices, profiles });
    });
  }, [view]);

  return (
    <Screen title={t('nav.settings')} tab="settings">
      <LanguageGroup />
      <NotificationsGroup />
      {loaded ? (
        <>
          <Group title={t('settings.connection')}>
            {loaded.list ? <Setting label={t('settings.computer')} value={loaded.list.machine} /> : null}
            {loaded.devices ? <Setting label={t('settings.devices')} value={String(loaded.devices.length)} onClick={() => (location.hash = '#/devices')} /> : null}
            <Setting label={t('settings.disconnect')} danger onClick={disconnect} />
          </Group>
          {loaded.profiles ? (
            <Group title={t('settings.agents')}>
              <Setting label={t('settings.profiles')} value={String(loaded.profiles.length)} />
            </Group>
          ) : null}
        </>
      ) : <Skeletons count={3} />}
    </Screen>
  );
}
