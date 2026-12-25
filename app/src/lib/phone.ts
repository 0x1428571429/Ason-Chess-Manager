// S28: results sent from phones, as the interface sees them.
import type { GameResult } from './api';

export type Source = 'player' | 'deputy' | 'board';
export type Side = 'white' | 'black';
export interface Report { id: number; round: number; board: number; source: Source; side: Side | null; by: string; result: GameResult; at: number }
export interface Row {
  round: number; board: number; number: number; white: number; black: number;
  kind: 'agreed' | 'oneSide' | 'disagree' | 'conflict' | 'deputy' | 'board';
  side: Side | null; result: GameResult | null; recorded: GameResult | null; recordedAt: number | null; reports: Report[]; held: boolean;
}
export interface Deputy { name: string; from: number; to: number; code: string }
export interface PhoneSettings { selfReport: boolean; cardDirect: boolean; deputyReview: boolean; deputies: Deputy[] }
export type Phone = PhoneSettings & { reports: unknown[] };

export type Action =
  | { do: 'accept'; round: number; board: number; result: GameResult | null }
  | { do: 'reject'; round: number; board: number }
  | { do: 'hold'; round: number; board: number; held: boolean }
  | { do: 'acceptAll'; agreed: boolean };

export const phoneInUse = (phone?: Phone) => !!phone && (phone.selfReport || phone.deputies.length > 0 || phone.reports.length > 0);

/** Keys 1–6 of the result entry (S01), in order. */
export const KEYED: GameResult[] = ['whiteWins', 'draw', 'blackWins', 'whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit'];
