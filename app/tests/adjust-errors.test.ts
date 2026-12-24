// S04: what the core refuses on the pairing screen, and the words for it.
import { expect, test } from 'bun:test';
import type { Tournament } from '../src/lib/api';
import { zh } from '../src/locales/zh';
import { at, fx } from '../e2e/fx';

test('S04-T03 S04-E02: each refusal has its code and its words', async () => {
  const made = await fx(at(5), { next: true });
  const t = made.saved()[0] as Tournament;
  const consent = { force: false, reason: '', at: '2026-01-01 10:00' };
  // Two who have met: whoever White of board 1 played in round 1 takes Black's place.
  const white = t.rounds[5].boards[0].white;
  const first = t.rounds[0].boards.find((b) => b.white === white || b.black === white)!;
  const op = { op: 'swap', a: t.rounds[5].boards[0].black, b: first.white === white ? first.black : first.white };
  const adjust = (more: object = {}) => () => made.send('adjust', { index: 0, round: 6, op, consent, ...more });

  expect(adjust()).toThrow('illegal');
  expect(zh.illegal).toBe('违反配对规则，已拒绝。');
  expect(adjust({ consent: { ...consent, force: true, reason: '短' } })).toThrow('needReason');
  expect(zh.needReason).toBe('请填写理由。');
  expect(adjust({ op: { op: 'number', board: 0, number: 0 } })).toThrow('badTable');
  expect(zh.badTable).toBe('台号超出范围。');
  expect(() => made.send('repair_round', { index: 0, round: 5, keepPresets: true, discardResults: true, at: consent.at })).toThrow('laterRounds');
  expect(zh.laterRounds).toBe('请先删除之后的轮次。');

  const robin = await fx('FX-06b');
  robin.send('pair', { index: 0 });
  expect(() => robin.send('adjust', { index: 0, round: 1, op: { op: 'unpair', board: 0 }, consent })).toThrow('swissOnly');
  expect(zh.swissOnly).toBe('只适用于瑞士制。');
});
