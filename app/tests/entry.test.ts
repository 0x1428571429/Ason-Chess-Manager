import { expect, test } from 'bun:test';
import { readSlip, waiting } from '../src/lib/entry';

const boards = [{ white: 1, black: 2, result: 'draw' }, { white: 3, black: 4, result: null }] as never;

test('a slip is read as board and code, in any order of boards', () => {
  expect(readSlip('2 1', boards)).toEqual({ board: 1, result: 'whiteWins' });
  expect(readSlip(' 1,3 ', boards)).toEqual({ board: 0, result: 'blackWins' });
  expect(readSlip('2-5', boards)).toEqual({ board: 1, result: 'blackForfeitWin' });
});

test('what could be a mistake is refused', () => {
  for (const text of ['', '2', '21', '3 1', '0 1', '2 7', '2 1 1', 'x 1']) expect(readSlip(text, boards)).toBeNull();
  expect(waiting(boards)).toEqual([1]);
});
