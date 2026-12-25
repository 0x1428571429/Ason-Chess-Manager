// The operation log as a file (spec S31). Invented players only.
import { expect, test } from 'bun:test';
import { operationsCsv } from '../src/lib/oplog';

test('S31 T02 the CSV has every column of an entry, and a formula stays words', () => {
  const csv = operationsCsv([{ seq: 1, at: 0, by: 'local', device: 'PC', event: 'e', action: 'result.set', round: 2, target: 'B1', before: '', after: '=1+1', reason: 'a, "b"' }],
    ['时间', '操作人', '设备', '赛事', '操作', '轮次', '对象', '之前', '之后', '原因']);
  const [head, row] = csv.slice(1).split('\r\n');
  expect(head!.split(',')).toHaveLength(10);
  expect(row).toBe(`1970-01-01T00:00:00.000Z,local,PC,e,result.set,2,B1,,'=1+1,"a, ""b"""`);
});
