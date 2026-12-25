// The words of notifications (spec S30). Invented players only.
import { expect, test } from 'bun:test';
import { messageText, withUnsubscribe } from '../src/lib/messageText';

test('S30-N01 the pairing message names the board, the colour and the opponent', () => {
  expect(messageText('zh', { type: 'pairing', round: 6, board: 12, white: true, opponent: '赵六', rating: 2210 })).toBe('第 6 轮：第 12 台，执白对 赵六（2210）。');
  expect(messageText('zh', { type: 'pairing', round: 6, board: 12, white: true, opponent: '赵六', rating: null })).toBe('第 6 轮：第 12 台，执白对 赵六。');
});

test('S30-N02 S30-N03 a corrected pairing and a moved table say so', () => {
  const at = { type: 'repaired', round: 6, board: 14, white: false, opponent: '周七', oldBoard: 12, boardOnly: false } as const;
  expect(messageText('zh', at)).toBe('第 6 轮对阵已更正：现在第 14 台，执黑对 周七。');
  expect(messageText('zh', { ...at, board: 7, oldBoard: 5, boardOnly: true })).toContain('你的台次从 5 台改为 7 台');
});

test('S30-N04 the result message gives points and rank', () => {
  expect(messageText('zh', { type: 'result', round: 6, outcome: 'win', points: 5, rank: 3, corrected: false })).toBe('第 6 轮结果：胜。当前 5 分，第 3 名。');
});

test('S30-N05 the reminder before a round', () => {
  expect(messageText('zh', { type: 'reminder', round: 7, board: 5, minutes: 15 })).toBe('第 7 轮 15 分钟后开始，第 5 台。');
});

test('S30-N06 registration status, and every message carries the way out', () => {
  expect(messageText('zh', { type: 'registration', promoted: false, place: 0 })).toBe('你的报名已通过。');
  expect(messageText('zh', { type: 'registration', promoted: true, place: 1 })).toBe('候补第 1 位已补入。');
  expect(withUnsubscribe('zh', { type: 'announcement', text: '午休到 14:00' }, 'https://x.test/u/1')).toBe('午休到 14:00\n退订：https://x.test/u/1');
});
