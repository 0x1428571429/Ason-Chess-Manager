// What the global checks (spec 14.4) rest on.
import { expect, test } from 'bun:test';
import { compare, prune } from '../checks/baseline';
import { ids, normal } from '../checks/lib';

test('case numbers are read out of a test title, ranges filled in', () => {
  expect(ids('T01–T03: entered from the keyboard')).toEqual(['T01', 'T02', 'T03']);
  expect(ids('T-F2, T-F3: dropping out')).toEqual(['T-F2', 'T-F3']);
  expect(ids('S01-N01 and T1')).toEqual(['S01-N01', 'T1']);
  expect(ids('T10')).not.toContain('T1');
  expect(ids('UTF8 and AT-X9')).toEqual([]);
});

test('a message of the spec and of a language pack compare equal', () => {
  expect(normal('第 5 轮第 12 台：½')).toBe(normal('第 {n} 轮第 {m} 台：{k}'));
  expect(normal('张三 缺席')).toBe(normal('{n} 缺席'));
  expect(normal('已录')).not.toBe(normal('未录'));
});

const BACKLOG = '# old failures\na\nb\n';

test('a failure that is not in the baseline fails the check, one that is does not', () => {
  expect(compare(['a', 'b'], BACKLOG)).toEqual({ size: 2, fresh: [], fixed: [] });
  expect(compare(['a', 'b', 'c'], BACKLOG).fresh).toEqual(['c']);
});

test('a fixed item of the baseline fails the check until pruning takes it out', () => {
  expect(compare(['b'], BACKLOG).fixed).toEqual(['a']);
  const pruned = prune(['b', 'c'], BACKLOG);
  expect(pruned).toBe('# old failures\nb\n');
  // Pruning never adds: the new failure still fails.
  expect(compare(['b', 'c'], pruned)).toEqual({ size: 1, fresh: ['c'], fixed: [] });
});
