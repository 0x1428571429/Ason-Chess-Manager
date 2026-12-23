import { expect, test } from 'bun:test';
import { seatsByName } from '../src/lib/seats';

const names = ['Zhang', 'Abbot', 'Émile', 'Fox'];
const round = { boards: [{ white: 1, black: 2 }, { white: 3, black: 4 }], byes: [] };

test('the wall list has every paired player once, in name order, with board and colour', () => {
  const seats = seatsByName(round, (n) => names[n - 1], 'fr');
  expect(seats.map((s) => names[s.player - 1])).toEqual(['Abbot', 'Émile', 'Fox', 'Zhang']);
  expect(seats[0]).toEqual({ player: 2, board: 1, white: false, opponent: 1 });
  expect(seats[1]).toEqual({ player: 3, board: 2, white: true, opponent: 4 });
});
