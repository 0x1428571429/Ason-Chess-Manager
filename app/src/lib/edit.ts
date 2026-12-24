import type { Player } from './api';
import type { Move } from '../components/Cell';

export const FIELDS = ['name', 'rating', 'club'] as const;
export type Field = (typeof FIELDS)[number];
/** The columns typed in, from left to right. */
const COLUMNS = ['number', ...FIELDS] as const;
export interface At { number: number; field: (typeof COLUMNS)[number] }

/** The player with one field typed over, or null when the text cannot be it. */
export function typed(player: Player, field: Field, text: string): Player | null {
  const value = text.trim();
  if (field === 'rating') {
    if (!value) return { ...player, rating: null };
    return /^\d{1,4}$/.test(value) ? { ...player, rating: Number(value) } : null;
  }
  return { ...player, [field]: value };
}

/** The cell after this one; `rows` are player numbers in the order shown. */
export function move(rows: number[], at: At, to: Move): At | null {
  if (to === 'down') {
    const next = rows[rows.indexOf(at.number) + 1];
    return next === undefined ? null : { ...at, number: next };
  }
  const field = COLUMNS[COLUMNS.indexOf(at.field) + (to === 'right' ? 1 : -1)];
  return field ? { ...at, field } : null;
}

/** Where a player stands now. Before round 1 an edit can renumber everyone, so
 *  the next cell is found by who it belongs to, never by the old number. */
export function numberOf(players: Player[], who: Player): number {
  const sought = JSON.stringify(who);
  return players.findIndex((p) => JSON.stringify(p) === sought) + 1;
}
