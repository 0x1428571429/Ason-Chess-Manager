// S34 4.5, 8.4 and 8.5: names, codes and columns. Invented players only.
import { expect, test } from 'bun:test';
import { bench, entered, list, zh } from './s34';
import { sentence } from '../src/lib/quality';

const has = async (people: Record<string, unknown>[], id: string) => (await entered(people)).ids(0).includes(id);
const many = (count: number, fields: (i: number) => Record<string, unknown>) => Array.from({ length: count }, (_, i) => fields(i));

test('S34 T-Q-P44-N text read in the wrong code page is blocked and read again', async () => {
  const b = await entered([{ name: 'MÃ¼ller, Testa' }, {}]);
  expect(b.one(0, 'p44')!.level).toBe('must');
  expect(b.publish(0).refused).toBe('quality');
  b.act(0, { do: 'redecode' });
  expect(b.all[0]!.players.map((p) => p.name)).toContain('Müller, Testa');
  expect(b.ids(0)).not.toContain('p44');
});

test('S34 T-Q-P44-B real accented letters are left alone', async () => {
  expect(await has([{ name: 'Testão, Ana' }, { name: 'Ångström, Testo' }], 'p44')).toBe(false);
});

test('S34 T-Q-P44-E a garbled fragment alone is enough', async () => {
  expect(await has([{ name: 'Testa, Ren', club: 'CafÃ© Club' }], 'p44')).toBe(true);
});

test('S34 T-Q-P45-N invisible characters are removed and counted', async () => {
  const b = await entered([{ name: 'Testa\u200B, Ana' }, { name: 'Testb, Bo\u2060' }]);
  expect(b.says(0, 'p45')).toBe(zh('qcP45', 2));
  b.act(0, { do: 'tidy' });
  expect(b.all[0]!.players.map((p) => p.name)).toEqual(['Testa, Ana', 'Testb, Bo']);
});

test('S34 T-Q-P45-B an ordinary space stays', async () => {
  const b = await entered([{ name: 'Testa, Ana Maria' }]);
  expect(b.ids(0)).not.toContain('p45');
  b.act(0, { do: 'tidy' });
  expect(b.all[0]!.players[0]!.name).toBe('Testa, Ana Maria');
});

test('S34 T-Q-P45-E a line break inside a name is removed and counted', async () => {
  const b = await entered([{ name: 'Testa,\nAna' }]);
  expect(b.says(0, 'p45')).toBe(zh('qcP45', 1));
});

test('S34 T-Q-P47-N names that are not complete', async () => {
  for (const name of ['Aa', 'V', 'Testov, -']) expect(await has([{ name }], 'p47')).toBe(true);
});

test('S34 T-Q-P47-B two different letters are a name, one Chinese character is not', async () => {
  expect(await has([{ name: 'Bo' }], 'p47')).toBe(false);
  expect(await has([{ name: '甲' }], 'p47')).toBe(true);
});

test('S34 T-Q-P47-E a two-character Chinese name is complete', async () => {
  expect(await has([{ name: '测甲' }], 'p47')).toBe(false);
});

test('S34 T-Q-P48-N a namesake mark moves to its own field and is still shown', async () => {
  const b = await entered([{ name: 'Testa, Ana (ZJ)' }, {}]);
  expect(b.says(0, 'p48')).toContain('(ZJ)');
  b.act(0, { do: 'mark', number: 1 });
  expect(b.all[0]!.players[0]).toMatchObject({ name: 'Testa, Ana', mark: 'ZJ' });
  b.publish(0);
  expect((b.sent(0) as unknown as { players: { name: string }[] }).players[0]!.name).toBe('Testa, Ana (ZJ)');
});

test('S34 T-Q-P48-B a star after a name is a mark', async () => {
  expect(await has([{ name: 'Testa, Ana*' }], 'p48')).toBe(true);
});

test('S34 T-Q-P48-E an apostrophe belongs to the name', async () => {
  expect(await has([{ name: "O'Testa, Ana" }], 'p48')).toBe(false);
});

test('S34 T-Q-P49-N a title as club and a group code without a word', async () => {
  const b = await entered([{ club: 'GM' }, { club: 'GM' }, { group: 'PC' }]);
  const said = b.find(0).filter((f) => f.id === 'p49').map((f) => sentence(zh, f, b.all[0]!));
  expect(said).toEqual([zh('qcP49Title', 2, 'GM'), zh('qcP49Code', 'PC')]);
  b.act(0, { do: 'clubToTitle', numbers: [1, 2] });
  expect(b.all[0]!.players[0]).toMatchObject({ title: 'GM', club: '' });
});

test('S34 T-Q-P49-B a described group code says nothing', async () => {
  const b = await entered([{ group: 'PC' }]);
  b.act(0, { do: 'groupNote', code: 'PC', text: '初学组' });
  expect(b.ids(0)).not.toContain('p49');
});

test('S34 T-Q-P49-E a club whose name only begins with a title is a club', async () => {
  expect(await has([{ club: 'GM Chess Academy' }], 'p49')).toBe(false);
});

const rated = (same: number, of: number, rating = 1200) => many(of, (i) => ({ rating: i < same ? rating : 1500 + i }));

test('S34 T-Q-P50-N most ratings alike do not look like ratings', async () => {
  const b = await entered(rated(9, 10));
  expect(b.says(0, 'p50')).toBe(zh('qcP50', 9, 1200));
});

test('S34 T-Q-P50-B eighty in a hundred shows, seventy nine does not', async () => {
  expect(await has(rated(80, 100), 'p50')).toBe(true);
  expect(await has(rated(79, 100), 'p50')).toBe(false);
});

test('S34 T-Q-P50-E nobody rated says nothing', async () => {
  expect(await has(many(10, () => ({ rating: 0 })), 'p50')).toBe(false);
});

test('S34 T-Q-P51-N a club name longer than the file holds', async () => {
  const b = await entered([{ club: 'A'.repeat(31) }]);
  expect(b.says(0, 'p51')).toContain('超过 30 字');
});

test('S34 T-Q-P51-B thirty characters fit', async () => {
  expect(await has([{ club: 'A'.repeat(30) }], 'p51')).toBe(false);
});

test('S34 T-Q-P51-E printing alone is not held up', async () => {
  const b = await entered([{ club: 'A'.repeat(31) }]);
  expect(b.one(0, 'p51')!.when).toEqual(['export']);
});

const vie = (codes: number, of = 40) => async () => {
  const b = await bench();
  b.make({ players: list(of), info: { federation: 'VIE', startDate: '2026-12-20' } });
  const all = structuredClone(b.all);
  all[0]!.players.forEach((p, i) => { p.federation = i < codes ? (i % 2 ? 'QNI' : 'HPH') : 'VIE'; });
  b.change('load', { all });
  return b;
};

test('S34 T-Q-23-N province codes in the federation column move to the region', async () => {
  const b = await vie(30)();
  expect(b.says(0, 'q45')).toContain('30 个');
  b.act(0, { do: 'region', numbers: b.one(0, 'q45')!.players, federation: 'VIE' });
  const players = b.all[0]!.players;
  expect(players.every((p) => p.federation === 'VIE')).toBe(true);
  expect(players.filter((p) => p.region === 'HPH' || p.region === 'QNI')).toHaveLength(30);
});

test('S34 T-Q-23-B one unknown code is asked about by itself and bars publication', async () => {
  const b = await vie(1)();
  expect(b.ids(0)).not.toContain('q45');
  expect(b.one(0, 'q45one')!.level).toBe('must');
  expect(b.publish(0).refused).toBe('quality');
});

test('S34 T-Q-23-E every code a federation says nothing', async () => {
  const b = await vie(0)();
  expect(b.ids(0).filter((id) => id.startsWith('q45'))).toEqual([]);
});

test('S34 T-Q-24-N two names on one line can be split, without ratings', async () => {
  const b = await entered([{ name: 'Testa + Testb' }]);
  expect(b.ids(0).filter((id) => id === 'q46')).toHaveLength(2);
  expect(b.publish(0).refused).toBe('quality');
  b.act(0, { do: 'split', number: 1 });
  expect(b.all[0]!.players.map((p) => [p.name, p.rating])).toEqual([['Testa', null], ['Testb', null]]);
});

test('S34 T-Q-24-B a pairs event keeps the two on one line and says so in the data', async () => {
  const b = await entered([{ name: 'Testa + Testb' }]);
  b.act(0, { do: 'pairs', on: true });
  expect(b.ids(0)).not.toContain('q46');
  b.publish(0);
  const data = b.online<{ tournament: { entrantType: string } }>(0, { op: 'data', number: b.all[0]!.office!.online!.number });
  expect(data.tournament.entrantType).toBe('pair');
});

test('S34 T-Q-24-E a hyphenated surname is one person', async () => {
  expect(await has([{ name: 'Testa-Testb, Ana' }], 'q46')).toBe(false);
});

test('S34 T-Q-15 the order picked in the window is the order read', async () => {
  for (const [dayFirst, born] of [[true, '2014-02-01'], [false, '2014-01-02']] as const) {
    const b = await entered([{ name: 'Testa Ana' }]);
    b.change('organize', { call: { call: 'import', index: 0, bytes: Array.from(new TextEncoder().encode('name,birth\nTestb Bo,01/02/2014\n')), options: { fill: false, year: 2026, choices: {}, dayFirst } } });
    expect(b.all[0]!.players.find((p) => p.name === 'Testb Bo')?.birth).toBe(born);
  }
});
