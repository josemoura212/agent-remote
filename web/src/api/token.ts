import { t } from '../i18n';
import { notify } from '../lib/notices';

// Changing this key unpairs everyone already using the app.
const TOKEN_KEY = 'rc_token';

function readStoredToken() {
  try {
    return localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

let token = readStoredToken();

export function hasToken() {
  return Boolean(token);
}

export function saveToken(value: string) {
  token = value;
  try {
    localStorage.setItem(TOKEN_KEY, value);
  } catch {
    notify(t('notice.tokenNotStored'), 'info');
  }
}

export function clearToken() {
  token = null;
  try {
    localStorage.removeItem(TOKEN_KEY);
  } catch {
    token = null;
  }
}

export function authHeaders(extra: Record<string, string> = {}): Record<string, string> {
  return token ? { ...extra, authorization: `Bearer ${token}` } : extra;
}
