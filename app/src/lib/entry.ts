import type { GameResult, Round } from './api';

/** What the arbiter types: the result of the focused game, or a move. */
export type Press = { code: string; key: string; shiftKey: boolean };
export type Entry = { result: GameResult | null } | 'skip' | 'special';

const RATED: GameResult[] = ['whiteWins', 'draw', 'blackWins', 'whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit', 'adjourned'];
const UNRATED: GameResult[] = ['whiteWinUnrated', 'drawUnrated', 'blackWinUnrated'];
/** Behind key 8: played, but not scored as a win, draw and loss. */
export const SPECIAL: GameResult[] = ['halfZero', 'zeroHalf', 'zeroZero'];

/**
 * The digit of the key that was pressed, by its place on the keyboard: an input
 * method or a French layout does not change it. A number pad key that is not
 * typing its digit (number lock off, or held with Shift) is not one.
 */
export function digitOf({ code, key }: Press): number | null {
  const found = /^(Digit|Numpad)([0-9])$/.exec(code);
  if (!found || (found[1] === 'Numpad' && key !== found[2] && key !== 'Process')) return null;
  return Number(found[2]);
}

/** Shift with a digit of the top row is the unrated result; the pad has no Shift. */
export function readKey(press: Press): Entry | null {
  if (press.key === 'Delete' || press.key === 'Backspace') return { result: null };
  const n = digitOf(press);
  if (n === null) return null;
  if (press.shiftKey) return press.code.startsWith('Digit') && n >= 1 && n <= 3 ? { result: UNRATED[n - 1] } : null;
  if (n === 0) return 'skip';
  if (n === 8) return 'special';
  return n <= 7 ? { result: RATED[n - 1] } : null;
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
    const board = Number(value) - 1;
    return round.boards[board] ? { board } : { error: 'noSuchBoard', value };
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

export function firstAdjourned(rounds: Round[]) {
  for (let round = 0; round < rounds.length; round++) {
    const board = rounds[round].boards.findIndex((b) => b.result === 'adjourned');
    if (board >= 0) return { round, board };
  }
  return null;
}
