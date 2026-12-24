import { boardNumber } from './seats';
import type { GameResult, Round } from './api';
import { actionOf, chordOf, DEFAULTS, type Action, type Bindings, type Press } from './shortcuts';

export type Entry = { result: GameResult | null } | 'skip' | 'special';

const RESULT_ACTIONS = ['whiteWins', 'draw', 'blackWins', 'whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit', 'adjourned'] as const;
const UNRATED: Partial<Record<Action, GameResult>> = { whiteWins: 'whiteWinUnrated', draw: 'drawUnrated', blackWins: 'blackWinUnrated' };
/** Behind the "special" key: played, but not scored as a win, draw and loss. */
export const SPECIAL: GameResult[] = ['halfZero', 'zeroHalf', 'zeroZero'];

/** What a press enters. Shift with the key of a win or a draw is the unrated result. */
export function readKey(press: Press, bindings: Bindings = DEFAULTS): Entry | null {
  const chord = chordOf(press);
  const action = actionOf(bindings, chord);
  if (action === 'skip' || action === 'special') return action;
  if (action === 'clear') return { result: null };
  const result = RESULT_ACTIONS.find((name) => name === action);
  if (result) return { result };
  if (action || !chord?.startsWith('Shift+')) return null;
  const unrated = UNRATED[actionOf(bindings, chord.slice('Shift+'.length)) ?? 'skip'];
  return unrated ? { result: unrated } : null;
}

export type Results = (GameResult | null)[];

/** The next game without a result after `from`, going round; -1 when there is none. */
export function nextMissing(results: Results, from: number): number {
  for (let step = 1; step <= results.length; step++) {
    const i = (from + step + results.length) % results.length;
    if (!results[i]) return i;
  }
  return -1;
}

/** In the missing view a game stays in sight until the focus leaves it. */
export const listed = (results: Results, missingOnly: boolean, focus: number): number[] =>
  results.flatMap((result, i) => (!missingOnly || !result || i === focus ? [i] : []));

export function tally(results: Results) {
  let entered = 0;
  let adjourned = 0;
  for (const result of results) {
    if (result === 'adjourned') adjourned++;
    else if (result) entered++;
  }
  return { entered, adjourned, total: results.length, complete: results.length > 0 && entered === results.length };
}

export type Jump =
  | { board: number }
  | { matches: number[] }
  | { error: 'noSuchBoard' | 'noGameFor' | 'notFound'; value: string };

const plain = (text: string) => text.replace(/\s+/g, '').toLowerCase();

/** A board number, "#" and a starting number, or part of a name. */
export function jump(text: string, round: Round, names: string[]): Jump | null {
  const value = text.trim();
  if (!value) return null;
  if (/^\d+$/.test(value)) {
    const board = round.boards.findIndex((_, i) => boardNumber(round, i) === Number(value));
    return board < 0 ? { error: 'noSuchBoard', value } : { board };
  }
  const number = /^#\s*(\d+)$/.exec(value)?.[1];
  if (number) {
    const n = Number(number);
    const board = round.boards.findIndex((b) => b.white === n || b.black === n);
    return board < 0 ? { error: 'noGameFor', value: number } : { board };
  }
  const want = plain(value);
  const has = (n: number) => plain(names[n - 1]).includes(want);
  const matches = round.boards.flatMap((b, i) => (has(b.white) || has(b.black) ? [i] : []));
  if (!matches.length) return { error: 'notFound', value };
  return matches.length === 1 ? { board: matches[0] } : { matches: matches.slice(0, 10) };
}

/** The first game whose result differs between two states of the same rounds. */
export function changed(before: Round[], after: Round[]): { round: number; board: number } | null {
  for (let round = 0; round < after.length; round++) {
    const board = after[round].boards.findIndex((b, i) => before[round]?.boards[i] !== undefined && before[round].boards[i].result !== b.result);
    if (board >= 0) return { round, board };
  }
  return null;
}

/** Why the next round cannot be paired yet, with where to look. */
export function pairingBlock(rounds: Round[]):
  | { missing: number; round: number }
  | { adjourned: { round: number; board: number } }
  | null {
  for (let i = 0; i < rounds.length; i++) {
    const missing = rounds[i].boards.filter((b) => !b.result).length;
    if (missing) return { missing, round: i };
  }
  const older = firstAdjourned(rounds.slice(0, -1));
  return older ? { adjourned: older } : null;
}

/**
 * Which of the three warnings a change to a past round gets (FIDE C.04.2 4.3):
 * 1, the next round is paired and not begun; 2, the change still feeds a
 * pairing; 3, found later than that. `round` counts from 0.
 */
export function pastCase(rounds: Round[], round: number): 1 | 2 | 3 {
  const later = rounds.length - 1 - round;
  const begun = rounds[rounds.length - 1].boards.some((b) => b.result);
  if (later === 1) return begun ? 2 : 1;
  return later === 2 && !begun ? 2 : 3;
}

export function firstAdjourned(rounds: Round[]) {
  for (let round = 0; round < rounds.length; round++) {
    const board = rounds[round].boards.findIndex((b) => b.result === 'adjourned');
    if (board >= 0) return { round, board };
  }
  return null;
}
