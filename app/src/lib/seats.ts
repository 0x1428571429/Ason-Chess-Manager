import type { Round } from './api';

export interface Seat { player: number; board: number; white: boolean; opponent: number }

/** The wall list: every paired player once, in name order, to find one's board. */
export function seatsByName(round: Round, name: (number: number) => string, language: string): Seat[] {
  const order = new Intl.Collator(language);
  return round.boards
    .flatMap((b, i) => [
      { player: b.white, board: i + 1, white: true, opponent: b.black },
      { player: b.black, board: i + 1, white: false, opponent: b.white },
    ])
    .sort((a, b) => order.compare(name(a.player), name(b.player)));
}
