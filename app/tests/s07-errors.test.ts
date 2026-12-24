// S07: what the core refuses about the starting numbers, and the words for it.
import { expect, test } from 'bun:test';
import { zh } from '../src/locales/zh';
import { at, fx } from '../e2e/fx';

test('S07-T05 S07-E01: a number does not change without a reason once play has begun', async () => {
  const change = { index: 0, number: 3, to: 5, reason: '', at: '2026-01-01 10:00' };

  const locked = await fx(at(4));
  expect(() => locked.send('move_number', change)).toThrow('numbersLocked');
  expect(zh.numbersLocked).toBe('起始编号已锁定，强制修改要填写原因。');

  const open = await fx(at(1));
  expect(() => open.send('move_number', change)).toThrow('needReason');

  const closed = await fx({ ...at(2), numbering: { source: 'fideThenNational', keys: ['rating', 'title', 'name'], seed: 0, lockedAfter: 4, insertLate: false, lastEntry: 2, checkIn: false } });
  expect(() => closed.send('add_players', { index: 0, text: '李四' })).toThrow('tooLate');
  expect(zh.tooLate).toBe('已过迟到报名的最晚轮次。');
});
