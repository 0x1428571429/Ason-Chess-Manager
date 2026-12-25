// Templates, copies, groups, merging and imports (S11): the calls and what they answer.
import { invoke, type Player, type Tournament } from './api';

export type SplitBy =
  | { by: 'rating'; bounds: number[] }
  | { by: 'birth'; years: number }
  | { by: 'group' }
  | { by: 'sex' }
  | { by: 'grade' }
  | { by: 'level'; bands: string[] }
  | { by: 'snake'; groups: number; apart: boolean };
export type SplitPlan = SplitBy & { chosen: Record<number, number> };
export interface Part { label: string; players: number[]; average: number | null; highest: number | null; lowest: number | null }
export interface Cut { parts: Part[]; unassigned: number[]; crowded: [number, number] | null }

export interface Merging { players: number; duplicates: { event: number; eventName: string; player: Player }[][] }

export type ImportField = 'name' | 'latinName' | 'localName' | 'grade' | 'level' | 'rating' | 'nationalRating' | 'fideId' | 'nationalId' | 'birth' | 'sex' | 'club'
  | 'federation' | 'title' | 'contact' | 'type' | 'group' | 'uid';
export type ImportChoice = 'skip' | 'update' | 'takeNew' | 'add';
export interface ImportOptions { mapping?: (ImportField | null)[]; fill: boolean; year: number; dayFirst?: boolean; choices: Record<number, ImportChoice> }
export type ProblemCode = 'emptyName' | 'badRating' | 'badBirth' | 'ambiguousBirth' | 'badFideId' | 'otherPerson' | 'repeated' | 'nameKept';
export interface ImportLine {
  row: number; name: string; status: 'new' | 'match' | 'confirm' | 'error'; number: number | null; oldName: string; uid: string;
  problems: { column: ImportField | null; code: ProblemCode }[]; taken: boolean;
}
export interface ImportPreview {
  headings: string[]; cells: string[][]; mapping: (ImportField | null)[]; lines: ImportLine[];
  new: number; updated: number; skipped: number; registration: boolean;
}

export const organize = (call: unknown) => invoke<Tournament[]>('organize', { call });
export const organizeRead = <T>(call: unknown) => invoke<T>('organize_read', { call });
