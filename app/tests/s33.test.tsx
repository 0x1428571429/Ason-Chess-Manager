// S33: what the screens say about Chinese names, tie-breaks and other games.
import { expect, test } from 'bun:test';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Player } from '../src/lib/api';
import { formSpec } from '../src/lib/formLink';
import { translator } from '../src/lib/i18n';
import { sided } from '../src/lib/sides';
import { column } from '../src/lib/ties';
import { NameCells } from '../src/views/NameCells';

const zh = translator('zh');

test('S33 T04 a name that reads two ways is marked for a second look', () => {
  const player = { name: '杨乐乐', localName: '杨乐乐', latinName: 'Yang, Lele', latinDoubt: [{ hanzi: '乐', readings: ['le', 'yue'], chosen: '' }] } as unknown as Player;
  const html = renderToStaticMarkup(<table><tbody><tr><NameCells t={zh} player={player} local={(v) => v} latin={(v) => v} onSave={() => {}} /></tr></tbody></table>);
  expect(html).toContain('class="unsure"');
  expect(html).toContain('‘乐’可读 le 或 yue，请确认');
});

test('S33 T-R2-31 a Chinese screen heads a tie-break in both languages, with FIDE\'s article', () => {
  const head = column({ code: 'BH', modifier: 'NONE' } as never, zh, 'zh', '说明');
  expect(head.text).toBe('对手分 / Buchholz');
  expect(head.title).toBe('FIDE Buchholz · C.07 8.1\n说明');
  expect(column({ code: 'BH', modifier: 'NONE' } as never, translator('en'), 'en', 'about').text).toBe('BH');
});

test('S33 T-C-118 xiangqi sides are first and second', () => {
  expect(sided(zh, 'xiangqi', 'zh')('white')).toBe('先手');
  expect(sided(zh, 'go', 'zh')('white')).toBe('执黑');
  expect(sided(zh, undefined, 'zh')('white')).toBe(zh('white'));
});

test('S33 the registration form says how a minor\'s name will show only when results are published', () => {
  const t = { name: '公开赛', info: {} } as never;
  const form = { fields: {}, questions: [], cap: 0, fee: '', deadline: '', payLink: '', payNote: '', venue: '', mapLink: '' } as never;
  expect('minorName' in formSpec(t, form)).toBe(false);
  expect(formSpec({ name: '公开赛', info: {}, office: { online: { minorInitials: true } } } as never, form)).toMatchObject({ minorName: 'initials' });
});
