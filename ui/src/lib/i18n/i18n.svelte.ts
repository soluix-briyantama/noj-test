import en from './locales/en.json';
import id from './locales/id.json';

export type Locale = 'en' | 'id';
export type TranslationParams = Record<string, string | number>;

interface NestedDictionary {
  [key: string]: string | NestedDictionary;
}

const STORAGE_KEY = 'nodra-locale';

const DICTIONARIES: Record<Locale, NestedDictionary> = {
  en: en as NestedDictionary,
  id: id as NestedDictionary,
};

const INTL_TAGS: Record<Locale, string> = {
  en: 'en-US',
  id: 'id-ID',
};

let currentLocale = $state<Locale>('en');

function lookup(dict: NestedDictionary, key: string): string | undefined {
  const parts = key.split('.');
  let node: string | NestedDictionary | undefined = dict;
  for (const part of parts) {
    if (typeof node !== 'object' || node === null) return undefined;
    node = node[part];
  }
  return typeof node === 'string' ? node : undefined;
}

function interpolate(template: string, params?: TranslationParams): string {
  if (!params) return template;
  return template.replace(/\{([a-zA-Z0-9_]+)\}/g, (match, name: string) => {
    const value = params[name];
    return value === undefined ? match : String(value);
  });
}

function applyLocale(loc: Locale): void {
  currentLocale = loc;
  if (typeof document !== 'undefined') {
    document.documentElement.lang = loc;
  }
}

export function initLocale(): void {
  try {
    const raw = typeof localStorage !== 'undefined' ? localStorage.getItem(STORAGE_KEY) : null;
    applyLocale(raw === 'id' ? 'id' : 'en');
  } catch {
    applyLocale('en');
  }
}

export function setLocale(loc: Locale): void {
  applyLocale(loc);
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(STORAGE_KEY, loc);
    }
  } catch {
    // Ignore storage quota or private-mode errors.
  }
}

export function getLocale(): Locale {
  return currentLocale;
}

export function t(key: string, params?: TranslationParams): string {
  const template =
    lookup(DICTIONARIES[currentLocale], key) ??
    lookup(DICTIONARIES.en, key) ??
    key;
  return interpolate(template, params);
}

export function formatNumber(value: number, options?: Intl.NumberFormatOptions): string {
  return new Intl.NumberFormat(INTL_TAGS[currentLocale], options).format(value);
}

export function formatDate(
  value: Date | number | string,
  options?: Intl.DateTimeFormatOptions,
): string {
  const input = typeof value === 'string' ? Date.parse(value) : value;
  return new Intl.DateTimeFormat(INTL_TAGS[currentLocale], options).format(input);
}

export const i18n = {
  get locale(): Locale {
    return currentLocale;
  },
  init: initLocale,
  setLocale,
  t,
  formatNumber,
  formatDate,
};
