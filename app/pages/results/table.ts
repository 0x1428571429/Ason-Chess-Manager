import type { Score } from '../../src/lib/replay';
import { boardNumber } from '../../src/lib/seats';
import type { Strings } from './strings';

/** What `results_page` and `/data.json` carry; see docs/share-format.md. */
export type Published = {
  name: string;
  cancelled?: boolean;
  info?: { prizes?: string };
  players: { name: string }[];
  rounds: { vacated?: number[]; boards: { white: number; black: number; result?: string | null; game?: Score }[]; byes: { player: number; kind: string }[] }[];
  standings: { rank: number; number: number; points: number | string }[];
};
export type Tab = 'p' | 's';

export const SHOWN: Record<string, string> = { halfZero: '½ - 0', zeroHalf: '0 - ½', zeroZero: '0 - 0', whiteWins: '1 - 0', draw: '½ - ½', blackWins: '0 - 1', whiteForfeitWin: '+ - -', blackForfeitWin: '- - +', doubleForfeit: '- - -', whiteWinUnrated: '1 - 0 ⁿ', drawUnrated: '½ - ½ ⁿ', blackWinUnrated: '0 - 1 ⁿ' };
export const BYE: Record<string, string> = { half: ' (½)', full: ' (1)' };

/** The standings, or the boards of the latest round. */
export function rows(data: Published, tab: Tab, T: Strings): (string | number)[][] {
  const name = (n: number) => data.players[n - 1].name;
  if (tab === 's') return data.standings.map((x) => [x.rank, name(x.number), x.points]);
  const round = data.rounds.at(-1);
  if (!round) return [];
  return [
    ...round.boards.map((b, i) => [boardNumber(round, i), name(b.white), b.result === 'adjourned' ? T.adjourned : b.result ? SHOWN[b.result] : '–', name(b.black)]),
    ...round.byes.map((b) => ['—', name(b.player), b.kind === 'zero' ? T.absent : T.bye + (BYE[b.kind] ?? ''), '']),
  ];
}

/** The imported scores of the latest round, by table. */
export function scores(data: Published): { table: number; game: Score; title: string }[] {
  const round = data.rounds.at(-1);
  return (round?.boards ?? []).flatMap((b, i) => (b.game
    ? [{ table: boardNumber(round!, i), game: b.game, title: `${data.players[b.white - 1].name} – ${data.players[b.black - 1].name}` }] : []));
}
