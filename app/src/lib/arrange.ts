import type { Player } from './api';
import { latinSpelling, searchKeys } from './names';

export type SortKey = 'number' | 'name' | 'rating' | 'club' | 'level' | 'grade';
export interface Listed { player: Player; number: number }

/** The players table as asked for. Each keeps its starting number, which is
 *  what every command takes. */
export function arrange(players: Player[], find: string, sort: SortKey, language: string): Listed[] {
  const wanted = find.trim().toLowerCase();
  const rows: Listed[] = [];
  players.forEach((player, i) => {
    const text = [...searchKeys(player), player.club, player.federation, player.reference, player.fideId ?? '', i + 1];
    if (!wanted || text.join('\n').toLowerCase().includes(wanted)) rows.push({ player, number: i + 1 });
  });
  if (sort === 'number') return rows;
  if (sort === 'rating') return rows.sort((a, b) => (b.player.rating ?? 0) - (a.player.rating ?? 0) || a.number - b.number);
  // One collator for the whole sort: localeCompare builds one per pair.
  const order = new Intl.Collator(language);
  // Names go by their Latin spelling where there is one (S33 1.2).
  const key = (p: Player) => (sort === 'name' ? latinSpelling(p) || p.name : String(p[sort] ?? ''));
  return rows.sort((a, b) => order.compare(key(a.player), key(b.player)) || a.number - b.number);
}
