// S01 T30–T32: which warning a change to a past round gets.
import { expect, test } from 'bun:test';
import type { Round } from '../src/lib/api';
import { pastCase } from '../src/lib/entry';

const rounds = (paired: number, begun: boolean) => Array.from({ length: paired }, (_, i) => ({
  boards: [{ white: 1, black: 2, result: i < paired - 1 || begun ? 'draw' : null }],
  byes: [],
})) as unknown as Round[];

test('S01 T30–T32: the three cases of FIDE C.04.2 4.3, at their edges', () => {
  // Round 5 changed, by the latest round paired and whether it has a result.
  expect(pastCase(rounds(6, false), 4)).toBe(1);
  expect(pastCase(rounds(6, true), 4)).toBe(2);
  expect(pastCase(rounds(7, false), 4)).toBe(2);
  expect(pastCase(rounds(7, true), 4)).toBe(3);
  expect(pastCase(rounds(8, false), 4)).toBe(3);
});
