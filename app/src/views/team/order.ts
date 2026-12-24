// A lineup keeps the team's board order (S15).
import type { Key, Translate } from '../../lib/i18n';

/** A refusal kept as a key and its values, so that it follows a change of language. */
export type Refusal = [Key, (number | string)?, (number | string)?, (number | string)?];
export const said = (t: Translate, refusal: Refusal | null) => (refusal ? t(...refusal) : '');

/** What is wrong with seating these players from board 1; null when nothing is. */
export function orderError(order: number[], lineup: number[], name: (n: number) => string): Refusal | null {
  const i = lineup.findIndex((n, at) => at > 0 && order.indexOf(lineup[at - 1]) > order.indexOf(n));
  return i < 0 ? null : ['tmOrderError', name(lineup[i - 1]), name(lineup[i]), i];
}
