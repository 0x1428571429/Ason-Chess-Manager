// The findings before pairing (S06) in words, and where each can be dealt with.
import { points, type Tournament } from './api';
import type { Key, Translate } from './i18n';

export interface Finding {
  id: 'missing_result' | 'adjourned' | 'unknown_absence' | 'known_absence' | 'odd_players' | 'pab_candidates' | 'duplicate_fide'
    | 'missing_rating_source' | 'tpn_locked' | 'forbidden_conflict' | 'unprinted_prev' | 'unsaved_backup' | 'late_numbered';
  level: 'error' | 'warn' | 'info';
  round: number;
  count: number;
  players: number[];
}

const TEXT: Record<Finding['id'], Key> = {
  missing_result: 'checkMissing', adjourned: 'checkAdjourned', unknown_absence: 'checkUnknownAbsence', known_absence: 'checkKnownAbsence',
  odd_players: 'checkOdd', pab_candidates: 'checkByes', duplicate_fide: 'checkSameId', missing_rating_source: 'checkUnrated',
  tpn_locked: 'checkNumbersLocked', forbidden_conflict: 'checkForbidden', unprinted_prev: 'checkUnprinted', unsaved_backup: 'checkBackup', late_numbered: 'checkLateNumbered',
};

/** Whether something can be done about it from here. */
export const fixable = ({ id }: Finding) =>
  ['missing_result', 'unknown_absence', 'known_absence', 'duplicate_fide', 'missing_rating_source', 'forbidden_conflict', 'unprinted_prev'].includes(id);

export function say(finding: Finding, t: Translate, tournament: Tournament, language: string): string {
  const { id, round, count, players } = finding;
  const names = () => new Intl.ListFormat(language, { type: 'conjunction' }).format(players.map((n) => tournament.players[n - 1].name));
  const [n, m] = {
    missing_result: [round, count], late_numbered: [round, count], adjourned: [round, count], unprinted_prev: [round],
    unknown_absence: [names], duplicate_fide: [names], forbidden_conflict: [names],
    odd_players: [count, points(tournament.scoring[tournament.byeRules.pabPoints] / 2).replace(/^0\.5$/, '½')],
  }[id as string] ?? [count];
  return t(TEXT[id], typeof n === 'function' ? n() : n, m as number | string | undefined);
}
