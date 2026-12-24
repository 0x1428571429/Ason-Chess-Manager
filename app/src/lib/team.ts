// Team events (S15): the changes and what the screens read back.
import { useEffect, useState } from 'react';
import { invoke, type GameResult, type Tournament } from './api';

export interface TeamRules {
  boards: number; ratingTop: number; matchPoints: { win: number; draw: number; loss: number };
  primary: 'mp' | 'gp'; pairBy: 'mp' | 'gp'; lineupLocked: boolean; byeMp: number | null; byeGp: number | null;
  forfeitGp: number | null; tieBreaks: TeamBreak[]; minGames: number | null; boardsByPerformance: boolean;
}
export interface Team { name: string; shortName: string; federation: string; club: string; captain: number | null; members: number[]; withdrawnFromRound?: number }
export interface TeamEvent { rules: TeamRules; teams: Team[] }
export type TeamBreak = 'mp' | 'gp' | 'direct' | 'sbMpGp' | 'sbMpMp' | 'sbGpGp' | 'buchholzMp' | 'buchholzGp' | 'wins' | 'boardCount';
export type Absent = 'white' | 'black' | 'both';

export interface Seat { players: [number | null, number | null]; board: number | null; result: GameResult | null }
export interface Match {
  table: number; white: number; black: number | null; forfeit: Absent | null; declared: [number, number] | null;
  mismatch: boolean; seats: Seat[]; gp: [number, number]; mp: [number, number]; complete: boolean;
}
export interface LineupView { team: number; boards: number[]; source: 'submitted' | 'previous' | 'order' }
export interface TeamView {
  teams: { rating: number; short: boolean; members: { number: number; games: number; points: number; reserve: boolean; free: boolean }[] }[];
  rounds: Match[][];
  next: LineupView[];
  standings: { rank: number; team: number; played: number; mp: number; gp: number; values: number[] }[];
  breaks: TeamBreak[];
  boards: { board: number; rank: number; player: number; team: number; games: number; points: number; percent: number; performance: number | null }[];
  minGames: number;
}

/** A score in halves as it is written: 5 is 2½. */
export const halves = (n: number) => `${Math.floor(n / 2) || (n % 2 ? '' : 0)}${n % 2 ? '½' : ''}`;

/** Read again whenever the event changes. */
export function useTeamView(index: number, tournament: Tournament, fail: (message: string) => void) {
  const [view, setView] = useState<TeamView | null>(null);
  useEffect(() => {
    let live = true;
    invoke<TeamView>('team_view', { index }).then((v) => { if (live) setView(v); }, (e) => fail(String(e)));
    return () => { live = false; };
  }, [index, tournament, fail]);
  // A view from before the latest change may name players who are gone.
  return view && view.teams.length === tournament.teams?.teams.length ? view : null;
}
