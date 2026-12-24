// S10: what the core refuses when a round is asked for, and the words for it.
import { expect, test } from 'bun:test';
import { zh } from '../src/locales/zh';
import { event } from '../e2e/event';

test('S10 T06 S10-E03 S10-B02: each refusal has its code and its words', async () => {
  const { send } = await event(0, 8, 7);
  const options = { accelerated: true, groupSize: 3, avoid: false, avoidRounds: 2, avoidBy: 'club', useForbidden: true, colour: 'white', seed: 0, tables: 0 };
  const pair = (more: object = {}) => () => send('pair', { index: 0, options: { ...options, ...more } });
  expect(pair()).toThrow('accelerationGroup');
  expect(zh.accelerationGroup).toBe('A 组人数要是偶数，且不超过参赛人数。');
  pair({ accelerated: false })();
  for (let board = 0; board < 4; board++) send('set_result', { index: 0, round: 0, board, result: 'draw' });
  expect(pair({ groupSize: 0 })).toThrow('accelerationLate');
  expect(zh.accelerationLate).toBe('第 1 轮编排后不能开启加速。');
  const t = send('list')[0];
  expect(() => send('set_options', { index: 0, info: t.info, rounds: 8, cycles: 1, protectClub: false, accelerated: false, tieBreaks: [], rateSpecial: false })).toThrow('tooManyRounds');
  expect(zh.tooManyRounds).toBe('轮数超过人数能编出的上限，后面会编不出来。');
  // What a cancelled pairing answers with; the window says nothing for it.
  expect(zh.pairingStopped).toBe('已取消编排。');
});
