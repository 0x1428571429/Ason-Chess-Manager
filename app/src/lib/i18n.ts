import { en } from '../locales/en';
import { zh } from '../locales/zh';
import { zhHant } from '../locales/zh-Hant';
import { es } from '../locales/es';
import { ru } from '../locales/ru';
import { de } from '../locales/de';
import { fr } from '../locales/fr';
import { ar } from '../locales/ar';
import { hi } from '../locales/hi';
import type { Key } from '../locales/en';
import { NAMES, isRtl, resolveLanguage, type Language } from './languages';

export type { Key, Language };
export { resolveLanguage };

const TEXT: Record<Language, Record<Key, string>> = { en, zh, 'zh-Hant': zhHant, es, ru, de, fr, ar, hi };

export const LANGUAGES = Object.fromEntries(
  (Object.keys(NAMES) as Language[]).map((code) => [code, { name: NAMES[code], text: TEXT[code], rtl: isRtl(code) }]),
) as Record<Language, { name: string; text: Record<Key, string>; rtl: boolean }>;

/** What the organizer chose; empty follows the system, or the app. */
export type Preference = 'language' | 'materials' | 'screenLanguage' | 'jumpToMissing' | 'keyHint' | 'requireCheck' | 'showChecks' | 'crossNumbers' | 'crossColours' | 'confirmOverwrite';
export const preference = (key: Preference) => localStorage.getItem(key) ?? '';
export const setPreference = (key: Preference, value: string) => localStorage.setItem(key, value);

export function initialLanguage(): Language {
  return resolveLanguage(preference('language') || navigator.language);
}
/** What goes out to players: cards, the form preview. */
export const materialsLanguage = (app: Language) => (preference('materials') || app) as Language;
/** What the hall reads. */
export const screenLanguage = () => (preference('screenLanguage') || initialLanguage()) as Language;

export function translator(language: Language) {
  return (key: Key, n?: number | string, m?: number | string, k?: number | string) => {
    const values: Record<string, number | string | undefined> = { n, m, k };
    return LANGUAGES[language].text[key].replace(/\{([nmk])\}/g, (_, name: string) => String(values[name] ?? ''));
  };
}
export type Translate = ReturnType<typeof translator>;
