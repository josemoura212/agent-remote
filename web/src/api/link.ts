import { t } from '../i18n';
import { warn } from '../lib/notices';
import { createStore } from '../lib/store';

export interface OfflineError extends Error {
  offline?: boolean;
}

export const offlineStore = createStore(false);
const broken = new Set<unknown>();

export function setLink(source: unknown, ok: boolean) {
  if (ok) broken.delete(source);
  else broken.add(source);
  offlineStore.set(broken.size > 0);
}

export function offlineError(): OfflineError {
  return Object.assign(new Error(t('error.offline')), { offline: true });
}

// Only repeated reads raise the banner: without a retry it would stay stuck after the network returned.
export function pollFailed(error: unknown) {
  const failure = error as OfflineError;
  if (failure.offline) setLink('api', false);
  else warn(failure.message);
}
