// Publication, the chess-results file and the post-event figures (S17, S18).
import { invoke, type Tournament } from './api';

export interface Office {
  sample?: boolean;
  roundVersions?: Record<string, { program: string; engine: string }>;
  fideEvent?: string; ratedFide?: boolean | null; ratedNational?: boolean | null;
  online?: { number: string; bound: string; auto: boolean; birthYear: boolean; minorInitials: boolean; bothNames?: boolean };
  chessResults?: string; chessResultsFor?: string;
  quality?: { kind?: string; pairs?: boolean; raised?: Record<string, string>; groupNotes?: Record<string, string>; corrections?: Correction[] };
}

/** A published result that was changed (S34). */
export interface Correction { round: number; reason: string; board?: number; old?: string; new?: string; at?: number }

/** An event in the service's list. */
export interface Listed { number: string; title: string; group: string; date: string; place: string; publisher: string; round: number; own: boolean }

export interface Answer {
  refused?: string; queued?: number; number?: string; sent?: number; removed?: number;
  events?: Listed[]; year?: number; month?: number; xml?: string; missing?: string[]; at?: number;
}

export interface Status {
  refused?: 'noService';
  number: string; link: string; state: 'live' | 'withdrawn' | 'trashed' | 'deleted' | null;
  offline: boolean; queued: number; upToDate: boolean; changes: number;
  remote: { round: number; seq: number; sentAt: number } | null;
  digest: string; finished: boolean; team: boolean;
}

export type Send = (call: Record<string, unknown>) => Promise<Answer>;

/** The one link given out for an event. */
export const LINK = 'https://asonchess.com/t/';

export const rated = (t: Tournament) => !(t.office?.ratedFide === false && t.office.ratedNational !== true);

export const read = <T>(index: number, call: Record<string, unknown>) => invoke<T>('online_read', { index, call });

export async function send(index: number, call: Record<string, unknown>, onData: (all: Tournament[]) => void) {
  const { answer, all } = await invoke<{ answer: Answer | null; all: Tournament[] }>('online', { index, call });
  onData(all);
  return answer ?? {};
}

/** There is no sign-in yet: the name typed stands for the account. */
export const account = () => localStorage.getItem('publish.account') ?? '';
export const setAccount = (name: string) => localStorage.setItem('publish.account', name);

export interface Norm { title: string; met: boolean; missed: { item: string; actual: number; required: number }[]; needed: { points: number; games: number } | null }
export interface NormRow { number: number; name: string; games: number; score: number; average: number; performance: number; norms: Norm[] }
export interface Changed {
  number: number; name: string; rating: number | null; k: number | null; kAssumed: boolean; games: number; score: number;
  expected: number | null; change: number | null; performance: number | null;
  rounds: { round: number; opponent: number | null; opponentRating: number | null; score: number | null; counted: boolean; change: number | null }[];
}
export interface Arbiter { name: string; fideId: string }
export interface PostReport {
  unrecorded: number; finished: boolean; rulesVersion: number; rulesOutdated: boolean; chief: Arbiter; deputies: Arbiter[];
  missingIds: string[]; swiss: boolean; rounds: number; players: number; rated: number; federations: number;
  titles: Record<string, number>; norms: NormRow[]; changes: Changed[];
}

export const postReport = (index: number) => invoke<PostReport>('post_report', { index });

export const signed = (value: number | null) => (value === null ? '—' : `${value > 0 ? '+' : ''}${value.toFixed(1)}`);

/** A file handed to the save dialog of the build. */
export const saveText = (name: string, extension: string, text: string) =>
  invoke<string>('save_file', { name, extension, bytes: Array.from(new TextEncoder().encode(text)) });
