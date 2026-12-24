// S27: the words of the explanation window, each line and each answer.
import { expect, test } from 'bun:test';
import { translator } from '../src/lib/i18n';
import { linesOf, whyNotText, type Explanation, type Side } from '../src/lib/pairingTrace';
import { zh } from '../src/locales/explain/zh';

const t = translator('zh');
const players = ['王一', '赵二', '李三', '周四'].map((name) => ({ name })) as never;
const side = (tpn: number, more: Partial<Side> = {}): Side => ({ tpn, score: 1, group: 4, white: 1, black: 2, preference: '', strength: 0, absent: [], ...more });
const told: Explanation = {
  round: 3, board: 1, white: 1, black: 2, recorded: true, roundRobin: false, dutch: true,
  sides: [side(1, { preference: 'w', strength: 2 }), side(2)], colorReason: '5.2.1', floatInfo: 0, standard: true, manual: null, bye: null, relaxed: [],
};

test('S27 T03: the lines of an explanation say the groups, the colours and the floats', () => {
  expect(linesOf(t, players, told)).toEqual([
    '两人都在 1 分组（4 人）。',
    '王一执白：王一已执黑 2 次、执白 1 次，应执白；赵二无颜色要求。',
    zh.xpNoFloat,
    zh.xpStandard,
  ]);
  const other = linesOf(t, players, { ...told, sides: [side(1), side(2, { score: 0, group: 3 })], floatInfo: 1, standard: false, bye: { tpn: 4, reason: 'lowest' } });
  expect(other[0]).toBe('王一在 1 分组（4 人），赵二在 0 分组（3 人）。');
  expect(other).toContain('王一从高分组下浮。');
  expect(other).toContain('为满足各项条件，没有按 S1 对 S2 的顺序配对。');
  expect(other).toContain('本轮轮空：周四（最低分组中未曾轮空者）。');
  expect(linesOf(t, players, { ...told, roundRobin: true, dutch: false })).toEqual(['按 Berger 表分配颜色。']);
});

test('S27-N03 S27-E02: a changed board and a round without a record are said so', () => {
  expect(linesOf(t, players, { ...told, manual: { engine: [3, 4], reason: '' } })[0]).toBe('这一台经过手工调整，引擎原配为 3 – 4。');
  expect(linesOf(t, players, { ...told, recorded: false })).toEqual(['这一轮不是由本软件编排的，没有配对记录。']);
});

test('S27-E01 S27-N01 S27-N02: every answer to "why not" has its words', () => {
  expect(whyNotText(t, players, { kind: 'met', round: 3 })).toBe('两人已在第 3 轮相遇（绝对条件）。');
  expect(whyNotText(t, players, { kind: 'floaters', then: 2, now: 0, criterion: 6 })).toBe('这样配会让 2 人浮动，当前配对只有 0 人（质量条件 C6 更差）。');
  expect(whyNotText(t, players, { kind: 'equal' })).toBe('这样配同样合法且同样好，当前配对按编号顺序优先。');
  expect(whyNotText(t, players, { kind: 'forbidden' })).toBe('两人被设为不能相遇（绝对条件）。');
  expect(whyNotText(t, players, { kind: 'absent', player: 3 })).toBe('李三本轮缺席。');
  expect(whyNotText(t, players, { kind: 'colour' })).toBe('两人都必须执同一种颜色（绝对条件）。');
  expect(whyNotText(t, players, { kind: 'unpairable' })).toBe('这样配会使其余棋手无法编排（绝对条件）。');
  expect(whyNotText(t, players, { kind: 'worse', criterion: 12 })).toBe('这样配在质量条件 C12 上更差。');
  expect(whyNotText(t, players, { kind: 'better', criterion: 12 })).toBe('按现在的数据，这样配在质量条件 C12 上更好；本轮编排后有过手工调整或数据改动。');
});
