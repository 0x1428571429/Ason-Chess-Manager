// Reporting to a federation (S22): what the core answers and how it is said.
import { invoke } from './api';
import { cachedConfig } from './filingConfig';
import type { Key, Translate } from './i18n';
import { today } from './ratings';

export interface Problem { number: number; name: string; field: string; kind: 'missing' | 'letters' | 'shape'; blocking: boolean; line: number | null }
export interface Profile { code: string; name: string; required: string[]; blocking: string[]; verified: boolean; placeholder: string | null; deadline: unknown }
export interface Sent { federation: string; period: string; from: number; to: number; generatedAt: string; hash: string; submittedAt: string }
export interface Filing {
  federation: string; eventId: string; state: string; log: Sent[]; deadline: Record<string, number> | null; expires: Record<string, string>;
}
export interface FilingView {
  profiles: Profile[]; problems: Problem[]; complete: number; paired: number; from: number; sent: number;
  due: string | null; daysLeft: number | null; expired: [number, string][]; plain: [number, string, string][];
  submission: { trf: string; ids: Record<string, string> } | null;
}
export interface Pack { name: string; bytes: number[]; files: string[]; sent: Sent; leftOut: number }
export type Refused =
  | { why: 'noFederation' | 'nothing' }
  | { why: 'already'; from: number; to: number; at: string; period: string }
  | { why: 'problems'; problems: Problem[] }
  | { why: 'report'; message: string };

export const filingView = (index: number) => invoke<FilingView>('filing_view', { index, today: today(), config: cachedConfig() });

export const makePack = (index: number, sections: number[], ask: Record<string, unknown>) =>
  invoke<{ pack?: Pack; refused?: Refused }>('filing_pack', { index, sections, ask: { config: cachedConfig(), ...ask } });

const FIELDS: Record<string, Key> = {
  birth: 'flBirth', sex: 'flSex', club: 'flClub', fideId: 'flFideIdField', nationalId: 'flNationalId', name: 'flName',
  eventId: 'flEventIdField', state: 'flStateField', rounds: 'flRoundsField',
};

const fill = (text: string, values: Record<string, string | number>) => text.replace(/\{(\w)\}/g, (all, key: string) => String(values[key] ?? all));

/** One problem in words, such as "No. 12 Ana: KNSB member number missing". */
export function problemText(t: Translate, federation: string, p: Problem) {
  const field = t(FIELDS[p.field] ?? 'flName');
  if (p.number === 0) return filled(t, 'flEventShape', { k: field });
  const values = { n: p.number, m: p.name, k: p.field === 'nationalId' && p.kind === 'missing' ? federation : field };
  const key: Key = p.kind === 'letters' ? 'flLetters' : p.kind === 'shape' ? 'flShape'
    : p.field !== 'nationalId' ? 'flMissing' : federation === 'KNSB' ? 'flMissingKnsb' : 'flMissingId';
  return filled(t, key, values);
}

export function alreadyText(t: Translate, federation: string, r: { from: number; to: number; at: string; period: string }) {
  const [y = '', month = ''] = r.period.split('-');
  const at = r.at.slice(0, 10).replace(/^\d{4}-/, '');
  return filled(t, federation === 'FIDE' ? 'flAlready' : 'flAlreadyOther', { n: r.from, m: r.to, k: at, y, o: month.replace(/^0/, ''), f: federation });
}

export function deadlineText(t: Translate, federation: string, days: number) {
  if (days < 0) return filled(t, 'flPast', { m: federation, n: -days });
  return federation === 'FIDE' ? filled(t, 'flDue', { n: days }) : filled(t, 'flDueOther', { m: federation, n: days });
}

export const overrideText = (t: Translate, federation: string, count: number) =>
  filled(t, federation === 'KNSB' ? 'flOverrideKnsb' : 'flOverride', { n: count, m: federation });

/** `t` puts only {n}, {m} and {k} in, and drops those it is not given: here all stay for `fill`. */
export const filled = (t: Translate, key: Key, values: Parameters<typeof fill>[1]) => fill(t(key, '{n}', '{m}', '{k}'), values);

/** The month after today's, the usual rating period of a report sent now. */
export function nextPeriod(day = today()) {
  const [y, m] = day.split('-').map(Number) as [number, number];
  return m === 12 ? `${y + 1}-01` : `${y}-${String(m + 1).padStart(2, '0')}`;
}
