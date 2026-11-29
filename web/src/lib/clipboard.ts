import { t } from '../i18n';

export async function copy(text: string) {
  if (navigator.clipboard && window.isSecureContext) return navigator.clipboard.writeText(text);
  // Over http on the Tailscale IP there is no navigator.clipboard.
  const area = document.createElement('textarea');
  area.readOnly = true;
  area.value = text;
  document.body.append(area);
  area.select();
  area.setSelectionRange(0, text.length);
  const copied = document.execCommand('copy');
  area.remove();
  if (!copied) throw new Error(t('error.copy'));
}
