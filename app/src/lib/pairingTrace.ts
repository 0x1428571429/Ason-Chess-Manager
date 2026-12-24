/** S27: what the core says about why a round was paired as it was. */
import type { Player } from './api';
import type { Key, Translate } from './i18n';
import { nameOf } from './adjust';

export interface Side { tpn: number; score: number; group: number; white: number; black: number; preference: 'w' | 'b' | ''; strength: number; absent: number[] }
export interface Explanation {
  round: number; board: number; white: number; black: number;
  recorded: boolean; roundRobin: boolean; dutch: boolean;
  sides: Side[]; colorReason: string; floatInfo: number; standard: boolean;
  manual: { engine: [number, number]; reason: string } | null;
  bye: { tpn: number; reason: string } | null;
  relaxed: string[];
}
export type WhyNot =
  | { kind: 'met'; round: number } | { kind: 'absent'; player: number }
  | { kind: 'forbidden' | 'colour' | 'unpairable' | 'equal' }
  | { kind: 'floaters'; then: number; now: number; criterion: number }
  | { kind: 'worse' | 'better'; criterion: number };
export interface Candidate { player: number; suitability: number | null; diff: number; colourOk: boolean; met: number | null; forbidden: boolean; floats: boolean; rest: boolean }

const REASONS: Partial<Record<string, Key>> = { '5.2.2': 'xpR522', '5.2.3': 'xpR523', '5.2.4': 'xpR524', '5.2.5': 'xpR525' };

/** The window's title: the round, the table and who meets. */
export const titleOf = (t: Translate, players: Player[], e: Explanation) =>
  t('xpTitle', e.round, e.board, t('xpPair', nameOf(players, e.white), nameOf(players, e.black)));

/** The lines of the explanation, in the order the window says them. */
export function linesOf(t: Translate, players: Player[], e: Explanation): string[] {
  const name = (n: number) => nameOf(players, n);
  if (!e.recorded) return [t('xpNoRecord')];
  const lines: string[] = [];
  if (e.manual) {
    lines.push(t('xpManual', e.manual.engine[0], e.manual.engine[1]));
    if (e.manual.reason) lines.push(t('xpReason', e.manual.reason));
  }
  const [white, black] = e.sides;
  if (white && black && !e.roundRobin) {
    if (white.score === black.score) lines.push(t('xpSameGroup', white.score, white.group));
    else lines.push(t('xpTwoGroups', t('xpInGroup', name(white.tpn), white.score, white.group), t('xpInGroup', name(black.tpn), black.score, black.group)));
  }
  const colour = (side: Side) => (side.preference
    ? t(side.preference === 'w' ? 'xpShouldWhite' : 'xpShouldBlack', name(side.tpn), side.black, side.white)
    : side.absent.length
      ? t('xpNoHistory', name(side.tpn), side.absent.join(', '))
      : t('xpNoPref', name(side.tpn)));
  // A game turned round by hand has no rule behind its colours.
  if (e.roundRobin) lines.push(t('xpBerger'));
  else if (white && black && !e.manual) {
    const reason = REASONS[e.colorReason];
    lines.push(t('xpColourLine', name(white.tpn), colour(white), colour(black)) + (reason ? t(reason) : ''));
  }
  // Another system than FIDE Dutch: the groups and the colours are all we say.
  if (e.dutch && !e.manual) {
    lines.push(e.floatInfo ? t('xpFloat', name(e.floatInfo)) : t('xpNoFloat'));
    lines.push(t(e.standard ? 'xpStandard' : 'xpExchanged'));
  }
  if (e.bye && !e.roundRobin) lines.push(t('xpBye', name(e.bye.tpn)));
  return lines;
}

export function whyNotText(t: Translate, players: Player[], why: WhyNot): string {
  switch (why.kind) {
    case 'met': return t('xpMet', why.round);
    case 'absent': return t('xpAbsent', nameOf(players, why.player));
    case 'forbidden': return t('xpForbidden');
    case 'colour': return t('xpSameColour');
    case 'unpairable': return t('xpUnpairable');
    case 'floaters': return t('xpFloaters', why.then, why.now, `C${why.criterion}`);
    case 'worse': return t('xpWorse', `C${why.criterion}`);
    case 'equal': return t('xpEqual');
    case 'better': return t('xpBetter', `C${why.criterion}`);
  }
}
