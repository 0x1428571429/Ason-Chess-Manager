import { isRtl, resolveLanguage, type Language } from '../../src/lib/languages';

/** `?lang=` wins over the browser's own language. */
export const pageLanguage = () => resolveLanguage(new URLSearchParams(location.search).get('lang') ?? navigator.language);

export function setDocumentLanguage(language: Language) {
  document.documentElement.lang = language;
  document.documentElement.dir = isRtl(language) ? 'rtl' : 'ltr';
}
