import { Icon } from '../../components/Icon';
import { t } from '../../i18n';
import { applyPreference, currentPreference, type Preference } from '../../i18n/locale';
import { notify } from '../../lib/notices';
import { Group } from './parts';

// Each language is named in itself, so it can be found from any other one.
function options(): [Preference, string][] {
  return [['auto', `🌐 ${t('settings.automatic')}`], ['pt-BR', '🇧🇷 Português'], ['en', '🇺🇸 English'], ['es', '🇪🇸 Español']];
}

function choose(value: string) {
  if (!applyPreference(value as Preference)) notify(t('notice.languageNotStored'), 'info');
}

export function LanguageGroup() {
  return (
    <Group title={t('settings.language')}>
      <label className="relative flex min-h-13.5 w-full items-center">
        <span className="sr-only">{t('settings.language')}</span>
        <select className="min-h-13.5 w-full rounded-22 pr-11 pl-4 text-16" defaultValue={currentPreference()} onChange={event => choose(event.currentTarget.value)}>
          {options().map(([key, text]) => <option key={key} value={key}>{text}</option>)}
        </select>
        <span className="pointer-events-none absolute right-4 grid rotate-90 text-dim"><Icon name="right" size={16} width={2.4} /></span>
      </label>
    </Group>
  );
}
