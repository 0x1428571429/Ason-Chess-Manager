import type { Standing, Tournament } from './api';

export interface MatchView { a: number; b: number; score: [number, number]; winner: number | null; playoffs: number }
export interface KnockoutView { groups: Standing[][]; stages: MatchView[][]; blocked: [number, number, number] | null }

export const FORMATS = ['swiss', 'doubleSwiss', 'roundRobin', 'groups', 'knockout'] as const;
export type Format = (typeof FORMATS)[number];

export const formatOf = (t: Tournament): Format =>
  t.knockout ? (t.knockout.groups ? 'groups' : 'knockout') : t.system === 'roundRobin' ? 'roundRobin' : t.twoGames ? 'doubleSwiss' : 'swiss';

/** Makes the event this format, only before round 1; answers what the last call did. */
export async function applyFormat<T>(call: (name: string, args: Record<string, unknown>) => Promise<T>, index: number, format: Format, groups: number, qualifiers: number): Promise<T> {
  if (format === 'groups' || format === 'knockout') {
    return call('set_knockout', { index, groups: format === 'groups' ? groups : 0, qualifiers: format === 'groups' ? qualifiers : 0, games: 2 });
  }
  const made = await call('set_system', { index, system: format === 'roundRobin' ? 'roundRobin' : 'swiss' });
  return format === 'roundRobin' ? made : call('set_two_games', { index, on: format === 'doubleSwiss' });
}
