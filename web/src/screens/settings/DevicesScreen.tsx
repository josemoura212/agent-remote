import { useEffect, useState } from 'react';
import { api } from '../../api/client';
import type { Device } from '../../api/types';
import { currentView, isCurrent, reload } from '../../app/navigation';
import { Failure, Skeletons } from '../../components/Placeholders';
import { Screen } from '../../components/Screen';
import { PANEL, TEXT_DANGER } from '../../components/ui';
import { formatDateTime, t } from '../../i18n';
import { act } from '../../lib/act';

function DeviceRow({ device }: { device: Device }) {
  const created = formatDateTime(device.createdAt);

  function revoke(button: HTMLButtonElement) {
    const mine = currentView();
    if (!confirm(t('devices.revokeConfirm', { name: device.name, created }))) return;
    act(button, async function revokeDevice() {
      await api(`/api/devices/${encodeURIComponent(device.id)}`, 'DELETE');
      if (isCurrent(mine)) reload();
    });
  }

  return (
    <div className="flex min-h-16 items-center gap-3 px-4 py-2">
      <div className="flex-1">
        <div className="font-medium">{device.name}</div>
        <div className="text-13 text-muted">{created}</div>
      </div>
      <button className={TEXT_DANGER} type="button" onClick={event => revoke(event.currentTarget)}>{t('devices.revoke')}</button>
    </div>
  );
}

export function DevicesScreen({ view }: { view: number }) {
  const [devices, setDevices] = useState<Device[] | null>(null);
  const [error, setError] = useState<Error | null>(null);

  useEffect(function loadDevices() {
    api<Device[]>('/api/devices').then(
      function loaded(list) {
        if (isCurrent(view)) setDevices(list);
      },
      function failed(failure) {
        if (isCurrent(view)) setError(failure);
      },
    );
  }, [view]);

  function content() {
    if (error) return <Failure error={error} />;
    if (!devices) return <Skeletons count={2} />;
    return <div className={`${PANEL} mt-3`}>{devices.map(device => <DeviceRow key={device.id} device={device} />)}</div>;
  }

  return (
    <Screen title={t('settings.devices')} back="#/settings" variant="chat-bar">
      {content()}
    </Screen>
  );
}
