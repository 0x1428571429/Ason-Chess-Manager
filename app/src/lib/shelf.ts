// History, snapshots, the recycle bin and tournament files (S14): the calls
// and the words for what they answer.
import { invoke, shownResult, type GameResult, type Tournament } from './api';
import type { Key, Translate } from './i18n';
import { boardNumber } from './seats';

type Bye = 'half' | 'zero' | 'full' | 'pairing';
export type Item =
  | { kind: 'result'; round: number; board: number; was: GameResult | null; now: GameResult | null }
  | { kind: 'entry'; number: number; round: number; was: Bye | null; now: Bye | null }
  | { kind: 'withdrawal'; number: number; from: number | null }
  | { kind: 'ratings'; version: string; players: number }
  | { kind: 'paired'; round: number; boards: number }
  | { kind: 'unpaired'; round: number }
  | { kind: 'added'; count: number; name: string; number: number }
  | { kind: 'removed'; count: number; name: string }
  | { kind: 'player'; number: number; name: string; field: string; was: string; now: string }
  | { kind: 'adjusted'; round: number }
  | { kind: 'settings' }
  | { kind: 'archived'; archived: boolean }
  | { kind: 'trashed'; trashed: boolean }
  | { kind: 'restored'; at: number }
  | { kind: 'returned'; seq: number; before: boolean; steps: number }
  | { kind: 'reverted'; inner: Item[] }
  | { kind: 'merged'; count: number }
  | { kind: 'other' };

export type Group = 'results' | 'players' | 'pairing' | 'adjust' | 'settings' | 'restore';
export interface Step {
  undone: boolean; items: Item[]; seq: number; at: number; who: string; device: string;
  label: string; current: boolean; groups: Group[]; rounds: number[];
}
export type Why = 'beforePairing' | 'resultsDone' | 'beforePublish' | 'beforeDelete' | 'beforeRestore' | 'beforeMerge' | 'beforeUpgrade' | 'auto' | 'manual';
export interface Snapshot { id: string; at: number; why: Why; round: number; entered: number; boards: number; players: number }
export interface Listing { steps: Step[]; snapshots: Snapshot[]; damaged: boolean }
export interface Difference {
  key: string; group: 'players' | 'results' | 'pairing' | 'settings';
  round: number; board: number; number: number; name: string; field: string; ours: string; theirs: string;
}
export interface Report { sameEvent: boolean; pairing: number | null; differences: Difference[] }
export interface Preview { view: Tournament; differences: Difference[]; steps: number; rounds: number[] }
export type Warning =
  | { kind: 'laterChanged'; seq: number; at: number; who: string; now: Item; was: Item }
  | { kind: 'paired'; round: number }
  | { kind: 'entered'; round: number; results: number };
export interface Status { readOnly: boolean; unsaved: boolean; damaged: number | null; backup: string | null; backupFailed: boolean; savedAt: number; backupAt: number }

/** A change; answers every event as it then is. */
export const change = (call: unknown) => invoke<Tournament[]>('shelf', { call });
/** A look, which changes nothing. */
export const look = <T>(call: unknown) => invoke<T>('shelf_read', { call });
export const history = (index: number) => look<Listing>({ history: { index } });

export const clock = (at: number) => new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
/** The time alone today, with the day before that otherwise. */
export const moment = (at: number) =>
  new Date(at).toDateString() === new Date().toDateString() ? clock(at) : `${new Date(at).toLocaleDateString()} ${clock(at)}`;

const ENTRIES = { zero: 'cellZero', full: 'byeFull', pairing: 'bye' } as const;
const FIELDS: Record<string, Key> = {
  name: 'name', rating: 'fieldRating', title: 'fieldTitle', federation: 'fieldFederation',
  club: 'fieldClub', birth: 'fieldBirth', fideId: 'fideId', tieBreaks: 'fieldTieBreaks', rounds: 'filterRound', info: 'groupSettings',
  city: 'city', arbiter: 'arbiter', organizer: 'organizer', startDate: 'startDate', endDate: 'endDate', timeControl: 'timeControl',
  arbiterFideId: 'arbiterFideId', deputyArbiters: 'deputyArbiters', roundDates: 'roundDates', prizes: 'prizes',
};
export const fieldText = (t: Translate, field: string) => (FIELDS[field] ? t(FIELDS[field]!) : field);
export const WHY: Record<Why, Key> = {
  beforePairing: 'whyBeforePairing', resultsDone: 'whyResultsDone', beforePublish: 'whyBeforePublish', beforeDelete: 'whyBeforeDelete',
  beforeRestore: 'whyBeforeRestore', beforeMerge: 'whyBeforeMerge', beforeUpgrade: 'whyBeforeUpgrade', auto: 'whyAuto', manual: 'whyManual',
};

export const resultText = (t: Translate, value: GameResult | null) => (value ? shownResult(value, t('adjournedMark')) : t('emptyResult'));

const boardOf = (tournament: Tournament, round: number, board: number) => {
  const paired = tournament.rounds[round];
  return paired ? boardNumber(paired, board) : board + 1;
};

/** One thing a step did, in words. */
export function itemText(t: Translate, tournament: Tournament, item: Item): string {
  const entry = (value: Bye | null) => (!value ? t('plays') : value === 'half' ? `${t('cellHalf')} ½` : t(ENTRIES[value]));
  const player = (number: number) => tournament.players[number - 1]?.name ?? '';
  switch (item.kind) {
    case 'result':
      return t('itemResult', item.round + 1, boardOf(tournament, item.round, item.board), `${resultText(t, item.was)} → ${resultText(t, item.now)}`);
    case 'entry':
      return t('stepEntry', item.number, player(item.number), `${t('round', item.round)} ${entry(item.was)} → ${entry(item.now)}`);
    case 'withdrawal':
      return t('stepEntry', item.number, player(item.number), item.from ? t('withdrawFrom', item.from) : t('reinstate'));
    case 'ratings': return t('stepRatings', item.version, item.players);
    case 'paired': return t('itemPaired', item.round, item.boards);
    case 'unpaired': return t('itemUnpaired', item.round);
    case 'added': return t('itemAdded', item.count === 1 ? item.name : item.count);
    case 'removed': return t('itemRemoved', item.count === 1 ? item.name : item.count);
    case 'player': return t('itemPlayer', item.number, fieldText(t, item.field), `${item.was || '—'} → ${item.now || '—'}`);
    case 'adjusted': return t('itemAdjusted', item.round);
    case 'settings': return t('itemSettings');
    case 'archived': return t(item.archived ? 'itemArchived' : 'itemUnarchived');
    case 'trashed': return t(item.trashed ? 'itemTrashed' : 'itemUntrashed');
    case 'restored': return t('itemRestored', moment(item.at));
    case 'returned': return t('itemReturned', item.steps);
    case 'reverted': return t('itemReverted', stepText(t, tournament, item.inner));
    case 'merged': return t('itemMerged', item.count);
    default: return t('stepOther');
  }
}
export const stepText = (t: Translate, tournament: Tournament, items: Item[]): string =>
  items.map((item) => itemText(t, tournament, item)).join('；');

/** A line of a comparison: the place, and both sides. */
export function differenceText(t: Translate, d: Difference): string {
  if (d.field === 'added') return t('onlyTheirs', d.name);
  if (d.field === 'removed') return t('onlyOurs', d.name);
  if (d.group === 'pairing') return t('roundDiffers', d.round);
  const side = (value: string) => (d.group === 'results' ? resultText(t, (value || null) as GameResult | null) : value || '—');
  const where = d.group === 'results' ? t('boardAt', d.round, d.board)
    : d.group === 'players' ? `${d.number} ${d.name} ${fieldText(t, d.field)}` : fieldText(t, d.field === 'info' ? d.name : d.field);
  return t('differenceLine', where, side(d.ours), side(d.theirs));
}
