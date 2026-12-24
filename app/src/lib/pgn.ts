import { SHOWN, type GameResult, type Round, type ScoreMark } from './api';

/** What `pgn_preview` says of each game of a file. */
export interface PgnRow {
  white: string; black: string; result: string;
  at: [number, number] | null; table: number | null; paired: [number, number] | null;
  moves: number; import: boolean;
  problems: (
    | { kind: 'colours' | 'noGame' | 'broken' | 'badFen' | 'variant' | 'duplicate' }
    | { kind: 'result'; recorded: string }
    | { kind: 'round'; tagged: number }
    | { kind: 'illegal'; number: number; white: boolean; san: string }
  )[];
}
export interface PgnChoice { at?: [number, number]; confirm?: boolean; useTable?: boolean; takeResult?: boolean; tagsOnly?: boolean }

/** The imported score of the game at `index`, while its two still sit there. */
export function gameOf(round: Round, index: number): ScoreMark | undefined {
  const board = round.boards[index];
  return [board.white, board.black].map((n) => round.games?.[n]).find((g) => g
    && Math.min(g.white, g.black) === Math.min(board.white, board.black) && Math.max(g.white, g.black) === Math.max(board.white, board.black));
}

const AS_PGN: Partial<Record<GameResult, string>> = {
  whiteWins: '1-0', whiteWinUnrated: '1-0', whiteForfeitWin: '1-0',
  blackWins: '0-1', blackWinUnrated: '0-1', blackForfeitWin: '0-1',
  draw: '1/2-1/2', drawUnrated: '1/2-1/2',
};

/** How a PGN result is written for people. */
export const shownPgn = (result: string) => (result === '1/2-1/2' ? '½-½' : result);

/** The recorded result when the score says otherwise. */
export function disagrees(game: ScoreMark, result: GameResult | null): string | null {
  if (!result || result === 'adjourned' || game.result === '*') return null;
  return AS_PGN[result] === game.result ? null : shownPgn(AS_PGN[result] ?? SHOWN[result].replaceAll(' ', ''));
}
