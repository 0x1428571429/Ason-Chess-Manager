// S34 4.2, what a name holds: P19 to P24.
import { expect, test } from 'bun:test';
import { bench, entered, zh } from './s34';
import { sentence } from '../src/lib/quality';

const one = (name: string) => entered([{ name }, { name: 'Other, Person' }]);

test('T-Q-P19-N: doubled commas are tidied, said, and can be undone', async () => {
  const b = await one('Sample,, JR');
  expect(b.says(0, 'p19')).toBe('已整理 1 个姓名里的多余空格和逗号。');
  b.act(0, { do: 'tidy' });
  expect(b.all[0].players[0].name).toBe('Sample, JR');
  b.change('undo');
  expect(b.all[0].players[0].name).toBe('Sample,, JR');
});

test('T-Q-P19-B: a tidy name is not mentioned', async () => {
  expect((await one('Sample, JR')).ids(0)).not.toContain('p19');
});

test('T-Q-P19-E: tidying never changes the words', async () => {
  const b = await one('Li, Wei');
  expect(b.ids(0)).not.toContain('p19');
  b.act(0, { do: 'tidy' });
  expect(b.all[0].players[0].name).toBe('Li, Wei');
});

test('T-Q-P20-N: "withdrawn" typed in a name leads to a real withdrawal', async () => {
  const b = await one('张三（退赛）');
  expect(b.says(0, 'p20')).toBe('张三（退赛） 里写了“退赛”。名字里的字不会让他退出编排，请用退赛功能。');
  b.act(0, { do: 'withdraw', number: 1 });
  expect(b.all[0].players[0].name).toBe('张三');
  expect(b.all[0].players[0].withdrawnFromRound).toBe(1);
});

test('T-Q-P20-B: the word is found in another language and case', async () => {
  expect((await one('WITHDRAWN Hans')).ids(0)).toContain('p20');
});

test('T-Q-P20-E: an ordinary name is left alone', async () => {
  expect((await one('Example, Person')).ids(0)).not.toContain('p20');
});

test('T-Q-P21-N: a year at the end of a name moves to the year of birth', async () => {
  const b = await one('Zhang San 2014');
  expect(b.says(0, 'p21')).toBe('Zhang San 2014 末尾的 2014 像是出生年，放在姓名里年龄组算不到。');
  b.act(0, { do: 'birthYear', number: 1 });
  expect([b.all[0].players[0].name, b.all[0].players[0].birth]).toEqual(['Zhang San', '2014']);
});

test('T-Q-P21-B: a number in brackets is asked about too', async () => {
  expect((await one('Zhang San (3)')).ids(0)).toContain('p21');
});

test('T-Q-P21-E: a single digit is part of the name', async () => {
  expect((await one('Zhang San 2')).ids(0)).not.toContain('p21');
});

test('T-Q-P22-N: nothing but a dash after the comma', async () => {
  expect((await one('Li, -')).says(0, 'p22')).toBe('Li, - 只有姓没有名。');
});

test('T-Q-P22-B: nothing at all after the comma, and tidying keeps the comma', async () => {
  const b = await one('Li,');
  expect(b.ids(0)).toContain('p22');
  b.act(0, { do: 'tidy' });
  expect(b.all[0].players[0].name).toBe('Li,');
});

test('T-Q-P22-E: an initial is a given name', async () => {
  expect((await one('Li, W')).ids(0)).not.toContain('p22');
});

const refused = async (...names: string[]) => (await bench()).draft(names.map((name) => ({ name }))).map((f) => f.id);

test('T-Q-P23-N: byes typed as players may not be saved', async () => {
  const b = await bench();
  const found = b.draft([], 'spielfrei 3\nMister X');
  expect(found.map((f) => [f.id, f.level])).toEqual([['p23', 'must'], ['p23', 'must']]);
  const t = { players: [{ name: 'spielfrei 3' }, { name: 'Mister X' }], rounds: [] } as never;
  expect(sentence(zh, found[0], t)).toBe('“spielfrei 3”不是真棋手。轮空不用加假棋手，人数为奇数时编排会自动给一人轮空。');
});

test('T-Q-P23-B: "BYE" alone is caught', async () => {
  expect(await refused('BYE')).toEqual(['p23']);
});

test('T-Q-P23-E: names that only look like a bye are saved', async () => {
  expect(await refused('Byeworth, Test', 'Librecht, Test')).toEqual([]);
});

test('T-Q-P24-N: divider lines may not be saved, and those below can wait', async () => {
  expect(await refused('=====', 'WAITING LIST')).toEqual(['p24', 'p24']);
  const t = { players: [{ name: '=====' }], rounds: [] } as never;
  expect(sentence(zh, (await bench()).draft([{ name: '=====' }])[0]!, t)).toBe('“=====”像是分隔行，不是棋手。候补请把棋手状态设为“候补”。');
  const b = await one('Zhang, Wei');
  b.act(0, { do: 'waiting', text: 'Late, Comer' });
  expect(b.all[0].players).toHaveLength(2);
  const listed = (b.all[0] as unknown as { registrations: { name: string; signup: { waiting: boolean } }[] }).registrations;
  expect(listed.map((p) => p.signup.waiting)).toEqual([true]);
});

test('T-Q-P24-B: in any case', async () => {
  expect(await refused('Waiting List')).toEqual(['p24']);
});

test('T-Q-P24-E: a family name is no divider', async () => {
  expect(await refused('Waiting, John')).toEqual([]);
});
