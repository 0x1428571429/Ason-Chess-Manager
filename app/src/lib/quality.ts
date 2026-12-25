// S34: the findings of the data checks, put into words.
import { invoke, type Tournament } from './api';
import type { Key, Translate } from './i18n';
import { account } from './office';
import { dataButtons, dataSentence } from './quality-data';

export interface Finding {
  id: string; level: 'must' | 'should' | 'note'; when: string[];
  params: Record<string, unknown>; players: number[]; keys: string[];
}

export type Exit = 'publish' | 'pairing' | 'export';

/** What a button does. */
export type Do =
  | { act: Record<string, unknown> }
  | { command: string; args?: Record<string, unknown> }
  | { go: 'settings' | 'players' | 'pairings'; players?: number[] }
  | { sections: string[] }
  | { adopt: string }
  | { retitle: true }
  | { ratings: true };

export const today = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

export interface Hub { open: Finding[]; ignored: Finding[] }
export const hub = (index: number) => invoke<Hub>('quality_hub', { index, today: today(), account: account() });
export const findings = (index: number) => invoke<Finding[]>('quality', { index, today: today(), account: account() });

/** The findings that guard one way out. The TRF file cannot do without Latin letters (P37). */
export function guarding(all: Finding[], exit: Exit | 'trf'): Finding[] {
  // The pairing checks (S06), the TRF checks (S05) and the publish window (S17,
  // the year) say these themselves, with their own ways to put them right.
  if (exit === 'pairing') return all.filter((f) => f.when.includes(exit) && f.id !== 'p25');
  if (exit === 'trf') return guarding(all, 'export').filter((f) => f.id !== 'p32' && f.id !== 'p37');
  if (exit === 'publish') return all.filter((f) => f.when.includes(exit) && f.id !== 'p12');
  // A file that leaves the program is held up by what would hold up publication, too.
  return all.filter((f) => f.when.includes(exit) || (f.level === 'must' && f.when.includes('publish') && !['p01', 'p03', 'p12'].includes(f.id)));
}

const KINDS: Record<string, Key> = { phone: 'qcKindPhone', email: 'qcKindEmail', web: 'qcKindWeb', prize: 'qcKindPrize' };
const GROUPS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';

const names = (t: Translate, tournament: Tournament, players: number[]) =>
  players.slice(0, 3).map((n) => tournament.players[n - 1]?.name ?? '').join(t('qcSep'));

/** The sentence of one finding, without the button. */
export function sentence(t: Translate, f: Finding, tournament: Tournament): string {
  const p = f.params as Record<string, string | number> & { rounds: number[]; kinds: string[]; symbols: string[]; groups: number[]; replaced: boolean; newPlayers: number };
  const first = tournament.players[(f.players[0] ?? 0) - 1]?.name ?? '';
  const key = `qc${f.id.replace('p', 'P')}` as Key;
  switch (f.id) {
    case 'p01': return t(key, p.date, p.percent, p.title);
    case 'p03': return t(key, p.groups.map((i) => t('qcGroup', GROUPS[i])).join(t('qcSep')));
    case 'p05': return t(key, p.days);
    case 'p06': return t(key, p.round, p.date, `${p.start}–${p.end}`);
    case 'p07': return t(key, p.from, p.days);
    case 'p08': return t(key, (p.rounds as number[]).join(t('qcSep')));
    case 'p09': return t(key, p.planned, p.next);
    case 'p10': return t(key, p.kinds.map((k) => t(KINDS[k])).join(t('qcSep')));
    case 'p11': return t(key, p.symbols.join(t('qcSep')));
    case 'p14': return t(key, p.scoring);
    case 'p16': return t(key, p.rounds as unknown as number);
    case 'p18': return t(key, p.changes, [
      ...(p.rounds as unknown as [number, number][]).map(([round, games]) => t('qcResults', round, games)),
      ...(p.newPlayers ? [t('qcNewPlayers', p.newPlayers)] : []),
    ].join(t('qcSep')));
    case 'p19': return t(key, f.players.length);
    case 'p21': return t(key, first, p.number);
    case 'p25': case 'p26': return t(key, first, p.other);
    case 'p27': return t(key, p.fideId, p.month);
    case 'p28': return t(key, p.fideId, p.listed, first);
    case 'p29': return t(key, p.rating);
    case 'p30': return t(key, f.players.length, p.month);
    case 'p31': return t(p.replaced ? 'qcP31' : 'qcP31Case', p.from, p.to);
    case 'p32': case 'p35': case 'p36': return t(key, f.players.length);
    case 'p33': return t(key, p.club);
    case 'p34': return t(key, f.players.length, `${names(t, tournament, f.players)}…`);
    case 'p20': case 'p22': case 'p23': case 'p24': case 'p37': return t(key, first);
    default: return dataSentence(t, f) ?? t(key);
  }
}

/** The buttons of one finding. `exit`: where it is read. */
export function buttons(t: Translate, f: Finding, tournament: Tournament): { label: string; do: Do }[] {
  const p = f.params as Record<string, string | number> & { groups: number[] };
  const one = f.players[0];
  const players = { go: 'players' as const, players: f.players };
  const settings = { go: 'settings' as const };
  const button = (label: Key, what: Do, n?: number | string) => ({ label: t(label, n), do: what });
  const remove = tournament.rounds.length ? [button('qcGo', players)] : [button('qcDropRow', { command: 'remove_player', args: { number: one } })];
  const merge = tournament.rounds.length ? [] : [button('qcMerge', { act: { do: 'merge', keep: f.players[0], drop: f.players[1] } })];
  const list: Record<string, () => { label: string; do: Do }[]> = {
    p01: () => [button('qcUpdateThat', { adopt: String(p.number) })],
    p03: () => [button('qcFillGroups', { sections: [...GROUPS].map((letter) => t('qcGroup', letter)) })],
    p04: () => [button('qcGo', settings)],
    p05: () => [button('qcGoDates', settings)],
    p06: () => [button('qcGoRound', settings, p.round), button('qcSpan', { act: { do: 'span', from: p.from, to: p.to } }, `${p.from}–${p.to}`)],
    p07: () => [button('qcUnshift', { act: { do: 'unshift' } })],
    p08: () => [button('qcFillTimes', settings)],
    p09: () => [button('qcToRounds', { act: { do: 'extraRound' } }, p.next)],
    p10: () => [button('qcMoveNotice', { act: { do: 'moveContacts' } })],
    p11: () => [button('qcStrip', { act: { do: 'stripTitle' } })],
    p12: () => [button('qcGo', { retitle: true })],
    p13: () => [button('qcFill', settings)],
    p15: () => [button('qcGoSettings', settings)],
    p16: () => [button('qcFinish', { act: { do: 'finished' } }), button('qcPlayoff', { act: { do: 'playoff' } })],
    p17: () => [button('qcUndo', { command: 'set_cancelled', args: { cancelled: false } })],
    p19: () => [button('qcUndo', { command: 'undo' })],
    p20: () => [button('qcWithdraw', { act: { do: 'withdraw', number: one } }, tournament.rounds.length + 1)],
    p21: () => [button('qcToBirth', { act: { do: 'birthYear', number: one } })],
    p22: () => [button('qcGo', players)],
    p23: () => remove,
    p24: () => remove,
    p25: () => [...merge, button('qcGo', players)],
    p26: () => [...merge, button('qcTwoPeople', { act: { do: 'ignore', keys: f.keys } })],
    p27: () => [button('qcToNational', { act: { do: 'nationalId', number: one } }), button('qcGo', players)],
    p28: () => [button('qcUseListed', { act: { do: 'listed', number: one, name: p.listed } }), button('qcChangeId', players)],
    p29: () => [button('qcGo', players)],
    p30: () => [button('qcUpdateRatings', { ratings: true })],
    p31: () => [button('qcUndo', { command: 'undo' })],
    p32: () => [button('qcFilter', players)],
    p33: () => [button('qcClearClubs', { act: { do: 'clearClubs', numbers: f.players } }, f.players.length)],
    p34: () => [button('qcOnly', players)],
    p35: () => [button('qcGo', players)],
    p37: () => [button('qcPinyin', { act: { do: 'pinyin', numbers: f.players } })],
  };
  const made = list[f.id]?.() ?? dataButtons(t, f, tournament) ?? [];
  // Whatever is only advice can be waved through; P26 has its own word for it.
  if (f.level === 'should' && !['p26', 'p16', 'p41', 'q46'].includes(f.id)) made.push(button('qcIgnore', { act: { do: 'ignore', keys: f.keys } }));
  return made;
}
