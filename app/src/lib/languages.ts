// The nine languages of the Ason Chess app, under the same codes. Shared by the
// desktop interface and the pages in ../pages.
export const NAMES = {
  en: 'English',
  zh: '简体中文',
  'zh-Hant': '繁體中文',
  es: 'Español',
  ru: 'Русский',
  de: 'Deutsch',
  fr: 'Français',
  ar: 'العربية',
  hi: 'हिन्दी',
} as const;

export type Language = keyof typeof NAMES;

export const isRtl = (language: Language) => language === 'ar';

export function resolveLanguage(tag: string): Language {
  if (/^zh[-_](hant|tw|hk|mo)/i.test(tag)) return 'zh-Hant';
  const base = tag.split(/[-_]/)[0].toLowerCase();
  return Object.hasOwn(NAMES, base) ? (base as Language) : 'en';
}
