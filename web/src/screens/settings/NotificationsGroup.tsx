import { useCallback, useEffect, useState } from 'react';
import { disablePush, enablePush, loadPush, testPush, type PushView } from '../../api/push';
import { t } from '../../i18n';
import { localeStore } from '../../i18n/locale';
import { act } from '../../lib/act';
import { notify } from '../../lib/notices';
import { useStore } from '../../lib/store';
import { Group, Setting } from './parts';

export function NotificationsGroup() {
  const [view, setView] = useState<PushView | null>(null);
  const locale = useStore(localeStore);

  const refresh = useCallback(function refresh() {
    return loadPush().then(setView, () => setView(null));
  }, []);

  // The language is part of what the server stores, so a change re-sends the subscription.
  useEffect(function loadOnMount() {
    refresh();
  }, [refresh, locale]);

  function turnOn(button: HTMLButtonElement) {
    act(button, async function enable() {
      await enablePush();
      await refresh();
    });
  }

  function turnOff(button: HTMLButtonElement) {
    act(button, async function disable() {
      await disablePush();
      await refresh();
    });
  }

  function sendTest(button: HTMLButtonElement) {
    act(button, async function test() {
      await testPush();
      notify(t('push.testSent'), 'info');
    });
  }

  if (!view) return null;
  return (
    <Group title={t('push.title')}>
      <Setting label={t('push.status')} value={view.on ? t('push.on') : t('push.off')} />
      {view.block ? <p className="m-0 px-4 pb-3.5 text-14 leading-5 text-muted">{t(`push.${view.block}`)}</p> : null}
      {!view.block && !view.on ? <Setting label={t('push.enable')} onClick={turnOn} /> : null}
      {view.on ? <Setting label={t('push.test')} onClick={sendTest} /> : null}
      {view.on ? <Setting label={t('push.disable')} onClick={turnOff} /> : null}
    </Group>
  );
}
