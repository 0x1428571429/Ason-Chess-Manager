// The pre-event list (S32 R59): what the settings already answer, what was
// printed, and the paragraph for the regulations.
import type { Checklist as Kept, TieBreak, Tournament } from './api';
import type { List } from './print';

/** The lists of the arbiter's folder, by item. */
export const PACK: Record<string, List[]> = {
  packPairings: ['pairings', 'alphaPairings'], packScoresheets: ['scoresheets'],
  packTents: ['tableTents'], packSignIn: ['signIn'],
};
export const GROUPS = {
  rules: ['format', 'timeControl', 'late', 'tieBreaks', 'byes', 'prizes'],
  meeting: ['devices', 'reporting', 'appeals', 'publicLink'],
  pack: [...Object.keys(PACK), 'packBackup', 'packLan'],
} as const;

/** What the rest of the program knows; an item of these is not ticked by hand. */
export function known(t: Tournament, backup: boolean): Record<string, boolean> {
  const kept = t.checklist ?? {};
  return {
    format: true, byes: true, tieBreaks: true,
    timeControl: !!t.info.timeControl.trim(), late: kept.lateMinutes != null, prizes: !!t.info.prizes.trim(),
    ...Object.fromEntries(Object.entries(PACK).map(([item, lists]) => [item, lists.some((l) => kept.printed?.includes(l))])),
    packBackup: backup,
  };
}

/** The lists to add to those already printed, or nothing new. */
export function noted(kept: Kept, lists: List[]): Kept | undefined {
  const added = lists.filter((l) => Object.values(PACK).some((of) => of.includes(l)) && !kept.printed?.includes(l));
  return added.length ? { ...kept, printed: [...kept.printed ?? [], ...added] } : undefined;
}

export interface Words {
  swiss: string; roundRobin: string; tieBreak: (code: TieBreak['code']) => string;
  line: (key: 'format' | 'timeControl' | 'late' | 'tieBreaks' | 'pab' | 'half' | 'noHalf' | 'prizes', ...n: (string | number)[]) => string;
}

export function paragraph(t: Tournament, ties: TieBreak[], words: Words): string {
  const rules = t.byeRules;
  const scored = { win: t.scoring.win, draw: t.scoring.draw, loss: t.scoring.loss }[rules.pabPoints] / 2;
  const late = t.checklist?.lateMinutes;
  return [
    words.line('format', t.system === 'swiss' ? words.swiss : words.roundRobin, t.roundsPlanned),
    t.info.timeControl.trim() && words.line('timeControl', t.info.timeControl.trim()),
    late != null && words.line('late', late),
    words.line('tieBreaks', ties.map((tie) => words.tieBreak(tie.code)).join(' → ')),
    words.line('pab', scored),
    rules.halfAllowed ? words.line('half', rules.halfMax) : words.line('noHalf'),
    t.info.prizes.trim() && words.line('prizes', t.info.prizes.trim()),
  ].filter(Boolean).join('\n');
}
