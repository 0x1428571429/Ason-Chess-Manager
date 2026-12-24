// How an event stands, and what the app remembers about the list of them.
import type { Tournament } from './api';
import { over } from './steps';

export type Status = 'preparing' | 'running' | 'over' | 'archived';
export const statusOf = (t: Tournament): Status => (t.archived ? 'archived' : !t.rounds.length ? 'preparing' : over(t) ? 'over' : 'running');

/** An event whose last day is this long past is offered for the archive. */
const STALE_DAYS = 30;
export function stale(t: Tournament, now = Date.now()) {
  const ended = Date.parse(`${t.info.endDate}T00:00:00`);
  if (t.archived || t.trashed || !Number.isFinite(ended)) return false;
  return Math.round((new Date(now).setHours(0, 0, 0, 0) - ended) / 86_400_000) > STALE_DAYS;
}

export const recentEvents = (): string[] => JSON.parse(localStorage.getItem('recent') ?? '[]') as string[];
export function opened(id: string | undefined) {
  if (id) localStorage.setItem('recent', JSON.stringify([id, ...recentEvents().filter((x) => x !== id)].slice(0, 10)));
}

/** When the pages of an event were last written out for others to read. */
export const publishedAt = (id: string | undefined) => Number(localStorage.getItem(`published:${id ?? ''}`)) || 0;
export const publishing = (id: string | undefined) => localStorage.setItem(`published:${id ?? ''}`, String(Date.now()));

/** Who is at this computer, noted on every step. */
export const operator = () => ({ who: localStorage.getItem('operator') ?? '', device: localStorage.getItem('device') ?? '' });
export const DEFAULT_MINUTES = 10;
export const snapshotMinutes = () => Number(localStorage.getItem('snapshotMinutes')) || DEFAULT_MINUTES;

/** The place of the n-th event on show, for Ctrl+1 … Ctrl+9. */
export const nth = (all: Tournament[], n: number) => all.flatMap((t, i) => (t.trashed || t.archived ? [] : [i]))[n - 1];
export const firstLive = (all: Tournament[]) => Math.max(0, all.findIndex((t) => !t.trashed));
