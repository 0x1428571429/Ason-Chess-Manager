/**
 * The prize table (S12) as the screens hold it: the same shape and defaults as
 * `op_core::prizes`, where the money is worked out.
 */
import type { Tournament } from './api';
import type { Translate } from './i18n';

export type SplitMode = 'noSplit' | 'splitEqual' | 'hort';
export type ConflictRule = 'higherValue' | 'mainFirst' | 'categoryFirst';
export interface Prize { id: number; category: string; place: number; amount: number; label: string; nonCash: boolean }
export interface PrizeTable {
  currency: string; splitMode: SplitMode; hortShare: number; onePrizePerPlayer: boolean;
  conflictRule: ConflictRule; roundTo: number; prizes: Prize[];
}

export const NO_PRIZES: PrizeTable = {
  currency: 'CNY', splitMode: 'noSplit', hortShare: 0.5, onePrizePerPlayer: true, conflictRule: 'higherValue', roundTo: 1, prizes: [],
};
export const CURRENCIES = ['CNY', 'HKD', 'TWD', 'USD', 'EUR', 'GBP', 'CHF', 'AED', 'INR', 'RUB'];
export const OVERALL = 'overall';

/** A category as the lists name it. */
export function categoryName(t: Translate, category: string): string {
  if (category === OVERALL) return t('prizeOverall');
  return category.split('+').map((condition) => {
    const value = condition.slice(condition.indexOf(':') + 1);
    if (condition === 'sex:f') return t('prizeFemale');
    if (condition === 'sex:m') return t('prizeMale');
    return condition.startsWith('below:') ? t('prizeBelow', value) : value;
  }).join(' ');
}

/** What can be chosen: the usual categories, the field's own, and those in use. */
export function categoryChoices(tournament: Tournament, table: PrizeTable): string[] {
  const ages = ['U8', 'U10', 'U12', 'U14', 'U16', 'U18', 'U20', 'S50', 'S65'];
  const own = (key: 'federation' | 'club' | 'grade' | 'level') => [...new Set(tournament.players.map((p) => p[key] ?? '').filter(Boolean))].sort().map((v) => `${key}:${v}`);
  return [...new Set([
    OVERALL, 'sex:f', 'sex:m',
    ...ages.map((a) => `age:${a}`), ...ages.map((a) => `age:${a}+sex:f`),
    ...[1400, 1600, 1800, 2000].map((r) => `below:${r}`),
    ...own('federation'), ...own('club'), ...own('grade'), ...own('level'),
    ...table.prizes.map((p) => p.category),
  ])];
}

export const money = (amount: number) => String(Math.round(amount * 100) / 100);
export const totalOf = (prizes: Prize[]) => prizes.reduce((sum, p) => sum + (p.nonCash ? 0 : Math.round(p.amount * 100)), 0) / 100;

/** "1-10: 8000 5000 …" as places and amounts; nothing when it is not that. */
export function bulk(text: string): { place: number; amount: number }[] | undefined {
  const found = /^\s*(\d+)(?:\s*[-–~]\s*(\d+))?\s*[:：]\s*(.+?)\s*$/.exec(text);
  if (!found) return undefined;
  const from = Number(found[1]);
  const to = Number(found[2] ?? found[1]);
  const amounts = found[3].split(/[\s,，、]+/).map(Number);
  if (from < 1 || to < from || amounts.length !== to - from + 1 || amounts.some((a) => !Number.isFinite(a) || a < 0)) return undefined;
  return amounts.map((amount, i) => ({ place: from + i, amount }));
}
