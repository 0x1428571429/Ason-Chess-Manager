// Invented players, to try the screen out before there is an event.
import type { ShowData } from '../../lib/show';

const names = ['Ada Ahn', 'Boris Bell', 'Cleo Cruz', 'Dan Dorn', 'Eve Elm', 'Finn Fox', 'Gus Gale', 'Hana Holt'];
const person = (i: number) => ({ name: names[i], rating: 1900 - i * 25, unit: null, id: null });

export const sampleData: ShowData = {
  event: 'Sample Open',
  round: 1,
  coming: null,
  finished: false,
  games: [0, 1, 2, 3].map((i) => ({ board: i + 1, white: person(i), black: person(i + 4), points: [0, 0], result: i ? null : 'whiteWins' })),
  sitting: [],
  seats: names.map((name, i) => ({ name, board: (i % 4) + 1, white: i < 4 })),
  standings: names.map((_, i) => ({ rank: i + 1, player: person(i), points: i ? 0 : 1, tie_break: 0 })),
};
