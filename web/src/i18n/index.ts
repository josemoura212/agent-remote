import { en, type Dictionary, type Plural } from './en';
import { es } from './es';
import { localeStore, type Locale } from './locale';
import { ptBR } from './pt-BR';

const DICTIONARIES: Record<Locale, Dictionary> = { en, es, 'pt-BR': ptBR };

type TextKey = { [Key in keyof Dictionary]: Dictionary[Key] extends string ? Key : never }[keyof Dictionary];
type PluralKey = Exclude<keyof Dictionary, TextKey>;

interface Params {
  [name: string]: string | number;
}

function fill(template: string, params: Params) {
  return template.replace(/\{(\w+)\}/g, function value(placeholder, name: string) {
    const param = params[name];
    if (param === undefined) return placeholder;
    if (typeof param === 'number') return new Intl.NumberFormat(localeStore.get()).format(param);
    return param;
  });
}

export function t(key: TextKey, params: Params = {}) {
  return fill(DICTIONARIES[localeStore.get()][key], params);
}

export function plural(key: PluralKey, count: number) {
  const forms: Plural = DICTIONARIES[localeStore.get()][key];
  const form = new Intl.PluralRules(localeStore.get()).select(count) === 'one' ? forms.one : forms.other;
  return fill(form, { count });
}

// For keys built from server data: unknown ones show as they came.
export function known(key: string, fallback: string) {
  const text = (DICTIONARIES[localeStore.get()] as unknown as Record<string, unknown>)[key];
  return typeof text === 'string' ? text : fallback;
}

export function formatPercent(percent: number) {
  return new Intl.NumberFormat(localeStore.get(), { style: 'percent', maximumFractionDigits: 0 }).format(percent / 100);
}

export function formatDateTime(stamp: number | string) {
  return new Date(stamp).toLocaleString(localeStore.get(), { timeZone: 'America/Sao_Paulo' });
}
