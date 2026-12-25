/** The two spellings of a name (S33 1). The spelling itself is made in the core;
 *  this only picks what a reader sees and what the search box matches. */
import type { Player, Tournament } from './api';

const CHINESE = /[\u3400-\u9fff\u{20000}-\u{3134f}]/u;

export const chineseName = (p: Player) => p.localName?.trim() || (CHINESE.test(p.name) ? p.name : '');
export const latinSpelling = (p: Player) => p.latinName?.trim() || (CHINESE.test(p.name) ? '' : p.name);

/** Chinese readers see the Chinese name, everyone else the Latin one. */
export function shownName(p: Player, language: string): string {
  const [local, latin] = [chineseName(p), latinSpelling(p)];
  return (language.startsWith('zh') ? local || latin : latin || local) || p.name;
}

/** The event as the pairing and ranking screens show it; never sent back. */
export function withShownNames(t: Tournament, language: string): Tournament {
  if (t.players.every((p) => shownName(p, language) === p.name)) return t;
  return { ...t, players: t.players.map((p) => ({ ...p, name: shownName(p, language) })) };
}

/** Where the Chinese columns show unasked: a Chinese screen or a Chinese event. */
export const chineseScreen = (t: Tournament, language: string) => language.startsWith('zh') || t.info.federation.toUpperCase() === 'CHN';

// One syllable of the spellings the core makes (ü written yu).
const SYLLABLE = /(?:zh|ch|sh|[bpmfdtnlgkhjqxrzcsyw])?(?:iu|ua|[aeiouv])[aeiouv]*(?:ng(?![aeiou])|n(?![aeiou])|r(?![aeiou]))?/g;

/** "张小明", "zhangxiaoming" and "zxm" for one player. */
export function searchKeys(p: Player): string[] {
  const latin = latinSpelling(p).toLowerCase();
  const words = latin.split(/[^a-z]+/).filter(Boolean);
  const [surname, ...given] = words;
  const initials = surname ? surname[0] + given.flatMap((g) => g.match(SYLLABLE) ?? [g]).map((s) => s[0]).join('') : '';
  return [p.name, chineseName(p), latin, words.join(''), words.join(' '), initials];
}
