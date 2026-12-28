import { showPairing } from '../app/navigation';
import { t } from '../i18n';
import { serverText } from '../i18n/server';
import { offlineError, setLink } from './link';
import { authHeaders, clearToken } from './token';

const GATEWAY_ERRORS = [502, 503, 504];

function errorOf(data: { error?: string } | null, status: number) {
  return new Error(data?.error ? serverText(data.error) : t('error.status', { status: String(status) }));
}

function failOffline(): never {
  throw offlineError();
}

export async function api<T = unknown>(path: string, method = 'GET', body?: unknown): Promise<T> {
  const response = await fetch(path, {
    method,
    headers: authHeaders(body ? { 'content-type': 'application/json' } : {}),
    body: body ? JSON.stringify(body) : undefined,
  }).catch(failOffline);
  if (response.status === 401 && path !== '/api/pair') {
    clearToken();
    showPairing();
  }
  const data = await response.json().catch(() => null);
  if (GATEWAY_ERRORS.includes(response.status) && !data?.error) throw offlineError();
  if (method === 'GET') setLink('api', true);
  if (!response.ok) throw errorOf(data, response.status);
  return data as T;
}

async function upload(path: string, blob: Blob) {
  const response = await fetch(path, { method: 'POST', headers: authHeaders({ 'content-type': blob.type }), body: blob }).catch(failOffline);
  const data = await response.json().catch(() => null);
  if (!response.ok) throw errorOf(data, response.status);
  return data;
}

export async function uploadImage(blob: Blob): Promise<string> {
  return (await upload('/api/uploads', blob)).image;
}

export async function transcribe(blob: Blob): Promise<string> {
  return (await upload('/api/transcriptions', blob)).text;
}

export function sessionPath(sessionId: string) {
  return `/api/sessions/${encodeURIComponent(sessionId)}`;
}
