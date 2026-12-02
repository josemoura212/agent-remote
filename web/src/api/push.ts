import { t } from '../i18n';
import { localeStore } from '../i18n/locale';
import { api } from './client';

export type PushBlock = 'insecure' | 'iosHome' | 'unsupported' | 'denied' | 'serverOff';

export type PushKind = 'waiting' | 'finished' | 'ended' | 'stuck' | 'message';

export const PUSH_KINDS: PushKind[] = ['waiting', 'message', 'finished', 'stuck', 'ended'];

export interface PushView {
  block: PushBlock | null;
  on: boolean;
  muted: PushKind[];
  showText: boolean;
}

interface PushStatus {
  available: boolean;
  publicKey: string | null;
  subscribed: boolean;
  enabled: boolean;
  muted?: PushKind[];
  showText?: boolean;
}

interface NavigatorStandalone extends Navigator {
  standalone?: boolean;
}

function isIos() {
  return /iPad|iPhone|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
}

function isInstalled() {
  return (navigator as NavigatorStandalone).standalone === true || matchMedia('(display-mode: standalone)').matches;
}

function clientBlock(): PushBlock | null {
  if (!isSecureContext) return 'insecure';
  if (isIos() && !isInstalled()) return 'iosHome';
  if (!('serviceWorker' in navigator) || !('PushManager' in window) || !('Notification' in window)) return 'unsupported';
  if (Notification.permission === 'denied') return 'denied';
  return null;
}

function keyBytes(publicKey: string) {
  const base64 = publicKey.replace(/-/g, '+').replace(/_/g, '/');
  const raw = atob(base64.padEnd(Math.ceil(base64.length / 4) * 4, '='));
  return Uint8Array.from(raw, char => char.charCodeAt(0));
}

function sameKey(subscription: PushSubscription, publicKey: string) {
  const current = subscription.options.applicationServerKey;
  if (!current) return false;
  const expected = keyBytes(publicKey);
  const bytes = new Uint8Array(current);
  return bytes.length === expected.length && bytes.every((byte, index) => byte === expected[index]);
}

async function registration() {
  await navigator.serviceWorker.register('/sw.js');
  return navigator.serviceWorker.ready;
}

async function publish(subscription: PushSubscription) {
  const keys = subscription.toJSON().keys;
  await api('/api/push/subscription', 'PUT', { endpoint: subscription.endpoint, keys: { p256dh: keys?.p256dh, auth: keys?.auth }, lang: localeStore.get() });
}

async function subscribeTo(publicKey: string) {
  const { pushManager } = await registration();
  const existing = await pushManager.getSubscription();
  if (existing && sameKey(existing, publicKey)) return existing;
  // A subscription made with another key is rejected by subscribe(): it has to go first.
  if (existing) await existing.unsubscribe();
  return pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: keyBytes(publicKey) });
}

// Re-sends the subscription so the server always has the current key, endpoint and language.
export async function loadPush(): Promise<PushView> {
  const block = clientBlock();
  if (block) return { block, on: false, muted: [], showText: false };
  const status = await api<PushStatus>('/api/push');
  if (!status.available || !status.publicKey) return { block: 'serverOff', on: false, muted: [], showText: false };
  if (Notification.permission !== 'granted') return { block: null, on: false, muted: [], showText: false };
  const { pushManager } = await registration();
  if ((await pushManager.getSubscription()) === null) return { block: null, on: false, muted: [], showText: false };
  await publish(await subscribeTo(status.publicKey));
  return { block: null, on: true, muted: status.muted ?? [], showText: status.showText ?? false };
}

// Runs inside the click: the permission prompt only appears after a user gesture.
export async function enablePush() {
  const permission = await Notification.requestPermission();
  if (permission !== 'granted') throw new Error(t('push.notGranted'));
  const status = await api<PushStatus>('/api/push');
  if (!status.available || !status.publicKey) throw new Error(t('push.serverOff'));
  await publish(await subscribeTo(status.publicKey));
}

export async function disablePush() {
  const { pushManager } = await registration();
  const subscription = await pushManager.getSubscription();
  // The server forgets the device first: if that fails, the local subscription stays and the state stays "on".
  await api('/api/push/subscription', 'DELETE');
  if (subscription) await subscription.unsubscribe();
}

export async function testPush() {
  await api('/api/push/test', 'POST', {});
}

export async function saveMuted(muted: PushKind[]) {
  await api('/api/push/kinds', 'PUT', { muted });
}

export async function saveShowText(show: boolean) {
  await api('/api/push/text', 'PUT', { show });
}
