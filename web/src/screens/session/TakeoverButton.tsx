import { api, sessionPath } from '../../api/client';
import { currentView, isCurrent } from '../../app/navigation';
import { replaceRoute } from '../../app/route';
import { t } from '../../i18n';
import { act } from '../../lib/act';

interface TakeoverButtonProps {
  sessionId: string;
  className: string;
  label: string;
}

export function TakeoverButton({ sessionId, className, label }: TakeoverButtonProps) {
  function takeover(button: HTMLButtonElement) {
    if (!confirm(t('session.takeoverConfirm'))) return;
    const mine = currentView();
    act(button, async function takeOver() {
      const { pane } = await api<{ pane: number }>(`${sessionPath(sessionId)}/takeover`, 'POST', { closeOriginal: true });
      if (isCurrent(mine)) replaceRoute(`#/p/${pane}`);
    });
  }

  return <button className={className} type="button" onClick={event => takeover(event.currentTarget)}>{label}</button>;
}
