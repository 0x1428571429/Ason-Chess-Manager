import type { Tournament } from '../../lib/api';
import type { Entry } from '../../lib/ratings';

/** The starting number of this person, when already entered. */
export function rowOf(tournament: Tournament, entry: Entry) {
  return tournament.players.findIndex((p) => (entry.fideId != null && p.fideId === entry.fideId)
    || (!!entry.nationalId && p.nationalId === entry.nationalId)) + 1;
}
