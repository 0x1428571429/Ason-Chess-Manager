/** S26: where the round stands, for the status bar and the step bar. */
import type { RoundState, Tournament } from './api';
import { noted } from './checklist';
import { invoke } from './api';
import type { Key } from './i18n';
import type { List } from './print';

export const stateOf = (t: Tournament, round: number): RoundState => t.roundStates?.[round - 1] ?? 'notPaired';

export const missingResults = (t: Tournament, round: number) => (t.rounds[round - 1]?.boards ?? []).filter((b) => !b.result || b.result === 'adjourned').length;

export type Goes = 'pair' | 'results' | 'print' | 'standings';
export interface Status { text: Key; n?: number; m?: number; goes: Goes; key: 'F6' | 'F7' | 'F5' | 'Ctrl+P' }

/** The sentence of the bottom bar (S26, second research round). */
export function statusOf(t: Tournament): Status | null {
  if (t.cancelled) return null;
  const last = t.rounds.length;
  const pairing = (round: number): Status => ({ text: 'cyStatusNotPaired', n: round, goes: 'pair', key: 'F6' });
  if (!last || t.rounds[last - 1].partial && !missingResults(t, last)) return pairing(last || 1);
  const state = stateOf(t, last);
  if (state === 'draft') return { text: 'cyStatusDraft', n: last, goes: 'print', key: 'Ctrl+P' };
  if (state === 'reviewed') return { text: 'cyStatusReviewed', n: last, goes: 'print', key: 'Ctrl+P' };
  if (state === 'published') return { text: 'cyStatusResults', n: last, m: missingResults(t, last), goes: 'results', key: 'F7' };
  if (last < t.roundsPlanned) return { text: 'cyStatusDone', n: last, m: last + 1, goes: 'pair', key: 'F6' };
  return { text: 'cyStatusOver', goes: 'standings', key: 'F5' };
}

/** Who has not checked in for a round still to be paired. */
export function unchecked(t: Tournament): number {
  if (!t.numbering?.checkIn || t.rounds.length >= t.roundsPlanned) return 0;
  if (t.rounds.length && stateOf(t, t.rounds.length) !== 'complete') return 0;
  return t.players.filter((p) => !p.present && p.withdrawnFromRound === undefined).length;
}

export const pairingsKey = (name: string) => `pairingsOutput:${name}`;

/** Putting a pairing list on paper or into a file makes its round public. */
export async function markPrinted(index: number, t: Tournament, lists: List[], rounds: (number | undefined)[]): Promise<Tournament[] | null> {
  // The pre-event checklist ticks what has been printed (S32).
  const kept = t.archived ? undefined : noted(t.checklist ?? {}, lists);
  const ticked = kept && await invoke<Tournament[]>('set_checklist', { index, checklist: kept }).catch(() => null);
  if (!lists.includes('pairings') && !lists.includes('alphaPairings')) return ticked ?? null;
  if (rounds.some((r) => (r ?? t.rounds.length) === t.rounds.length)) localStorage.setItem(pairingsKey(t.name), String(t.rounds.length));
  const due = [...new Set(rounds.map((r) => r ?? t.rounds.length))].filter((r) => stateOf(t, r) === 'draft' || stateOf(t, r) === 'reviewed');
  if (!due.length || t.archived) return ticked ?? null;
  // Printing went well; a list that cannot be marked is not worth an error.
  return invoke<Tournament[]>('mark_printed', { index, rounds: due }).catch(() => null);
}
