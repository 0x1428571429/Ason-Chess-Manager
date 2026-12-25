import type { Rules, Signup } from './signup';
import type { PrizeTable } from './prizes';
import { invoke as send, type InvokeArgs, type InvokeOptions } from '@tauri-apps/api/core';
import { saved } from './saved';

export type System = 'swiss' | 'roundRobin';
export type GameResult = 'whiteWins' | 'draw' | 'blackWins' | 'whiteForfeitWin' | 'blackForfeitWin' | 'doubleForfeit'
  | 'whiteWinUnrated' | 'drawUnrated' | 'blackWinUnrated'
  | 'halfZero' | 'zeroHalf' | 'zeroZero' | 'adjourned';
export type ByeType = 'pairing' | 'full' | 'half' | 'zero';
/** The groups the picker shows; team codes wait for team events. */
export const CODE_GROUPS = [
  { group: 'groupGames', codes: ['DE', 'WIN', 'WON', 'BPG', 'BWG'] },
  { group: 'groupOwn', codes: ['PS', 'REP', 'STD', 'TPN'] },
  { group: 'groupOpponents', codes: ['BH', 'AOB', 'FB', 'SB', 'KS'] },
  { group: 'groupRating', codes: ['ARO', 'TPR', 'PTP', 'APRO', 'APPO', 'RTNG'] },
  { group: 'groupHand', codes: ['MANUAL', 'PLAYOFF'] },
] as const;
export type Code = (typeof CODE_GROUPS)[number]['codes'][number];
export type Modifier = 'NONE' | 'C1' | 'C2' | 'M1' | 'M2';
/** The same as `op_core::TieBreakSpec`; `limit` is in half points. */
export interface TieBreak { code: Code; modifier: Modifier; reverse?: boolean; forfeits?: boolean; limit?: number }
/** In half points. */
export interface Scoring { win: number; draw: number; loss: number; forfeitWin: number | null; forfeitLoss: number | null }
export interface Ranking { noTieBreaks?: boolean; sharedPlaces: boolean; unrated: number | null }
export interface Detail { round: number; opponent: number | null; base: number; value: number; cut: boolean; rule: string | null }
export interface Player {
  name: string; latinName?: string; region?: string; mark?: string; publicId?: string;
  localName?: string; latinSource?: 'fide' | 'auto' | 'manual'; latinDoubt?: { hanzi: string; readings: string[]; chosen?: string }[];
  grade?: string; level?: string; rating: number | null; nationalId?: string; k?: number | null; standardRating?: number | null; nationalRating?: number | null; manualOrder?: number | null; fideId: number | null; title: string; federation: string;
  signup?: Signup; birth: string; type?: string; group?: string; entryRating?: number | null; sex: string; club: string; contact: string; rankCorrection?: number | null; playoffPoints?: number | null; withdrawnFromRound?: number; noPrize?: boolean; enteredAtRound?: number; rrWithdrawalCounts?: boolean; requested: Record<string, ByeType>; answers: Record<string, string>; paid: boolean; present: boolean; reference: string; tags?: string[]; fixedBoard?: number | null;
}
export type Need = 'hidden' | 'optional' | 'required';
/** The same names and defaults as `op_core::FIELDS`. */
export const FIELDS = { birth: 'required', sex: 'required', federation: 'required', club: 'optional', fideId: 'optional', rating: 'optional', title: 'optional', contact: 'required' } as const;
export interface Question { label: string; options: string[]; required: boolean }
export interface Form { fields: Partial<Record<keyof typeof FIELDS, Need>>; questions: Question[]; cap: number; fee: string; deadline: string; payLink: string; payNote: string; venue: string; mapLink: string; rules?: Rules }
export interface CardStyle { template: string; headline: string; note: string; accent: string; custom: string; language?: string; svg: string }
export interface Board { white: number; black: number; result: GameResult | null; manual: boolean; verified?: boolean }
/** An imported score; its text stays in the core until it is opened. */
export interface ScoreMark { white: number; black: number; result: string }
export interface Round { partial?: boolean; games?: Record<string, ScoreMark>; vacated?: number[]; boards: Board[]; byes: { player: number; kind: ByeType; source?: 'pairing' | 'arbiter' | 'withdrawal' | 'lateEntry' | 'noShow'; note?: string }[] }
export interface ByeRules {
  pabPoints: 'win' | 'draw' | 'loss'; halfAllowed: boolean; halfMax: number; halfClosed: number;
  fullAllowed: boolean; lateHalf: boolean; lateHalfMax: number;
  reasons: { name: string; kind: Exclude<ByeType, 'pairing'> }[];
}
export interface Checklist { ticked?: string[]; lateMinutes?: number | null; printed?: string[] }
export interface Info {
  organizer: string; arbiter: string; city: string; federation: string;
  startDate: string; endDate: string; timeControl: string; prizes: string;
  arbiterFideId: string; deputyArbiters: string; roundDates: string;
}

/** The same names and defaults as `op_core::numbers` (S07). */
export type RatingSource = 'fide' | 'national' | 'fideThenNational' | 'nationalThenFide';
export type NumberKey = 'rating' | 'title' | 'name' | 'national' | 'fide' | 'birth' | 'random';
export interface Numbering {
  source: RatingSource; keys: NumberKey[]; seed: number;
  lockedAfter: number; insertLate: boolean; lastEntry: number; checkIn: boolean;
}
export const NUMBERING: Numbering = { source: 'fideThenNational', keys: ['rating', 'title', 'name'], seed: 0, lockedAfter: 4, insertLate: false, lastEntry: 0, checkIn: false };

/** The same as `op_core::adjust` (S04). */
export type Severity = 'safe' | 'deviation' | 'illegal';
export interface Change {
  round: number; at: string; board: number; players: number[]; reason: string; severity: Severity;
  before: [number, number][]; after: [number, number][];
  action: 'swap' | 'flip' | 'unpair' | 'pair' | 'bye' | 'moveBoard' | 'setBoard' | 'resort' | 'repairRound' | 'swapRounds' | 'forbidding' | 'clubDropped' | 'ignored' | 'renumber' | 'lateEntry';
}
export interface TagRule { tag: string; rounds: number }
export interface Desk {
  casual: boolean; forbidden: [number, number][]; avoidTags: boolean; tagRules: TagRule[]; clubRounds: number | null; warned: boolean; forbiddenOff?: boolean;
  presets: Record<string, { boards: [number, number][]; byes: number[] }>;
  engine: Record<string, [number, number][]>; published: number[]; log: Change[];
  publication?: Record<string, { at: number; how: 'button' | 'print' | 'results' | 'import' }>;
  traces?: Record<string, unknown>;
  reviewed?: number[]; reviewBeforePublish?: boolean; publicExplanations?: boolean;
}
export type Op =
  | { op: 'swap' | 'pair'; a: number; b: number }
  | { op: 'flip' | 'unpair'; board: number }
  | { op: 'bye'; player: number }
  | { op: 'move'; board: number; down: boolean }
  | { op: 'number'; board: number; number: number }
  | { op: 'resort' | 'pairWaiting' };
export type Mark =
  | { kind: 'met'; a: number; b: number; round: number }
  | { kind: 'colour'; player: number; white: boolean; run: boolean }
  | { kind: 'forbidden'; a: number; b: number }
  | { kind: 'byeTwice'; player: number }
  | { kind: 'twoByes' | 'manual' }
  | { kind: 'engine'; white: number; black: number }
  | { kind: 'club'; club: string };
export interface Verdict { severity: Severity; marks: Mark[]; published: boolean }
export interface Difference { white: number; black: number; engineWhite: number; engineBlack: number }
export interface Arrangement { marks: Mark[][]; waiting: number[]; nextWaiting: number[]; clubsOver: boolean }

/** The same as `op_core::trf`. */
export interface TrfCheck {
  missingLatin: string[]; adjourned: [number, number] | null; unfinished: [number, number] | null;
  noArbiterId: boolean; noFederation: number; truncated: string[]; mismatch: number | null;
}
export interface TrfPoints { win: number; draw: number; loss: number; pab: 'win' | 'draw' | 'loss' }
export type TrfWarning = { kind: 'unknownRecords'; codes: string } | { kind: 'teams' } | { kind: 'forbidden' }
  | { kind: 'points'; number: number; name: string; file: number; computed: number };
export interface TrfImport {
  error?: { line: number; round: number; kind: 'file' | 'opponent' | 'number' | 'colour' | 'result'; player: number; opponent: number; other: number };
  preview?: {
    version: string; name: string; startDate: string; endDate: string; players: number; rounds: number;
    scoring: Scoring; pab: TrfPoints['pab']; scoringUnknown: boolean; warnings: TrfWarning[];
    head: { number: number; name: string; rating: number | null; federation: string; points: number }[];
  };
}
export interface Standing { rank: number; number: number; points: number; values: number[]; tied: boolean }
export interface Category {
  id: number; name: string; ageFrom: number | null; ageTo: number | null; ratingFrom: number | null; ratingTo: number | null;
  sex: string; types: string[]; groups: string[]; federations: string[]; clubs: string[]; levels: string[]; grades: string[]; unratedOnly: boolean;
}
export interface Categories { referenceDate: string; manualTypes: boolean; list: Category[]; levelList?: string[] }
export interface Placed { number: number; rank: number; overall: number }
export interface CategoryView {
  referenceDate: string; members: Placed[][]; types: string[]; missingBirth: number[];
  exampleBirth: string; exampleGroup: string; generated: Category[]; byGrade: Category[];
}
export type RoundState = 'notPaired' | 'draft' | 'reviewed' | 'published' | 'complete';

export interface Tournament {
  discipline?: 'xiangqi' | 'go';
  /** A generated event (S19): tagged, never published. */
  test?: boolean;
  /** Players left out of a round or seated twice (S19). */
  seats?: import('./checker').SeatProblem[];
  /** Report details and publication (S17, S18). */
  office?: import('./office').Office;
  /** A team event (S15). */
  teams?: import('./team').TeamEvent;
  categories?: Categories;
  /** Reporting to a federation (S22); absent until used. */
  filing?: import('./filing').Filing;
  /** What the shelf (S14) knows an event by and how it stands. */
  id?: string; archived?: boolean; trashed?: number | null; group?: string; format?: number;
  ratingRules?: { kind: 'standard' | 'rapid' | 'blitz'; version: string; standardFallback: boolean };
  desk: Desk;
  arrangement: Arrangement;
  roundStates?: RoundState[];
  relaxedByRound?: number[];
  name: string; info: Info; system: System; roundsPlanned: number; colourDrawn?: boolean; blackFirst?: boolean; accelerationPoints?: number[][]; cycles: number; swapLast?: boolean; twoGames?: boolean; matchPoints?: number[];
  knockout?: { groups: number; qualifiers: number; games: number; stages: unknown[] };
  knockoutView?: import('./knockout').KnockoutView; protectClub: boolean; accelerated: boolean; rateSpecial: boolean;
  tieBreaks: TieBreak[]; tieBreakList: TieBreak[]; droppedTieBreaks: TieBreak[];
  scoring: Scoring; ranking: Ranking; lots?: { at: number; groups: number[][] } | null;
  players: Player[]; rounds: Round[]; standings: Standing[]; cancelled: boolean;
  registrations: Player[];
  /** Per player, the points of each finished round. */
  roundPoints: number[][];
  byeRules: ByeRules;
  /** Left out while it is `NUMBERING`. */
  numbering?: Numbering;
  /** Absent until prizes are set. */
  prizeTable?: PrizeTable;
  form: Form;
  card: CardStyle;
  /** What was settled before the start (S32); absent until something is kept. */
  checklist?: Checklist;
  /** Results sent from phones (S28); absent until switched on. */
  phone?: import('./phone').Phone;
}

export const call = (command: string, args?: Record<string, unknown>) => invoke<Tournament[]>(command, args);
export async function invoke<T>(command: string, args?: InvokeArgs, options?: InvokeOptions): Promise<T> {
  const answer = await send<T>(command, args, options);
  saved(command, answer);
  return answer;
}

/** Adjourned has a word of its own in each language: use `shownResult`. */
export const SHOWN: Record<Exclude<GameResult, 'adjourned'>, string> = {
  whiteWins: '1 – 0', draw: '½ – ½', blackWins: '0 – 1',
  whiteForfeitWin: '+ – −', blackForfeitWin: '− – +', doubleForfeit: '− – −',
  whiteWinUnrated: '1 – 0 ⁿ', drawUnrated: '½ – ½ ⁿ', blackWinUnrated: '0 – 1 ⁿ',
  halfZero: '½-0', zeroHalf: '0-½', zeroZero: '0-0',
};
export const RESULTS = [...Object.keys(SHOWN), 'adjourned'] as GameResult[];
export const shownResult = (result: GameResult, adjourned: string) => (result === 'adjourned' ? adjourned : SHOWN[result]);
export const points = (value: number) => (Number.isInteger(value) ? String(value) : value.toFixed(2).replace(/0$/, ''));

/** One player's rounds (S06, section 4). */
export interface Card {
  number: number; rank: number | null; opponentAverage: number | null; performance: number | null; colours: string;
  rows: { round: number; board: number | null; white: boolean; opponent: number | null; bye: ByeType | null; score: string; opponentPoints: number | null }[];
}
type Shares = { of: string; count: number }[];
/** The event in numbers (S06, section 6). */
export interface Statistics {
  players: number; sexes: Shares; federations: Shares; titles: Shares; ages: Shares;
  rated: number; average: number | null; highest: number | null;
  games: number; whiteWins: number; draws: number; blackWins: number; forfeits: number;
  rounds: { boards: number; done: number; changes: number }[];
}

export interface PairOptions {
  accelerated: boolean; groupSize: number; avoid: boolean; avoidRounds: number; avoidBy: 'club' | 'federation' | 'group';
  useForbidden: boolean; colour: 'draw' | 'white' | 'black' | ''; seed: number; tables: number; pairUnseen?: boolean;
}
export interface PairPreview {
  options: PairOptions; round: number; rest: boolean; playing: number; byes: number; absent: number;
  forbidden: number; defaultGroup: number; acceleratedRounds: number;
}
export interface Conflict { player: number; pairs: [number, number][] }
/** The round the pairing button works on: a part-paired one is not over. */
export const nextRoundNo = (t: Pick<Tournament, 'rounds'>) => t.rounds.length + (t.rounds.at(-1)?.partial ? 0 : 1);
