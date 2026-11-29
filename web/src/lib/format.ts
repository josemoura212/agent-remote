import { plural, t } from '../i18n';

export function folderName(path: string) {
  return path.split('/').filter(Boolean).at(-1) ?? '/';
}

export function quote(text: string) {
  return `'${text.replaceAll("'", "'\\''")}'`;
}

function msOf(stamp: unknown): number | null {
  if (typeof stamp === 'string') {
    const parsed = Date.parse(stamp);
    return Number.isNaN(parsed) ? null : parsed;
  }
  if (typeof stamp !== 'number' || stamp <= 0) return null;
  return stamp > 1e12 ? stamp : stamp * 1000;
}

export function ago(stamp: unknown) {
  const milliseconds = msOf(stamp);
  if (milliseconds === null) return '';
  const minutes = Math.max(0, Math.round((Date.now() - milliseconds) / 60000));
  if (minutes < 1) return t('time.now');
  if (minutes < 60) return t('time.minutesAgo', { count: minutes });
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return t('time.hoursAgo', { count: hours });
  const days = Math.floor(hours / 24);
  return plural('time.daysAgo', days);
}

export function resetIn(stamp: unknown) {
  const milliseconds = msOf(stamp);
  if (milliseconds === null) return '';
  const minutes = Math.round((milliseconds - Date.now()) / 60000);
  if (minutes <= 0) return t('time.alreadyReset');
  if (minutes < 60) return t('time.resetsInMinutes', { count: minutes });
  const hours = Math.round(minutes / 60);
  if (hours < 24) return t('time.resetsInHours', { count: hours });
  const days = Math.round(hours / 24);
  return plural('time.resetsInDays', days);
}
