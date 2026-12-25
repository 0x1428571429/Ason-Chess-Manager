/** Xiangqi and Go name the two sides their own way (S33). White is the side
 *  that moves first: 先手 in xiangqi, and black in Go. */
import type { Tournament } from './api';
import type { Translate } from './i18n';

type Words = Record<string, string>;
const CHINESE: Record<'xiangqi' | 'go', Words> = {
  xiangqi: { 白方: '先手', 黑方: '后手', 白棋: '先手', 黑棋: '后手', 执白: '先手', 执黑: '后手', 白胜: '先胜', 黑胜: '后胜' },
  go: { 白方: '执黑', 黑方: '执白', 白棋: '执黑', 黑棋: '执白', 执白: '执黑', 执黑: '执白', 白胜: '黑胜', 黑胜: '白胜' },
};
const TRADITIONAL: Record<'xiangqi' | 'go', Words> = {
  xiangqi: { 白方: '先手', 黑方: '後手', 白棋: '先手', 黑棋: '後手', 執白: '先手', 執黑: '後手', 白勝: '先勝', 黑勝: '後勝' },
  go: { 白方: '執黑', 黑方: '執白', 白棋: '執黑', 黑棋: '執白', 執白: '執黑', 執黑: '執白', 白勝: '黑勝', 黑勝: '白勝' },
};
const ENGLISH: Record<'xiangqi' | 'go', Words> = {
  xiangqi: { White: 'First', Black: 'Second', white: 'first', black: 'second' },
  go: { White: 'Black', Black: 'White', white: 'black', black: 'white' },
};

export function sided(t: Translate, discipline: Tournament['discipline'], language: string): Translate {
  if (!discipline) return t;
  const words = { zh: CHINESE, 'zh-Hant': TRADITIONAL, en: ENGLISH }[language]?.[discipline];
  if (!words) return t;
  const found = new RegExp(language === 'en' ? `\\b(${Object.keys(words).join('|')})\\b` : Object.keys(words).join('|'), 'g');
  return ((...args: Parameters<Translate>) => t(...args).replace(found, (word) => words[word]!)) as Translate;
}
