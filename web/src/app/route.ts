import { api } from '../api/client';
import { restartStreams } from '../api/stream';
import { hasToken, saveToken } from '../api/token';
import { t } from '../i18n';
import { warnError } from '../lib/notices';
import { show, showPairing } from './navigation';

function deviceName() {
  if (/iPhone/.test(navigator.userAgent)) return 'iPhone';
  if (/iPad/.test(navigator.userAgent)) return 'iPad';
  return t('pair.browser');
}

export async function pair(code: string) {
  const { token } = await api<{ token: string }>('/api/pair', 'POST', { code, name: deviceName() });
  saveToken(token);
  replaceRoute('#/');
}

// Keeps history.state, which tells whether Back has somewhere to go inside the app; location.replace would erase it.
export function replaceRoute(hash: string) {
  history.replaceState(history.state, '', hash);
  route();
}

export function goBack(fallback: string) {
  if (history.state?.internal) history.back();
  else replaceRoute(fallback);
}

function route() {
  const hash = location.hash;
  if (hash.startsWith('#pair=')) {
    const code = hash.slice(6);
    history.replaceState(history.state, '', '#/');
    pair(code).catch(function pairFailed(error) {
      showPairing();
      warnError(error);
    });
    return;
  }
  if (!hasToken()) {
    showPairing();
    return;
  }
  if (hash.startsWith('#/s/')) show({ name: 'session', id: decodeURIComponent(hash.slice(4)) });
  else if (hash.startsWith('#/p/')) show({ name: 'pane', pane: Number(hash.slice(4)) });
  else if (hash === '#/new') show({ name: 'new' });
  else if (hash === '#/usage') show({ name: 'usage' });
  else if (hash === '#/settings') show({ name: 'settings' });
  else if (hash === '#/devices') show({ name: 'devices' });
  else show({ name: 'list' });
}

export function startRouting() {
  window.addEventListener('hashchange', function onHashChange() {
    if (!history.state) history.replaceState({ internal: true }, '');
    route();
  });
  document.addEventListener('visibilitychange', function onVisibilityChange() {
    if (!document.hidden) restartStreams();
  });
  if (!history.state) history.replaceState({ internal: false }, '');
  route();
}
