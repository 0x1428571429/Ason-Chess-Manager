// The result entry spec's cases, on the logic behind the window.
import { expect, test } from 'bun:test';
import type { Round } from '../src/lib/api';
import { changed, jump, listed, nextMissing, pairingBlock, readKey, tally, type Results } from '../src/lib/entry';

const press = (code: string, key: string, shiftKey = false) => readKey({ code, key, shiftKey });
const round = (...results: Results): Round => ({
  boards: results.map((result, i) => ({ white: i * 2 + 1, black: i * 2 + 2, result, manual: false })),
  byes: [],
});

test('digits are read by their place, with and without an input method', () => {
  expect(press('Digit1', '1')).toEqual({ result: 'whiteWins' });
  expect(press('Digit2', 'Process')).toEqual({ result: 'draw' });
  expect(press('Numpad3', '3')).toEqual({ result: 'blackWins' });
  expect(press('Digit4', '4')).toEqual({ result: 'whiteForfeitWin' });
  expect(press('Digit6', '6')).toEqual({ result: 'doubleForfeit' });
  expect(press('Digit7', '7')).toEqual({ result: 'adjourned' });
  expect(press('Digit0', '0')).toBe('skip');
  expect(press('Digit8', '8')).toBe('special');
  expect(press('Digit9', '9')).toBeNull();
  expect(press('Delete', 'Delete')).toEqual({ result: null });
});

test('shift on the top row means not rated, on every layout', () => {
  expect(press('Digit2', '@', true)).toEqual({ result: 'drawUnrated' });
  expect(press('Digit4', '$', true)).toBeNull();
  // French: unshifted keys type & é ", shifted ones the digits.
  expect(press('Digit1', '&')).toEqual({ result: 'whiteWins' });
  expect(press('Digit2', 'é')).toEqual({ result: 'draw' });
  expect(press('Digit1', '1', true)).toEqual({ result: 'whiteWinUnrated' });
  expect(press('Digit3', 'Process', true)).toEqual({ result: 'blackWinUnrated' });
});

test('the number pad counts only while it types digits, and has no shift', () => {
  expect(press('Numpad5', '5')).toEqual({ result: 'blackForfeitWin' });
  expect(press('Numpad5', 'Clear')).toBeNull();
  expect(press('Numpad0', 'Insert')).toBeNull();
  expect(press('Numpad1', '1', true)).toBeNull();
});

test('the next missing game wraps around and ends', () => {
  expect(nextMissing([null, null, null], -1)).toBe(0);
  // T06: from the last board back to the only one left.
  expect(nextMissing(['whiteWins', 'draw', 'blackWins', null, 'whiteForfeitWin'], 4)).toBe(3);
  expect(nextMissing(['whiteWins', 'adjourned'], 0)).toBe(-1);
});

test('the missing view keeps the focused game until the focus leaves', () => {
  const results: Results = ['whiteWins', 'draw', null];
  expect(listed(results, true, 1)).toEqual([1, 2]);
  expect(listed(results, true, 2)).toEqual([2]);
  expect(listed(['draw'], true, -1)).toEqual([]);
  expect(listed(results, false, 0)).toEqual([0, 1, 2]);
});

test('progress counts adjourned games apart', () => {
  expect(tally(['whiteWins', 'adjourned', null])).toMatchObject({ entered: 1, adjourned: 1, total: 3, complete: false });
  expect(tally(['whiteWins', 'draw']).complete).toBe(true);
});

test('jumping by board, starting number and name', () => {
  const r = round(null, null, null);
  const names = ['Ann Lee', 'Bo', 'Cai', 'Dan', 'Eve Ann', 'Fay'];
  expect(jump('2', r, names)).toEqual({ board: 1 });
  expect(jump('120', r, names)).toEqual({ error: 'noSuchBoard', value: '120' });
  expect(jump('#4', r, names)).toEqual({ board: 1 });
  expect(jump('#37', r, names)).toEqual({ error: 'noGameFor', value: '37' });
  expect(jump('annlee', r, names)).toEqual({ board: 0 });
  expect(jump('ann', r, names)).toEqual({ matches: [0, 2] });
  expect(jump('zed', r, names)).toEqual({ error: 'notFound', value: 'zed' });
  expect(jump('  ', r, names)).toBeNull();
});

test('undo finds the game it changed', () => {
  expect(changed([round('draw', 'draw')], [round('draw', 'blackWins')])).toEqual({ round: 0, board: 1 });
  expect(changed([round('draw')], [round('draw')])).toBeNull();
});

test('what stops the next pairing', () => {
  expect(pairingBlock([round('draw', null, null)])).toEqual({ missing: 2, round: 0 });
  expect(pairingBlock([round('adjourned')])).toBeNull();
  expect(pairingBlock([round('adjourned'), round('draw')])).toEqual({ adjourned: { round: 0, board: 0 } });
});
