import type { Strings } from '../results/strings';
import { BYE, SHOWN } from '../results/table';
import type { Copy, Keys } from './event';

type Player = { id: number; number: number; name?: string; latinName?: string };
export type Event = Copy & {
  name?: string;
  players?: Player[];
  rounds?: { number: number; boards: { table: number; white: number; black: number; result?: string }[]; byes: { player: number; kind: string }[] }[];
  standings?: { rank: number; player: number; points: number }[];
};

/** The boards of a round, or with no round the standings. */
export function rows(event: Event, round: number | null, T: Strings): (string | number)[][] {
  const players = new Map(event.players?.map((p) => [p.id, p]));
  const name = (id: number) => { const p = players.get(id); return p?.name ?? p?.latinName ?? `#${p?.number ?? '?'}`; };
  if (round === null) return (event.standings ?? []).map((s) => [s.rank, name(s.player), s.points]);
  const shown = event.rounds?.find((r) => r.number === round);
  // A word from a later version is shown as unknown rather than failing.
  const result = (r?: string) => (!r ? '–' : r === 'adjourned' ? T.adjourned : (SHOWN[r] ?? '?'));
  return [
    ...(shown?.boards ?? []).map((b) => [b.table, name(b.white), result(b.result), name(b.black)]),
    ...(shown?.byes ?? []).map((b) => ['—', name(b.player), b.kind === 'zero' ? T.absent : T.bye + (BYE[b.kind] ?? ''), '']),
  ];
}

/** `{"encryption":{"1":"64 hex"},"signing":{"1":"64 hex"}}`; signing keys are the public halves. */
export function readKeys(text: string): Keys {
  const all = JSON.parse(text);
  const side = (keys: Record<string, string>) => Object.fromEntries(Object.entries(keys).map(([id, hex]) => {
    if (!/^[0-9a-f]{64}$/i.test(hex)) throw new Error('badKeys');
    return [id, Uint8Array.from(hex.match(/../g)!, (b) => parseInt(b, 16))];
  }));
  return { encryption: side(all.encryption), signing: side(all.signing) };
}
