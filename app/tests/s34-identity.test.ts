// S34 4.2, who a player is and how strong: P25 to P30.
import { expect, test } from 'bun:test';
import { bench, entered, zh } from './s34';
import { sentence } from '../src/lib/quality';

const two = (a: Record<string, unknown>, b: Record<string, unknown>) => entered([{ name: 'First, One', ...a }, { name: 'Second, Two', ...b }]);

test('T-Q-P25-N: one FIDE ID on two rows must be put right', async () => {
  const b = await two({ fideId: 8600001 }, { fideId: 8600001 });
  expect(b.says(0, 'p25')).toBe('First, One 和第 2 行的 FIDE ID 相同。');
  expect(b.publish(0).refused).toBe('quality');
  b.act(0, { do: 'merge', keep: 1, drop: 2 });
  expect(b.all[0].players.map((p) => p.name)).toEqual(['First, One']);
});

test('T-Q-P25-B: two players without an ID are not one', async () => {
  expect((await two({ fideId: 0 }, { fideId: 0 })).ids(0)).not.toContain('p25');
});

test('T-Q-P25-E: different IDs say nothing', async () => {
  expect((await two({ fideId: 8600001 }, { fideId: 8600002 })).ids(0)).not.toContain('p25');
});

const twins = (a: Record<string, unknown>, b: Record<string, unknown>) => two({ name: '王伟', birth: '2014', ...a }, { name: '王伟', birth: '2014', ...b });

test('T-Q-P26-N: the same name and year is asked about once', async () => {
  const b = await twins({}, {});
  expect(b.says(0, 'p26')).toBe('王伟 和第 2 行同名、同出生年，是不是同一个人？');
  b.ignore(0, 'p26');
  expect(b.ids(0)).not.toContain('p26');
});

test('T-Q-P26-B: another year is another person', async () => {
  expect((await twins({}, { birth: '2015' })).ids(0)).not.toContain('p26');
});

test('T-Q-P26-E: different FIDE IDs are two people', async () => {
  expect((await twins({ fideId: 8600001 }, { fideId: 8600002 })).ids(0)).not.toContain('p26');
});

async function looked(player: Record<string, unknown>, rows: [number, string, number][] = [[8600002, 'Player02', 1800]]) {
  const b = await entered([player]);
  if (rows.length) b.lists(rows);
  return b;
}

test('T-Q-P27-N: an ID the list lacks may be a national one', async () => {
  const b = await looked({ name: 'Player01', fideId: 8699999 });
  expect(b.says(0, 'p27')).toBe('FIDE ID 8699999 在 2026-12 等级分表里找不到，可能填了国家 ID。');
  b.act(0, { do: 'nationalId', number: 1 });
  expect(b.all[0].players[0].fideId ?? null).toBeNull();
  expect(b.all[0].players[0].nationalId).toBe('8699999');
});

test('T-Q-P27-B: a nine digit ID that is listed says nothing', async () => {
  expect((await looked({ name: 'Player03', fideId: 651023075 }, [[651023075, 'Player03', 1500]])).ids(0)).not.toContain('p27');
});

test('T-Q-P27-E: with no list nothing is looked up', async () => {
  expect((await looked({ name: 'Player01', fideId: 8699999 }, [])).ids(0)).not.toContain('p27');
});

test('T-Q-P28-N: the list knows the ID under another name', async () => {
  const b = await looked({ name: 'Player01', fideId: 8600002 });
  expect(b.says(0, 'p28')).toBe('FIDE ID 8600002 在等级分表里是 Player02，不是 Player01。');
  b.act(0, { do: 'listed', number: 1, name: 'Player02' });
  expect(b.ids(0)).not.toContain('p28');
});

test('T-Q-P28-B: case and spaces do not make another name', async () => {
  expect((await looked({ name: 'player 02', fideId: 8600002 })).ids(0)).not.toContain('p28');
});

test('T-Q-P28-E: an ID that is not listed gets the other prompt only', async () => {
  const ids = (await looked({ name: 'Player01', fideId: 8600003 })).ids(0);
  expect(ids).toContain('p27');
  expect(ids).not.toContain('p28');
});

test('T-Q-P29-N: an impossible rating may not be saved', async () => {
  const b = await bench();
  const found = b.draft([{ name: 'First, One', rating: 35000 }]);
  expect(found.map((f) => [f.id, f.level])).toEqual([['p29', 'must']]);
  expect(sentence(zh, found[0], { players: [], rounds: [] } as never)).toBe('等级分 35000 不对，应为 0（无等级分）或 100–3500。');
});

test('T-Q-P29-B: 0, 100 and 3500 are ratings; 99 and 3501 are not', async () => {
  const b = await bench();
  const refused = (rating: number) => b.draft([{ name: 'First, One', rating }]).length > 0;
  expect([0, 100, 3500, 99, 3501].map(refused)).toEqual([false, false, false, true, true]);
});

test('T-Q-P29-E: a negative rating cannot be saved at all', async () => {
  const b = await entered([{ name: 'First, One' }]);
  expect(() => b.change('update_player', { index: 0, number: 1, player: { ...b.all[0].players[0], rating: -5 } })).toThrow();
});

const listed: [number, string, number][] = [1, 2, 3].map((n) => [8600000 + n, `Listed${n}`, 1800]);
async function rated(rating: number, rows = listed) {
  const b = await entered([1, 2, 3].map((n) => ({ name: `Listed${n}`, fideId: 8600000 + n, rating })));
  if (rows.length) b.lists(rows);
  return b;
}

test('T-Q-P30-N: ratings behind the list are counted', async () => {
  expect((await rated(1700)).says(0, 'p30')).toBe('3 人的等级分和 2026-12 等级分表不一样。初始排名会按旧分排。');
});

test('T-Q-P30-B: with no list nothing is compared', async () => {
  expect((await rated(1700, [])).ids(0)).not.toContain('p30');
});

test('T-Q-P30-E: ratings that match say nothing', async () => {
  expect((await rated(1800)).ids(0)).not.toContain('p30');
});
