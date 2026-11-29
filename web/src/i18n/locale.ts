import { createStore } from '../lib/store';

export type Locale = 'pt-BR' | 'en' | 'es';
export type Preference = Locale | 'auto';

const LANGUAGE_KEY = 'rc_language';

function readPreference(): Preference {
  try {
    const stored = localStorage.getItem(LANGUAGE_KEY);
    if (stored === 'pt-BR' || stored === 'en' || stored === 'es') return stored;
    return 'auto';
  } catch {
    return 'auto';
  }
}

function deviceLocale(): Locale {
  const language = (navigator.languages[0] ?? navigator.language).toLowerCase();
  if (language.startsWith('pt')) return 'pt-BR';
  if (language.startsWith('es')) return 'es';
  return 'en';
}

function resolve(preference: Preference) {
  return preference === 'auto' ? deviceLocale() : preference;
}

let preference = readPreference();

export const localeStore = createStore<Locale>(resolve(preference));
document.documentElement.lang = localeStore.get();

export function currentPreference() {
  return preference;
}

// Returns false when the choice could not be stored and lasts only while the app is open.
export function applyPreference(next: Preference) {
  preference = next;
  localeStore.set(resolve(next));
  document.documentElement.lang = localeStore.get();
  try {
    if (next === 'auto') localStorage.removeItem(LANGUAGE_KEY);
    else localStorage.setItem(LANGUAGE_KEY, next);
    return true;
  } catch {
    return false;
  }
}
