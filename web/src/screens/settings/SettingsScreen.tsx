import { useEffect, useState, type ReactNode } from 'react';
import { api } from '../../api/client';
import { clearToken } from '../../api/token';
import type { Device, Profile, SessionList } from '../../api/types';
import { isCurrent, showPairing } from '../../app/navigation';
import { Icon } from '../../components/Icon';
import { Skeletons } from '../../components/Placeholders';
import { Screen } from '../../components/Screen';
import { PANEL } from '../../components/ui';
import { t } from '../../i18n';
import { localeStore } from '../../i18n/locale';
import { act } from '../../lib/act';
import { useStore } from '../../lib/store';
import { LanguageGroup } from './LanguageGroup';

interface SettingProps {
  label: string;
  value?: string;
  onClick?: (button: HTMLButtonElement) => void;
  danger?: boolean;
}

interface Loaded {
  list: SessionList | null;
  devices: Device[] | null;
  profiles: Profile[] | null;
}

function Setting({ label, value, onClick, danger }: SettingProps) {
  const content = (
    <>
      <span className="min-w-0 flex-1">{label}</span>
      {value === undefined ? null : <span className="text-15 text-muted">{value}</span>}
      {onClick ? <span className="grid text-dim"><Icon name="right" size={16} width={2.4} /></span> : null}
    </>
  );
  const className = `flex min-h-13.5 w-full items-center gap-3 px-4 py-0 text-left text-16 ${danger ? 'text-bad' : ''}`;
  if (!onClick) return <div className={className}>{content}</div>;
  return <button className={className} type="button" onClick={event => onClick(event.currentTarget)}>{content}</button>;
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-5 grid gap-2">
      <h2 className="mx-2 my-0 text-14 font-medium text-muted">{title}</h2>
      <div className={PANEL}>{children}</div>
    </section>
  );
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
