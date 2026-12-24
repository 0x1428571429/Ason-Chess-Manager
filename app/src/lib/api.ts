import { invoke } from '@tauri-apps/api/core';

export type System = 'swiss' | 'roundRobin';
export type GameResult = 'whiteWins' | 'draw' | 'blackWins' | 'whiteForfeitWin' | 'blackForfeitWin' | 'doubleForfeit'
  | 'whiteWinUnrated' | 'drawUnrated' | 'blackWinUnrated'
  | 'halfZero' | 'zeroHalf' | 'zeroZero' | 'adjourned';
export type ByeType = 'pairing' | 'full' | 'half' | 'zero';
export const TIE_BREAKS = [
  'buchholz', 'buchholzCut1', 'sonnebornBerger', 'directEncounter', 'wins', 'gamesWon', 'gamesWithBlack',
  'winsWithBlack', 'progressive', 'koya', 'averageOpponentRating', 'performance',
] as const;
export type TieBreak = (typeof TIE_BREAKS)[number];
export interface Player {
  name: string; rating: number | null; fideId: number | null; title: string; federation: string;
  birth: string; sex: string; club: string; contact: string; withdrawnFromRound?: number; enteredAtRound?: number; rrWithdrawalCounts?: boolean; requested: Record<string, ByeType>; answers: Record<string, string>; paid: boolean; present: boolean; reference: string;
}
export type Need = 'hidden' | 'optional' | 'required';
/** The same names and defaults as `op_core::FIELDS`. */
export const FIELDS = { birth: 'required', sex: 'required', federation: 'required', club: 'optional', fideId: 'optional', rating: 'optional', title: 'optional', contact: 'required' } as const;
export interface Question { label: string; options: string[]; required: boolean }
export interface Form { fields: Partial<Record<keyof typeof FIELDS, Need>>; questions: Question[]; cap: number; fee: string; deadline: string; payLink: string; payNote: string; venue: string; mapLink: string }
export interface CardStyle { template: string; headline: string; note: string; accent: string; custom: string; language?: string; svg: string }
export interface Board { white: number; black: number; result: GameResult | null; manual: boolean; verified?: boolean }
export interface Round { vacated?: number[]; boards: Board[]; byes: { player: number; kind: ByeType; source?: 'pairing' | 'arbiter' | 'withdrawal' | 'lateEntry'; note?: string }[] }
export interface ByeRules {
  pabPoints: 'win' | 'draw' | 'loss'; halfAllowed: boolean; halfMax: number; halfClosed: number;
  fullAllowed: boolean; lateHalf: boolean; lateHalfMax: number;
}
export interface Info {
  organizer: string; arbiter: string; city: string; federation: string;
  startDate: string; endDate: string; timeControl: string; prizes: string;
}
export interface Standing { rank: number; number: number; points: number; values: number[] }
export interface Tournament {
  name: string; info: Info; system: System; roundsPlanned: number; cycles: number; protectClub: boolean; accelerated: boolean; rateSpecial: boolean;
  tieBreaks: TieBreak[]; tieBreakList: TieBreak[];
  players: Player[]; rounds: Round[]; standings: Standing[]; cancelled: boolean;
  registrations: Player[];
  /** Per player, the points of each finished round. */
  roundPoints: number[][];
  byeRules: ByeRules;
  form: Form;
  card: CardStyle;
}

export const call = (command: string, args?: Record<string, unknown>) => invoke<Tournament[]>(command, args);
export { invoke };

/** Adjourned has a word of its own in each language: use `shownResult`. */
export const SHOWN: Record<Exclude<GameResult, 'adjourned'>, string> = {
  whiteWins: '1 - 0', draw: '½ - ½', blackWins: '0 - 1',
  whiteForfeitWin: '+ - -', blackForfeitWin: '- - +', doubleForfeit: '- - -',
  whiteWinUnrated: '1 - 0 ⁿ', drawUnrated: '½ - ½ ⁿ', blackWinUnrated: '0 - 1 ⁿ',
  halfZero: '½ - 0', zeroHalf: '0 - ½', zeroZero: '0 - 0',
};
export const RESULTS = [...Object.keys(SHOWN), 'adjourned'] as GameResult[];
export const shownResult = (result: GameResult, adjourned: string) => (result === 'adjourned' ? adjourned : SHOWN[result]);
export const points = (value: number) => (Number.isInteger(value) ? String(value) : value.toFixed(2).replace(/0$/, ''));
