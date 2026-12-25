// The five steps of the guide in the sample event (S32). Each is done when the
// event itself shows it; nothing is taken from a button having been pressed.
import type { Tournament } from './api';

export interface Seen { standings: boolean; printing: boolean }

export function stepDone(step: number, t: Tournament, seen: Seen): boolean {
  const recorded = t.rounds[3]?.boards.filter((b) => b.result).length ?? 0;
  return [recorded >= 3, seen.standings, t.rounds.length >= 5, seen.printing, t.players.length > 24][step - 1] ?? false;
}

export const STEPS_IN_GUIDE = 5;
export const guideStep = () => Number(localStorage.getItem('guide.step')) || 0;
export const setGuideStep = (step: number) => localStorage.setItem('guide.step', String(step));
