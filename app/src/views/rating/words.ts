import type { Translate } from '../../lib/i18n';

export function failureOf(t: Translate, code: string) {
  if (code === 'offline') return t('ratingOffline');
  if (code === 'http403') return t('ratingForbidden');
  if (code === 'http404') return t('ratingMissingFile');
  if (code.startsWith('http')) return t('ratingServer', code.slice(4));
  return t(code === 'badFile' || code === 'notStored' || code === 'sameList' || code === 'downloading' ? code : 'engine' as never);
}

/** "2026-12-01" as a month and a day. */
export function dayOf(t: Translate, date: string) {
  const [, month, day] = date.split('-').map(Number);
  return t('ratingDay', month, day);
}

export const RATING_ERRORS = ['noList', 'versionInUse', 'sameList', 'badFile', 'noNameColumn', 'badListName', 'notStored'] as const;
