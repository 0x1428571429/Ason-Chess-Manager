import type { Round } from './api';

/** The table the game at `index` is played on: emptied tables keep their number. */
export const boardNumber = (round: { vacated?: number[] }, index: number) =>
  [...(round.vacated ?? [])].sort((a, b) => a - b).reduce((n, empty) => (empty <= n ? n + 1 : n), index + 1);

export interface Seat { player: number; board: number; white: boolean; opponent: number }

/** The wall list: every paired player once, in name order, to find one's board. */
export function seatsByName(round: Round, name: (number: number) => string, language: string): Seat[] {
  const order = new Intl.Collator(language);
  return round.boards
    .flatMap((b, i) => [
      { player: b.white, board: boardNumber(round, i), white: true, opponent: b.black },
      { player: b.black, board: boardNumber(round, i), white: false, opponent: b.white },
    ])
    .sort((a, b) => order.compare(name(a.player), name(b.player)));
}
