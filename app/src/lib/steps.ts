import type { Tournament } from './api';
import type { Key } from './i18n';

/** The order an event is run in. The big screen is a tool, not a step. */
export const STEPS = ['settings', 'invite', 'players', 'pairings', 'standings'] as const;
export type Step = (typeof STEPS)[number];

export interface Next { text: Key; n?: number; goto?: Step; pair?: boolean }

const unfinished = (t: Tournament) => (t.rounds.at(-1)?.boards ?? []).filter((b) => !b.result).length;
export const over = (t: Tournament) => t.rounds.length > 0 && t.rounds.length >= t.roundsPlanned && !unfinished(t);

export function done(t: Tournament, step: Step): boolean {
  if (step === 'settings') return !!t.info.startDate;
  if (step === 'invite') return t.players.length >= 2;
  if (step === 'players') return t.rounds.length > 0;
  return over(t);
}

/** The one thing to do now, and where it is done. */
export function next(t: Tournament): Next {
  if (t.cancelled) return { text: 'nextRestore', goto: 'settings' };
  if (t.registrations.length) return { text: 'nextReview', n: t.registrations.length, goto: 'players' };
  if (!t.rounds.length) {
    if (!t.info.startDate) return { text: 'nextDetails', goto: 'settings' };
    if (t.players.length < 2) return { text: 'nextInvite', goto: 'invite' };
    if (!t.players.some((p) => p.present)) return { text: 'nextCheckIn', goto: 'players' };
    return { text: 'nextFirstRound', pair: true };
  }
  const open = unfinished(t);
  if (open) return { text: 'nextResults', n: open, goto: 'pairings' };
  if (!over(t)) return { text: 'nextPair', n: t.rounds.length + 1, pair: true };
  return { text: 'nextPublish', goto: 'standings' };
}
