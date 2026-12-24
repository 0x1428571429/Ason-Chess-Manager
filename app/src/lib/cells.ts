import type { ByeType, Tournament } from './api';

export interface Cell { opponent: number | null; color: 'w' | 'b' | ''; score: string; bye?: ByeType }

const SCORES = {
  whiteWins: ['1', '0'], draw: ['½', '½'], blackWins: ['0', '1'],
  whiteForfeitWin: ['+', '−'], blackForfeitWin: ['−', '+'], doubleForfeit: ['−', '−'],
  whiteWinUnrated: ['1', '0'], drawUnrated: ['½', '½'], blackWinUnrated: ['0', '1'], halfZero: ['½', '0'], zeroHalf: ['0', '½'], zeroZero: ['0', '0'], adjourned: ['*', '*'],
} as const;
const BYES = { pairing: '1', full: '1', half: '½', zero: '0' } as const;

/** What each player did in each paired round, by starting number then round. */
export function cells(tournament: Tournament): Cell[][] {
  const table: Cell[][] = tournament.players.map(() => []);
  tournament.rounds.forEach((round, r) => {
    for (const board of round.boards) {
      const score = board.result ? SCORES[board.result] : ['', ''];
      table[board.white - 1][r] = { opponent: board.black, color: 'w', score: score[0] };
      table[board.black - 1][r] = { opponent: board.white, color: 'b', score: score[1] };
    }
    for (const bye of round.byes) {
      // The free round of a round robin scores nothing.
      const score = tournament.system === 'roundRobin' ? '' : BYES[bye.kind];
      table[bye.player - 1][r] = { opponent: null, color: '', score, bye: bye.kind };
    }
  });
  return table;
}

/** A round of a Swiss as chess-results writes it: `12w1`, and `-1`, `h½` or
 *  `z0` for a round without a game. A forfeit is `+` or `-` alone. */
export function crossText(c: Cell, opponent: number, tournament: Tournament, letters = { w: 'w', b: 'b' }): string {
  if (c.opponent !== null) {
    if (c.score === '+') return '+';
    if (c.score === '−') return '-';
    return `${opponent}${letters[c.color as 'w' | 'b']}${c.score}`;
  }
  if (c.bye === 'pairing') return `-${{ win: '1', draw: '½', loss: '0' }[tournament.byeRules.pabPoints]}`;
  return { full: 'f1', half: 'h½', zero: 'z0' }[c.bye!];
}

/** A game of a round robin; struck out of the table when a player was. */
export const robinText = (score: string, struck: boolean) => (struck ? `(${score || '·'})` : score || '·');
