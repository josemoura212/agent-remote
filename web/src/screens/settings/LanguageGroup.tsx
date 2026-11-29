import { PressGroup } from '../../components/PressGroup';
import { t } from '../../i18n';
import { applyPreference, currentPreference, type Preference } from '../../i18n/locale';
import { notify } from '../../lib/notices';

// Each language is named in itself, so it can be found from any other one.
function options(): [string, string][] {
  return [['auto', t('settings.automatic')], ['pt-BR', 'Português'], ['en', 'English'], ['es', 'Español']];
}

function choose(value: string) {
  if (!applyPreference(value as Preference)) notify(t('notice.languageNotStored'), 'info');
}

export function LanguageGroup() {
  return (
    <section className="mb-5 grid gap-2">
      <h2 className="mx-2 my-0 text-14 font-medium text-muted">{t('settings.language')}</h2>
      <PressGroup options={options()} initial={currentPreference()} onChange={choose} two label={t('settings.language')} />
    </section>
  );
}
