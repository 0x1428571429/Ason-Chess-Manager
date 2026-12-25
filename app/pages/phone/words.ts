// The phone pages' own words, apart from the app's so the page stays small.
import type { Language } from '../../src/lib/languages';
import { en } from '../../src/locales/phonePage/en';
import { zh } from '../../src/locales/phonePage/zh';
import { zhHant } from '../../src/locales/phonePage/zh-Hant';
import { es } from '../../src/locales/phonePage/es';
import { ru } from '../../src/locales/phonePage/ru';
import { de } from '../../src/locales/phonePage/de';
import { fr } from '../../src/locales/phonePage/fr';
import { ar } from '../../src/locales/phonePage/ar';
import { hi } from '../../src/locales/phonePage/hi';

type Words = typeof en.phonePage;
export type Key = keyof Words;

export const WORDS: Record<Language, Words> = {
  en: en.phonePage,
  zh: zh.phonePage,
  'zh-Hant': zhHant.phonePage,
  es: es.phonePage,
  ru: ru.phonePage,
  de: de.phonePage,
  fr: fr.phonePage,
  ar: ar.phonePage,
  hi: hi.phonePage,
};
