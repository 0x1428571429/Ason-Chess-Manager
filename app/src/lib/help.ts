// The manual's chapters and which of them a screen opens (S32).
import { ar } from '../locales/help/ar';
import { de } from '../locales/help/de';
import { en } from '../locales/help/en';
import { es } from '../locales/help/es';
import { fr } from '../locales/help/fr';
import { hi } from '../locales/help/hi';
import { ru } from '../locales/help/ru';
import { zh } from '../locales/help/zh';
import { zhHant } from '../locales/help/zh-Hant';
import type { Language } from './languages';

export type Chapter = keyof typeof en.chapters;
export const HELP: Record<Language, typeof en> = { en, zh, 'zh-Hant': zhHant, es, ru, de, fr, ar, hi };

/** The chapter of each tab of a tournament. */
export const TAB_CHAPTER = {
  players: 'players', pairings: 'pairings', standings: 'standings', invite: 'invite', settings: 'settings', screen: 'screen',
} satisfies Record<string, Chapter>;

/** The tab "take me there" goes to; a chapter without one has no button. */
export const CHAPTER_TAB: Partial<Record<Chapter, keyof typeof TAB_CHAPTER>> = {
  players: 'players', pairings: 'pairings', results: 'pairings', standings: 'standings', withdraw: 'players',
  invite: 'invite', screen: 'screen', settings: 'settings',
};

/** Puts the window's own labels where the text names them. */
export const fill = (text: string, label: (key: string) => string) => text.replace(/\{(\w+)\}/g, (_, key: string) => label(key));
