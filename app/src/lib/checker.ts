// The pairing checker, the generator and the engine input export (S19).
import { invoke, type Tournament } from './api';
import type { Translate } from './i18n';
import type { WhyNot } from './pairingTrace';

export interface SeatProblem { round: number; player: number; trouble: 'missing' | 'twice' }

export interface RoundCheck {
  round: number; status: 'same' | 'differs' | 'manual' | 'unpairable' | 'partial';
  tables: number[]; changes: number; reason: WhyNot | null;
}

export interface CheckReport {
  rounds: RoundCheck[];
  absolute: { applies: boolean; repeats: { round: number }[]; thrice: { round: number }[]; balance: { round: number }[]; secondByes: { round: number }[] };
  seats: SeatProblem[];
}

export interface Checked { report: CheckReport; names: string[] }

export interface Params {
  players: number; rounds: number; mean: number; deviation: number; unrated: number; draws: number;
  forfeits: number; byes: number; withdrawals: number; late: number; accelerated: boolean; seed: number;
}

export const USUAL: Params = {
  players: 100, rounds: 9, mean: 1800, deviation: 300, unrated: 10, draws: 25,
  forfeits: 1, byes: 2, withdrawals: 1, late: 0, accelerated: false, seed: 0,
};

const read = <T>(call: Record<string, unknown>) => invoke<T>('checker_read', { call });

export const check = (index: number, trf?: string) => read<Checked>({ check: { index, trf: trf ?? null } });
export const generateTrf = (params: Params, name: string) => read<string>({ generate_trf: { params, name } });
export const generate = (params: Params, name: string) => invoke<Tournament[]>('generate_event', { params, name });

export const saveBytes = (name: string, extension: string, bytes: number[]) => invoke<string>('save_file', { name, extension, bytes });
export const saveText = (name: string, extension: string, text: string) => saveBytes(name, extension, Array.from(new TextEncoder().encode(text)));

interface EngineInput { name: string; bytes: number[]; trf: string }
export const engineInput = (index: number, round: number) => read<EngineInput>({ engine_input: { index, round } });

export async function saveEngineInput(t: Translate, index: number, round: number) {
  const made = await engineInput(index, round);
  return saveBytes(t('ckInputName', made.name, round), 'zip', made.bytes);
}

export const copyEngineInput = async (index: number, round: number) =>
  navigator.clipboard.writeText((await engineInput(index, round)).trf);

/** One line per name left out or seated twice. */
export const seatLines = (t: Translate, names: string[], seats: SeatProblem[]) =>
  seats.map((s) => t(s.trouble === 'missing' ? 'ckMissing' : 'ckTwice', s.round, names[s.player - 1] ?? s.player));

export function roundLine(t: Translate, r: RoundCheck) {
  const tables = r.tables.join(', ');
  switch (r.status) {
    case 'same': return t('ckRoundSame', r.round);
    case 'differs': return t('ckRoundDiffers', r.round, tables, r.tables.length);
    case 'manual': return t('ckRoundManual', r.round, undefined, r.changes);
    case 'unpairable': return t('ckRoundUnpairable', r.round);
    case 'partial': return t('ckRoundPartial', r.round);
  }
}

/** The four absolute conditions, each with what breaks it. */
export function absoluteLines(t: Translate, a: CheckReport['absolute']) {
  const rows = [['ckRepeat', a.repeats], ['ckThrice', a.thrice], ['ckBalance', a.balance], ['ckByes', a.secondByes]] as const;
  return rows.map(([key, found]) => found.length
    ? `✕ ${t('ckBroken', t(key), found.length)} (${t('ckBrokenRounds', [...new Set(found.map((f) => f.round))].join(', '))})`
    : `✓ ${t(key)}`);
}
