import { Fragment, useCallback, useEffect, useState } from 'react';
import { disablePush, enablePush, loadPush, PUSH_KINDS, saveMuted, saveShowText, testPush, type PushKind, type PushView } from '../../api/push';
import { t } from '../../i18n';
import { localeStore } from '../../i18n/locale';
import { act } from '../../lib/act';
import { notify } from '../../lib/notices';
import { useStore } from '../../lib/store';
import { Group, Setting, Toggle } from './parts';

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

  function choose(current: PushView, kind: PushKind, on: boolean) {
    const muted = on ? current.muted.filter(item => item !== kind) : [...current.muted, kind];
    setView({ ...current, muted });
    // Undoes only this kind: restoring the whole earlier view would also erase a toggle tapped meanwhile.
    saveMuted(muted).catch(function revert(error: unknown) {
      setView(latest => latest && { ...latest, muted: on ? [...latest.muted, kind] : latest.muted.filter(item => item !== kind) });
      notify(error instanceof Error ? error.message : String(error), 'error');
    });
  }

  function chooseText(current: PushView, on: boolean) {
    setView({ ...current, showText: on });
    saveShowText(on).catch(function revert(error: unknown) {
      setView(latest => latest && { ...latest, showText: !on });
      notify(error instanceof Error ? error.message : String(error), 'error');
    });
  }

  if (!view) return null;
  return (
    <>
      <Group title={t('push.title')}>
        <Setting label={t('push.status')} value={view.on ? t('push.on') : t('push.off')} />
        {view.block ? <p className="m-0 px-4 pb-3.5 text-14 leading-5 text-muted">{t(`push.${view.block}`)}</p> : null}
        {!view.block && !view.on ? <Setting label={t('push.enable')} onClick={turnOn} /> : null}
        {view.on ? <Setting label={t('push.test')} onClick={sendTest} /> : null}
        {view.on ? <Setting label={t('push.disable')} onClick={turnOff} /> : null}
      </Group>
      {view.on ? (
        <Group title={t('push.kinds')}>
          {PUSH_KINDS.map(kind => (
            <Fragment key={kind}>
              <Toggle label={t(`push.kind.${kind}`)} hint={t(`push.kindHint.${kind}`)} on={!view.muted.includes(kind)} onChange={on => choose(view, kind, on)} />
              {kind === 'message' && !view.muted.includes('message') ? (
                <Toggle label={t('push.showText')} hint={t('push.showTextHint')} on={view.showText} onChange={on => chooseText(view, on)} />
              ) : null}
            </Fragment>
          ))}
        </Group>
      ) : null}
    </>
  );
}
