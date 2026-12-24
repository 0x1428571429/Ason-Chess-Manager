import { expect, test } from 'bun:test';
import type { Tournament } from '../src/lib/api';
import { fixable, say, type Finding } from '../src/lib/checks';
import { translator } from '../src/lib/i18n';

const event = { players: [{ name: '甲' }, { name: '乙' }, { name: '丙' }], scoring: { win: 6, draw: 2, loss: 0 }, byeRules: { pabPoints: 'win' } } as unknown as Tournament;
const finding = (id: Finding['id'], more: Partial<Finding> = {}): Finding => ({ id, level: 'info', round: 5, count: 1, players: [], ...more });

// The core reports it once backups exist (S14); its words are ready.
test('an old backup is told in minutes, with nothing to press yet', () => {
  const old = finding('unsaved_backup', { count: 45 });
  expect(say(old, translator('zh'), event, 'zh')).toBe('上次备份在 45 分钟前。');
  expect(fixable(old)).toBe(false);
});

test('names are joined as the language does, and a bye is worth what the scoring says', () => {
  expect(say(finding('unknown_absence', { players: [1, 2, 3] }), translator('zh'), event, 'zh')).toBe('甲、乙和丙上一轮弃权输，本轮是否还来？');
  expect(say(finding('odd_players', { count: 39 }), translator('zh'), event, 'zh')).toBe('本轮 39 人参赛，会有 1 人轮空（得 3 分）。');
});
