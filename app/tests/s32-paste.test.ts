// Pasted name lists (spec S32). Invented players only.
import { expect, test } from 'bun:test';
import { listCsv, readList } from '../src/lib/pasteList';

test('S32 T-R2-30 thirty lines with two duplicates and one bad line add twenty-seven', () => {
  const lines = Array.from({ length: 30 }, (_, i) => `棋手${i}`);
  lines[1] = '棋手1，1800，甲队';
  lines[2] = '棋手2\t1700';
  lines[10] = '棋手0';
  lines[11] = '旧人, 1500';
  lines[20] = '棋手20, abc';
  const read = readList(lines.join('\n'), ['旧人']);
  expect(read.filter((l) => l.state === 'add')).toHaveLength(27);
  expect(read.filter((l) => l.state === 'duplicate').map((l) => l.line)).toEqual([11, 12]);
  expect(read.filter((l) => l.state === 'bad').map((l) => l.line)).toEqual([21]);
  expect(listCsv(read).split('\n').slice(0, 3)).toEqual(['name,rating,club', '棋手0,,', '棋手1,1800,甲队']);
});
