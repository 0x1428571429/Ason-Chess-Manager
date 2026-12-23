import type { Board, GameResult } from './api';

// The keys arbiters already know.
export const KEYS: Record<string, GameResult | null> = {
  '1': 'whiteWins', '2': 'draw', '3': 'blackWins',
  '4': 'whiteForfeitWin', '5': 'blackForfeitWin', '6': 'doubleForfeit', Backspace: null,
};

/** A result slip typed as "board code", such as "12 1". Slips come in any order. */
export function readSlip(text: string, boards: Board[]): { board: number; result: GameResult } | null {
  const [, number, code] = text.match(/^\s*(\d+)[\s,.\-]+([1-6])\s*$/) ?? [];
  const board = Number(number) - 1;
  return code && boards[board] ? { board, result: KEYS[code]! } : null;
}

/** Board places still waiting for a result. */
export const waiting = (boards: Board[]) => boards.flatMap((b, i) => (b.result ? [] : [i]));
