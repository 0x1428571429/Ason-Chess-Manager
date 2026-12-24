/** A score as the core sends it: per half-move the notation, the squares
 *  ("e2e4", "e7e8q", "" for a passed turn) and the comment. */
export interface Score { white: string; black: string; result: string; start: string | null; line: [string, string, string][]; pgn: string }

/** 64 squares from a8 to h1; capitals are white, "" is empty. */
export type Squares = string[];

const START = 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR';
const at = (name: string) => (8 - Number(name[1])) * 8 + name.charCodeAt(0) - 97;

export const squareName = (i: number) => `${'abcdefgh'[i % 8]}${8 - Math.floor(i / 8)}`;

export function placed(fen: string | null): Squares {
  return (fen ?? START).split(' ')[0].split('/').flatMap((rank) => [...rank].flatMap((c) => (c >= '1' && c <= '8' ? Array<string>(Number(c)).fill('') : [c])));
}

/** The board after a move the core has already found legal. */
export function moved(before: Squares, uci: string): Squares {
  if (!uci) return before;
  const after = [...before];
  const [from, to] = [at(uci.slice(0, 2)), at(uci.slice(2, 4))];
  const piece = after[from];
  const pawn = piece.toLowerCase() === 'p';
  // En passant takes the pawn beside, castling brings the rook over.
  if (pawn && from % 8 !== to % 8 && !after[to]) after[from - (from % 8) + (to % 8)] = '';
  if (piece.toLowerCase() === 'k' && Math.abs(to - from) === 2) {
    const rook = to > from ? from + 3 : from - 4;
    after[(from + to) / 2] = after[rook];
    after[rook] = '';
  }
  after[from] = '';
  const promoted = uci[4];
  after[to] = promoted ? (piece === 'P' ? promoted.toUpperCase() : promoted) : piece;
  return after;
}

/** The number to write before a half-move, given where the game starts. */
export function moveNumber(start: string | null, ply: number): string {
  const fields = start?.split(' ');
  const black = fields?.[1] === 'b' ? 1 : 0;
  const number = Number(fields?.[5] ?? 1) + Math.floor((ply + black) / 2);
  if ((ply + black) % 2 === 0) return `${number}.`;
  return ply === 0 ? `${number}…` : '';
}
