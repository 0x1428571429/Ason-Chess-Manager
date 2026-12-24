// What the result entry window and its parts share.
import { shownResult, type ByeType, type GameResult, type Tournament } from '../lib/api';
import { nextMissing, type Results } from '../lib/entry';
import type { Translate } from '../lib/i18n';
import { keyOf, type loadBindings } from '../lib/shortcuts';


export const ROW = 40;
export const BYES: Record<ByeType, 'bye' | 'byeFull' | 'byeHalf' | 'byeZero'> = { pairing: 'bye', full: 'byeFull', half: 'byeHalf', zero: 'byeZero' };
export const BYE_ORDER: ByeType[] = ['pairing', 'full', 'half', 'zero'];
/** The letters of the TRF codes change a bye that is not the pairing's own. */
export const BYE_KEYS: Record<string, ByeType> = { KeyH: 'half', KeyZ: 'zero', KeyF: 'full' };
export const UNRATED = new Set<GameResult>(['whiteWinUnrated', 'drawUnrated', 'blackWinUnrated']);

export type Write = { round: number; board: number; value: GameResult | null };
export type Model = {
  round: number; focus: number; missing: boolean;
  /** Written here and not yet on disk, by "round:board". */
  pending: Record<string, GameResult | null>;
};

export const resultsOf = (t: Tournament, round: number, pending: Model['pending']): Results =>
  t.rounds[round].boards.map((board, i) => {
    const key = `${round}:${i}`;
    return key in pending ? pending[key] : board.result;
  });

/** The first game still to enter, or else the first board. */
export function opening(t: Tournament, round: number, missing: boolean, pending: Model['pending']) {
  const first = nextMissing(resultsOf(t, round, pending), -1);
  return first >= 0 ? first : missing || !t.rounds[round].boards.length ? -1 : 0;
}

export type Find = { text: string; matches: number[]; at: number; problem: string };
/** A game already entered, waiting for the same key a second time. */
export type Again = { round: number; board: number; value: GameResult; chord: string | null; label: string };
export type Bindings = ReturnType<typeof loadBindings>;

/** The keys as they are bound now, under the table. */
export function keyHint(t: Translate, bindings: Bindings, shown: (result: GameResult | null) => string) {
  return ([
    ...(['whiteWins', 'draw', 'blackWins', 'whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit', 'adjourned'] as const)
      .map((action) => [keyOf(bindings, action), shown(action)]),
    [keyOf(bindings, 'special'), '½-0 / 0-½ / 0-0'],
    [`Shift+${(['whiteWins', 'draw', 'blackWins'] as const).map((a) => keyOf(bindings, a)).join('/')}`, t('unratedShort')],
    [keyOf(bindings, 'skip'), t('skipGame')],
    [keyOf(bindings, 'clear'), t('clearResult')],
    [keyOf(bindings, 'swapColors'), t('playedOtherColors')],
    [keyOf(bindings, 'missing'), t('viewMissing')],
    [keyOf(bindings, 'find'), t('jumpButton')],
  ] as const).filter(([key]) => key).map(([key, what]) => `${key} = ${what}`).join(' · ');
}
