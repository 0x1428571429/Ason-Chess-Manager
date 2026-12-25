// The words of notifications (spec S30). Invented players only.
import { expect, test } from 'bun:test';
import { translator } from '../src/lib/i18n';
import { messageText, withUnsubscribe } from '../src/lib/messageText';

test('S30-N01 the pairing message names the board, the colour and the opponent', () => {
  expect(messageText('zh', { type: 'pairing', round: 6, board: 12, white: true, opponent: '赵六', rating: 2210 })).toBe('第 6 轮：第 12 台，执白对 赵六（2210）。');
  expect(messageText('zh', { type: 'pairing', round: 6, board: 12, white: true, opponent: '赵六', rating: null })).toBe('第 6 轮：第 12 台，执白对 赵六。');
});

test('S30-N02 S30-N03 a corrected pairing and a moved table say so', () => {
  const at = { type: 'repaired', round: 6, board: 14, white: false, opponent: '周七', oldBoard: 12, boardOnly: false } as const;
  expect(messageText('zh', at)).toBe('第 6 轮对阵已更正：现在第 14 台，执黑对 周七。');
  expect(messageText('zh', { ...at, board: 7, oldBoard: 5, boardOnly: true })).toBe('第 6 轮：你的台次从 5 台改为 7 台。');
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

test('S30 T06 the other colour, a corrected result, and the count asked about before an announcement', () => {
  expect(messageText('zh', { type: 'pairing', round: 6, board: 3, white: false, opponent: '周七', rating: 1900 })).toBe('第 6 轮：第 3 台，执黑对 周七（1900）。');
  expect(messageText('zh', { type: 'repaired', round: 6, board: 2, white: true, opponent: '周七', oldBoard: 4, boardOnly: false })).toBe('第 6 轮对阵已更正：现在第 2 台，执白对 周七。');
  expect(messageText('zh', { type: 'result', round: 6, outcome: 'draw', points: 4.5, rank: 3, corrected: true })).toBe('第 6 轮结果已更正：和。当前 4.5 分，第 3 名。');
  expect(translator('zh')('nfConfirm', 312)).toBe('将发送给 312 位订阅者。');
});

test('S32 the words for the welcome, a sample that stays at home, and collaboration without the desktop app', () => {
  const t = translator('zh');
  expect(t('wcBefore')).toBe('你之前用过什么软件？');
  expect(t('sampleEvent')).toBe('示例赛事不能发布。');
  expect(t('cbDesktopOnly')).toBe('协同功能需要桌面版。');
});
