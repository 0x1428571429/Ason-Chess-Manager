import type { Code, Modifier, Scoring, System, TieBreak, Tournament } from './api';
import { points } from './api';
import { translator, type Key, type Translate } from './i18n';

export const MAX_TIE_BREAKS = 10;
/** The list as the organizer ordered it, those that cannot be computed included. */
export const chosenTies = (t: Tournament) => (t.tieBreaks.length || t.ranking.noTieBreaks ? t.tieBreaks : t.tieBreakList.concat(t.droppedTieBreaks));
const ROUND_ROBIN_HIDES: Code[] = ['BH', 'AOB', 'FB'];
export const offered = (code: Code, system: System) => (system === 'roundRobin' ? !ROUND_ROBIN_HIDES.includes(code) : code !== 'KS');

export const modifiers = (code: Code): Modifier[] =>
  code === 'BH' || code === 'FB' ? ['NONE', 'C1', 'C2', 'M1', 'M2'] : code === 'SB' || code === 'ARO' || code === 'PS' ? ['NONE', 'C1'] : ['NONE'];
export const needsParams = (code: Code) => modifiers(code).length > 1 || code === 'DE' || code === 'KS' || code === 'TPN' || code === 'RTNG';

export const label = (spec: TieBreak) => (spec.modifier === 'NONE' ? spec.code : `${spec.code}-${spec.modifier}`);
export const nameKey = (code: Code) => `tie${code}` as Key;
export const aboutKey = (code: Code) => `about${code}` as Key;

/** Where FIDE C.07 sets each tie-break out. */
const ARTICLES: Partial<Record<Code, string>> = {
  DE: '6', WIN: '7.1', WON: '7.2', BPG: '7.3', BWG: '7.4', PS: '7.5', REP: '7.6', STD: '7.7', TPN: '7.8',
  BH: '8.1', AOB: '8.2', FB: '8.3', SB: '9.1', KS: '9.2',
  ARO: '10.1', TPR: '10.2', PTP: '10.3', APRO: '10.4', APPO: '10.5', RTNG: '10.6',
};

/** A tie-break column's heading and hover. A Chinese screen gives the arbiters'
 *  usual word beside FIDE's (S33, until the words are confirmed), and FIDE's
 *  name and article on hover. */
export function column(spec: TieBreak, t: Translate, language: string, about: string): { text: string; title: string } {
  if (!language.startsWith('zh')) return { text: label(spec), title: about };
  const english = translator('en')(nameKey(spec.code));
  // The arbiters' usual word, where it is not the one the lists already use.
  const usual = ({ BH: 'usualBH', WIN: 'usualWIN', DE: 'usualDE' } as const)[spec.code as 'BH' | 'WIN' | 'DE'];
  const own = t(usual ?? nameKey(spec.code));
  const modifier = spec.modifier === 'NONE' ? '' : ` ${spec.modifier}`;
  const article = ARTICLES[spec.code] ? ` · C.07 ${ARTICLES[spec.code]}` : '';
  return { text: (own === english ? own : `${own} / ${english}`) + modifier, title: `FIDE ${english}${modifier}${article}\n${about}` };
}

export const same = (a: TieBreak, b: TieBreak) =>
  a.code === b.code && a.modifier === b.modifier && !!a.reverse === !!b.reverse && !!a.forfeits === !!b.forfeits && (a.limit ?? 0) === (b.limit ?? 0);
export const sameList = (a: TieBreak[], b: TieBreak[]) => a.length === b.length && a.every((spec, i) => same(spec, b[i]));

/** What was set besides the code, in words. */
export function params(spec: TieBreak, t: Translate): string {
  const parts: string[] = [];
  if (spec.modifier !== 'NONE') parts.push(t(`modifier${spec.modifier}` as Key));
  if (spec.forfeits) parts.push(t('countForfeits'));
  if (spec.reverse) parts.push(t(spec.code === 'TPN' ? 'highestFirst' : 'lowestFirst'));
  if (spec.limit) parts.push(`${t('koyaLimit')} ${spec.limit > 0 ? '+' : '−'}${points(Math.abs(spec.limit) / 2)}`);
  return parts.join(' · ');
}

const of = (...codes: (Code | TieBreak)[]): TieBreak[] => codes.map((c) => (typeof c === 'string' ? { code: c, modifier: 'NONE' } : c));
const BH1: TieBreak = { code: 'BH', modifier: 'C1' };
export const PRESETS: { key: Key; system: System; list: TieBreak[] }[] = [
  { key: 'presetSwiss', system: 'swiss', list: of(BH1, 'BH', 'SB', 'DE', 'WIN', 'BWG') },
  { key: 'presetYouth', system: 'swiss', list: of('DE', BH1, 'BH', 'SB', 'WIN') },
  { key: 'presetRoundRobin', system: 'roundRobin', list: of('DE', 'SB', 'WIN', 'KS') },
];

export const SCORINGS: { key: Key | null; value: string; scoring: Scoring }[] = [
  { key: null, value: 'fide', scoring: { win: 2, draw: 1, loss: 0, forfeitWin: null, forfeitLoss: null } },
  { key: null, value: 'football', scoring: { win: 6, draw: 2, loss: 0, forfeitWin: null, forfeitLoss: null } },
  { key: null, value: 'double', scoring: { win: 4, draw: 2, loss: 0, forfeitWin: null, forfeitLoss: null } },
];
export const presetOf = (s: Scoring) =>
  SCORINGS.find(({ scoring: p }) => p.win === s.win && p.draw === s.draw && p.loss === s.loss && s.forfeitWin === null && s.forfeitLoss === null)?.value ?? 'custom';
export const isFide = (s: Scoring) => presetOf(s) === 'fide';
