// S32 T-C-117: the pre-event list follows the settings, and its paragraph says
// how ties are broken and what a bye is worth.
import { expect, test } from 'bun:test';
import type { Tournament } from '../src/lib/api';
import { known, noted, paragraph } from '../src/lib/checklist';
import { translator } from '../src/lib/i18n';
import { nameKey } from '../src/lib/ties';
import { WORDS } from '../src/views/PreEvent';

const event = (more: object = {}) => ({
  system: 'swiss', roundsPlanned: 9, info: { timeControl: '', prizes: '' }, scoring: { win: 2, draw: 1, loss: 0 },
  byeRules: { pabPoints: 'win', halfAllowed: true, halfMax: 2 }, ...more,
}) as unknown as Tournament;
const ties = [{ code: 'BH' }, { code: 'SB' }] as Tournament['tieBreakList'];
const t = translator('en');
const words = {
  swiss: t('swiss'), roundRobin: t('roundRobin'), tieBreak: (code: never) => t(nameKey(code)),
  line: (key: string, a?: string | number, b?: string | number) =>
    WORDS.en[`line${key[0]!.toUpperCase()}${key.slice(1)}` as 'lineFormat'].replace('{a}', String(a)).replace('{b}', String(b)),
};

test('S32 T-C-117 the paragraph for the regulations names the tie-breaks in order and the bye rules', () => {
  const text = paragraph(event(), ties, words as never);
  expect(text).toContain('System: Swiss, 9 rounds.');
  expect(text).toContain(`Tie-breaks, in order: ${t(nameKey('BH'))} → ${t(nameKey('SB'))}.`);
  expect(text).toContain('A pairing-allocated bye scores 1 point(s).');
  expect(text).toContain('at most 2 per player');
  expect(text).not.toContain('Time control');
  // A changed setting changes the text.
  const changed = paragraph(event({ roundsPlanned: 7, byeRules: { pabPoints: 'draw', halfAllowed: false, halfMax: 0 }, checklist: { lateMinutes: 30 } }), [ties[1]!], words as never);
  expect(changed).toContain('7 rounds');
  expect(changed).toContain('scores 0.5 point(s)');
  expect(changed).toContain('Half-point byes are not given.');
  expect(changed).toContain('more than 30 minutes');
});

test('S32 T-C-117 printed lists tick themselves; what is not yet set is not ticked', () => {
  expect(known(event(), false)).toMatchObject({ timeControl: false, late: false, packScoresheets: false, packBackup: false });
  const kept = noted({}, ['scoresheets', 'standings', 'alphaPairings'])!;
  expect(kept.printed).toEqual(['scoresheets', 'alphaPairings']);
  expect(noted(kept, ['scoresheets'])).toBeUndefined();
  expect(known(event({ checklist: kept }), true)).toMatchObject({ packScoresheets: true, packPairings: true, packTents: false, packBackup: true });
});

test('S32 T-C-117 the Chinese paragraph as it is copied into the regulations', () => {
  const zh = translator('zh');
  const said = {
    swiss: zh('swiss'), roundRobin: zh('roundRobin'), tieBreak: (code: never) => zh(nameKey(code)),
    line: (key: string, a?: string | number, b?: string | number) =>
      WORDS.zh[`line${key[0]!.toUpperCase()}${key.slice(1)}` as 'lineFormat'].replace('{a}', String(a)).replace('{b}', String(b)),
  };
  const info = { timeControl: '90+30', prizes: '前三名' };
  const lines = paragraph(event({ info, checklist: { lateMinutes: 30 } }), ties, said as never).split('\n');
  expect(lines).toEqual([
    '赛制：瑞士制，共 9 轮。',
    '用时：90+30。',
    '开赛后迟到超过 30 分钟的棋手判负。',
    '破同分顺序：Buchholz → 索伯分。',
    '编排轮空得 1 分。',
    '可申请半分轮空，每人最多 2 次。',
    '奖金：前三名',
  ]);
  const none = paragraph(event({ byeRules: { pabPoints: 'win', halfAllowed: false, halfMax: 0 } }), ties, said as never);
  expect(none).toContain('不提供半分轮空。');
});
