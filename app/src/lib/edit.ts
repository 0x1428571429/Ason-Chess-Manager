import type { Player } from './api';
import type { Move } from '../components/Cell';
import { chineseName, latinSpelling } from './names';

export const FIELDS = ['name', 'localName', 'latinName', 'rating', 'club', 'level', 'grade'] as const;
export type Field = (typeof FIELDS)[number];
/** The columns typed in, from left to right. */
const COLUMNS = ['number', ...FIELDS] as const;
export interface At { number: number; field: (typeof COLUMNS)[number] }
/** The columns of the table as it is outside a Chinese screen or event. */
const SHOWN: At['field'][] = ['number', 'name', 'rating', 'club'];

/** The player with one field typed over, or null when the text cannot be it. */
export function typed(player: Player, field: Field, text: string): Player | null {
  const value = text.trim();
  if (field === 'rating') {
    if (!value) return { ...player, rating: null };
    return /^\d{1,4}$/.test(value) ? { ...player, rating: Number(value) } : null;
  }
  // The Chinese column writes the name itself unless that is a Latin one.
  if (field === 'localName' && (!player.name || chineseName(player) === player.name)) return value ? { ...player, name: value, localName: '' } : null;
  if (field === 'latinName' && !player.latinName && latinSpelling(player) === player.name) return value ? { ...player, name: value } : null;
  return { ...player, [field]: value };
}

/** The cell after this one; `rows` are player numbers in the order shown. */
export function move(rows: number[], at: At, to: Move, columns: readonly At['field'][] = SHOWN): At | null {
  if (to === 'down') {
    const next = rows[rows.indexOf(at.number) + 1];
    return next === undefined ? null : { ...at, number: next };
  }
  const field = columns[columns.indexOf(at.field) + (to === 'right' ? 1 : -1)];
  return field ? { ...at, field } : null;
}

/** Where a player stands now. Before round 1 an edit can renumber everyone, so
 *  the next cell is found by who it belongs to, never by the old number. */
export function numberOf(players: Player[], who: Player): number {
  const sought = JSON.stringify(who);
  return players.findIndex((p) => JSON.stringify(p) === sought) + 1;
}
