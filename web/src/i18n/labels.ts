import { known, t } from '.';

export function statusLabel(status: string) {
  return known(`status.${status}`, status);
}

export function efforts(): [string, string][] {
  return [['low', t('effort.low')], ['medium', t('effort.medium')], ['high', t('effort.high')], ['xhigh', t('effort.xhigh')], ['max', t('effort.max')]];
}
