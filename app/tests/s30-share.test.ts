// The picture of a round to send around (spec S30). Invented players only.
import { expect, test } from 'bun:test';
import { pictures, split } from '../src/lib/shareImage';

const rows = (n: number) => Array.from({ length: n }, (_, i) => ({ board: i + 1, white: `白${i}`, black: `黑${i}` }));

test('S30-B01 101 boards make two pictures and 100 make one', () => {
  expect(split(rows(101)).map((p) => p.length)).toEqual([100, 1]);
  expect(split(rows(100))).toHaveLength(1);
});

test('S30 T-R2-23 250 boards make three pictures', () => {
  expect(pictures('公开赛', '第 3 轮', rows(250), 'https://x.test/t/1', '<svg/>')).toHaveLength(3);
});

test('S30 T-R2-22 a picture has title and round on top, the code and the link below', () => {
  const [p] = pictures('A & B 公开赛', '第 3 轮', rows(2), 'https://x.test/t/1', '<svg viewBox="0 0 1 1"></svg>');
  expect(p!.svg.indexOf('A &amp; B 公开赛')).toBeLessThan(p!.svg.indexOf('白0'));
  expect(p!.svg.indexOf('白0')).toBeLessThan(p!.svg.indexOf('width="200" height="200"'));
  expect(p!.svg).toContain('https://x.test/t/1');
});
