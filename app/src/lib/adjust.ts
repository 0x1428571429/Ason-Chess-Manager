/** Words and small sums for changes to a pairing by hand (S04). */
import type { Change, Mark, Player, Tournament } from './api';
import type { Key, Translate } from './i18n';

/** The clock as the change record keeps it, in local time. */
export function stamp(now = new Date()) {
  const two = (n: number) => String(n).padStart(2, '0');
  return `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())} ${two(now.getHours())}:${two(now.getMinutes())}`;
}

export const nameOf = (players: Player[], n: number) => players[n - 1]?.name ?? String(n);

/** What a status icon says when pointed at. */
export function markText(t: Translate, players: Player[], mark: Mark): string {
  const name = (n: number) => (n ? nameOf(players, n) : t('bye'));
  switch (mark.kind) {
    case 'met': return t('markMet', name(mark.a), name(mark.b), mark.round);
    case 'colour': return t(mark.run ? (mark.white ? 'markWhiteRun' : 'markBlackRun') : 'markColourGap', name(mark.player));
    case 'forbidden': return t('markForbidden');
    case 'byeTwice': return t('markByeTwice', name(mark.player));
    case 'twoByes': return t('markTwoByes');
    case 'engine': return t('markEngine', name(mark.white), name(mark.black));
    case 'club': return t('markClub', mark.club);
    case 'manual': return t('manual');
  }
}

export const markSign = (mark: Mark) =>
  mark.kind === 'manual' ? { sign: '✎', tone: 'manual' } : mark.kind === 'engine' || mark.kind === 'club' ? { sign: '!', tone: 'warn' } : { sign: '✕', tone: 'bad' };

/** The reasons of FIDE C.04.2 4.4, by article; the last is in the arbiter's words. */
export const REASONS: [string, Key][] = [
  ['4.4.1', 'reason441'], ['4.4.2', 'reason442'], ['4.4.3', 'reason443'], ['4.4.4', 'reason444'], ['4.4.5', 'reason445'], ['', 'reasonOther'],
];

export const ACTIONS: Record<Change['action'], Key> = {
  swap: 'actSwap', flip: 'actFlip', unpair: 'actUnpair', pair: 'actPair', bye: 'actBye', moveBoard: 'actMoveBoard',
  setBoard: 'actSetBoard', resort: 'resortTables', repairRound: 'pairAgain', swapRounds: 'swapRounds',
  forbidding: 'actForbidding', clubDropped: 'actClubDropped', ignored: 'actIgnored',
  renumber: 'startingNumber', lateEntry: 'late',
};

/** How many games and byes are set by hand for the round still to be paired. */
export function presetCount(tournament: Tournament): number {
  const preset = tournament.desk.presets[String(tournament.rounds.length + 1)];
  return preset ? preset.boards.length + preset.byes.length : 0;
}
