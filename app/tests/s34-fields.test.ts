// S34 4.2, federations, clubs and what prizes and publication need: P31 to P37.
import { expect, test } from 'bun:test';
import { entered } from './s34';
import { guarding } from '../src/lib/quality';

const from = (federation: string) => entered([{ name: 'First, One', federation }]);

test('T-Q-P31-N: a code FIDE replaced is changed and said', async () => {
  const b = await from('SAU');
  expect(b.says(0, 'p31')).toBe('SAU 已改为 KSA。');
  b.act(0, { do: 'tidy' });
  expect(b.all[0].players[0].federation).toBe('KSA');
  const lower = await from('usa');
  expect(lower.says(0, 'p31')).toBe('协会“usa”已改为 USA。');
  lower.act(0, { do: 'tidy' });
  expect(lower.all[0].players[0].federation).toBe('USA');
});

test('T-Q-P31-B: a code already right says nothing', async () => {
  expect((await from('USA')).ids(0)).not.toContain('p31');
});

test('T-Q-P31-E: mixed case is made capitals', async () => {
  const b = await from('Usa');
  b.act(0, { do: 'tidy' });
  expect(b.all[0].players[0].federation).toBe('USA');
});

const five = (federation: string) => entered(Array.from({ length: 5 }, (_, i) => ({ name: `Person, ${i}`, federation })));

test('T-Q-P32-N: players with no federation are counted', async () => {
  expect((await five('')).says(0, 'p32')).toBe('5 人没有协会，FIDE 上报时会缺。');
});

test('T-Q-P32-B: everyone with a federation says nothing', async () => {
  expect((await five('CHN')).ids(0)).not.toContain('p32');
});

test('T-Q-P32-E: an event FIDE will not rate still gets the advice', async () => {
  const b = await five('');
  b.online(0, { op: 'event', fideEvent: '', ratedFide: false, ratedNational: null });
  expect(b.one(0, 'p32')!.level).toBe('should');
});

const clubbed = (...clubs: string[]) => entered(clubs.map((club, i) => ({ name: `Person, ${i}`, club })));

test('T-Q-P33-N: a placeholder club and a number for a club are asked about', async () => {
  const b = await clubbed('individual', '1987');
  expect(b.says(0, 'p33')).toBe('俱乐部写的是“individual”。没有俱乐部请留空，否则名单上会多出一个叫“individual”的俱乐部。');
  expect(b.one(0, 'p33')!.players).toEqual([1, 2]);
  b.act(0, { do: 'clearClubs', numbers: [1, 2] });
  expect(b.all[0].players.map((p) => p.club)).toEqual(['', '']);
});

test('T-Q-P33-B: a club with a number in its name is a club', async () => {
  expect((await clubbed('1987 Chess Club')).ids(0)).not.toContain('p33');
});

test('T-Q-P33-E: no club says nothing', async () => {
  expect((await clubbed('')).ids(0)).not.toContain('p33');
});

const category = (more: object) => ({ id: 1, name: 'Prize', ageFrom: null, ageTo: null, ratingFrom: null, ratingTo: null, sex: '', types: [], ...more });
async function prizes(people: Record<string, unknown>[], list: object[]) {
  const b = await entered(people);
  if (list.length) b.change('set_categories', { index: 0, categories: { referenceDate: '', manualTypes: false, list } });
  return b;
}
const unborn = ['张三', '李四', '王五'].map((name) => ({ name }));
const born = { name: '赵六', birth: '2015' };

test('T-Q-P34-N: age groups need years of birth', async () => {
  const b = await prizes([...unborn, born], [category({ ageTo: 12 })]);
  expect(b.says(0, 'p34')).toBe('3 名棋手没有出生年（张三、李四、王五…），年龄组排名会漏掉他们。');
});

test('T-Q-P34-B: with no age groups nothing is asked', async () => {
  expect((await prizes(unborn, [])).ids(0)).not.toContain('p34');
});

test('T-Q-P34-E: everyone born on record says nothing', async () => {
  expect((await prizes([born], [category({ ageTo: 12 })])).ids(0)).not.toContain('p34');
});

const unsexed = [{ name: 'Person, A' }, { name: 'Person, B' }, { name: 'Person, C', sex: 'f' }];

test('T-Q-P35-N: a prize for women needs the sex of everyone', async () => {
  expect((await prizes(unsexed, [category({ sex: 'f' })])).says(0, 'p35')).toBe('2 名棋手没填性别，女子奖可能漏人。');
});

test('T-Q-P35-B: with no prize or group for women nothing is asked', async () => {
  expect((await prizes(unsexed, [category({ ageTo: 12 })])).ids(0)).not.toContain('p35');
});

test('T-Q-P35-E: everyone filled in says nothing', async () => {
  expect((await prizes([{ name: 'Person, C', sex: 'f' }], [category({ sex: 'f' })])).ids(0)).not.toContain('p35');
});

async function young(...people: Record<string, unknown>[]) {
  const b = await entered(people);
  b.online(0, { op: 'set', auto: false, birthYear: false, minorInitials: true });
  return b;
}
const shown = (b: Awaited<ReturnType<typeof young>>) => (b.sent(0) as unknown as { players: { name: string }[] }).players.map((p) => p.name);
const child = { name: 'Sample, Junior', birth: '2015' };
const consent = { signup: { guardianConsent: true } };

test('T-Q-P36-N: minors without consent are published by their initials', async () => {
  const b = await young(child, { ...child, name: 'Example, Young' });
  expect(b.says(0, 'p36')).toBe('2 名未成年棋手未确认同意公开，将只显示姓名首字母。');
  expect(b.publish(0).ok).toBe(true);
  expect(shown(b)).not.toContain('Sample, Junior');
});

test('T-Q-P36-B: eighteen on the first day is grown up', async () => {
  const b = await young({ name: 'Sample, Junior', birth: '2008-12-20' });
  expect(b.ids(0)).not.toContain('p36');
});

test('T-Q-P36-E: with consent confirmed the full name is published', async () => {
  const b = await young({ ...child, ...consent });
  expect(b.ids(0)).not.toContain('p36');
  expect(b.publish(0).ok).toBe(true);
  expect(shown(b)).toEqual(['Sample, Junior']);
});

test('T-Q-P37-N: a name in Chinese alone must have Latin letters before the TRF file', async () => {
  const b = await entered([{ name: '张三' }]);
  expect(b.says(0, 'p37')).toBe('张三 的姓名只有中文，TRF 和 FIDE 上报需要拉丁字母。');
  expect(guarding(b.find(0), 'export').map((f) => f.id)).toContain('p37');
  b.act(0, { do: 'pinyin', numbers: [1] });
  expect(b.ids(0)).not.toContain('p37');
});

test('T-Q-P37-B: pinyin on record says nothing', async () => {
  expect((await entered([{ name: '张三', latinName: 'Zhang, San' }])).ids(0)).not.toContain('p37');
});

test('T-Q-P37-E: a Latin name says nothing', async () => {
  expect((await entered([{ name: 'Li, Wei' }])).ids(0)).not.toContain('p37');
});
