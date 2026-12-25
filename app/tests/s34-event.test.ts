// S34 4.1, the event and its schedule: P01 to P09.
import { expect, test } from 'bun:test';
import { bench, list } from './s34';

const day = { startDate: '2026-12-20', endDate: '2026-12-28' };
const names = ['Player', 'Other'] as const;
const roster = (same: number, of = 100) => `${list(same, 1, names[0])}\n${list(of - same, 1, names[1])}`;

/** Event A online, and a new event B on `start` sharing `same` of its 100 players. */
async function twice(same: number, start = day.startDate) {
  const b = await bench();
  b.make({ name: 'Autumn Open 2026', players: list(100), info: day });
  expect(b.publish(0).ok).toBe(true);
  b.make({ name: 'Winter Cup 2026', players: roster(same), info: { startDate: start, endDate: '2026-12-28' } });
  return b;
}

test('T-Q-P01-N: publishing the same list on the same date again is stopped', async () => {
  const b = await twice(90);
  expect(b.says(1, 'p01')).toBe('你 2026-12-24 发布过一场开始日期相同、名单 90% 相同的赛事《Autumn Open 2026》。这多半是同一场，再发一次会出现两个页面。');
  expect(b.one(1, 'p01')!.level).toBe('must');
  expect(b.publish(1).refused).toBe('quality');
  expect(b.owned()).toBe(1);
});

test('T-Q-P01-B: 79 of 100 is another event, 80 is the same one', async () => {
  expect((await twice(79)).ids(1)).not.toContain('p01');
  expect((await twice(80)).ids(1)).toContain('p01');
});

test('T-Q-P01-E: the same list a day later is not stopped', async () => {
  const b = await twice(100, '2026-12-21');
  expect(b.ids(1)).not.toContain('p01');
  expect(b.publish(1).ok).toBe(true);
});

async function titled(title: string) {
  const b = await bench();
  b.make({ name: 'Winter Open 2026' });
  expect(b.publish(0).ok).toBe(true);
  b.make({ name: title, players: list(8, 1, 'Other') });
  return b.publish(1);
}

test('T-Q-P02-N: the same title in another case and spacing is refused', async () => {
  expect((await titled(' winter  open 2026 ')).refused).toBe('sameTitle');
});

test('T-Q-P02-B: a mark at the end does not make another title', async () => {
  expect((await titled('Winter Open 2026!')).refused).toBe('sameTitle');
});

test('T-Q-P02-E: another year is another title', async () => {
  expect((await titled('Winter Open 2027')).ok).toBe(true);
});

async function occasion() {
  const b = await bench();
  for (const n of [0, 1]) {
    b.make({ name: 'City Youth 2026' });
    b.change('shelf', { call: { group: { index: n, group: 'City Youth' } } });
  }
  return b;
}

test('T-Q-P03-N: two groups with no names are asked for theirs', async () => {
  const b = await occasion();
  expect(b.says(0, 'p03')).toBe('A 组、B 组 没有组名。几个组标题相同，观众分不清。');
  // A "must": the panel keeps its publish button closed.
  expect(b.one(0, 'p03')!.level).toBe('must');
  expect(b.one(0, 'p03')!.when).toContain('publish');
  b.change('quality_sections', { index: 0, names: ['A 组', 'B 组'] });
  expect(b.ids(0)).not.toContain('p03');
  expect(b.publish(0).ok).toBe(true);
  expect(b.sent(0).info.title).toBe('City Youth 2026 A 组');
});

test('T-Q-P03-B: one group alone without a name is no confusion', async () => {
  const b = await occasion();
  b.change('quality_sections', { index: 0, names: ['A 组'] });
  expect(b.ids(0)).not.toContain('p03');
  expect(b.ids(1)).not.toContain('p03');
});

test('T-Q-P03-E: groups already named are left alone', async () => {
  const b = await occasion();
  b.change('quality_sections', { index: 0, names: ['A 组', 'B 组'] });
  expect([...b.ids(0), ...b.ids(1)]).not.toContain('p03');
});

async function dated(startDate: string, endDate: string) {
  const b = await bench();
  b.make({ info: { startDate, endDate } });
  return b;
}

test('T-Q-P04-N: an end before the start must be put right', async () => {
  const b = await dated('2026-12-27', '2026-12-24');
  expect(b.says(0, 'p04')).toBe('结束日期早于开始日期。');
  expect(b.one(0, 'p04')!.when).toContain('entry');
  expect(b.publish(0).refused).toBe('quality');
});

test('T-Q-P04-B: a one day event is in order', async () => {
  expect((await dated('2026-12-24', '2026-12-24')).ids(0)).not.toContain('p04');
});

test('T-Q-P04-E: an ordinary span is in order', async () => {
  expect((await dated('2026-12-20', '2026-12-24')).ids(0)).not.toContain('p04');
});

test('T-Q-P05-N: a span of over a year is asked about, and can be waved through', async () => {
  const b = await dated('2026-09-18', '2027-12-12');
  expect(b.says(0, 'p05')).toBe('赛期有 451 天，请确认年份没有打错。');
  b.ignore(0, 'p05');
  expect(b.ids(0)).not.toContain('p05');
});

test('T-Q-P05-B: 31 days and a start a year old are the first to be asked about', async () => {
  expect((await dated('2026-12-01', '2026-12-30')).ids(0)).not.toContain('p05');
  expect((await dated('2026-12-01', '2026-12-31')).ids(0)).toContain('p05');
  expect((await dated('2025-12-24', '2025-12-24')).ids(0)).toContain('p05');
  expect((await dated('2025-12-25', '2025-12-25')).ids(0)).not.toContain('p05');
});

test('T-Q-P05-E: nine days this month say nothing', async () => {
  expect((await dated('2026-12-20', '2026-12-28')).ids(0)).not.toContain('p05');
});

async function scheduled(roundDates: string) {
  const b = await bench();
  b.make({ rounds: 3, info: { startDate: '2026-12-12', endDate: '2026-12-14', roundDates } });
  return b;
}

test('T-Q-P06-N: a round outside the dates of the event must be put right', async () => {
  const b = await scheduled('2026-12-12,2027-01-06,2026-12-14');
  expect(b.says(0, 'p06')).toBe('第 2 轮安排在 2027-01-06，不在赛期 2026-12-12–2026-12-14 内。');
  expect(b.publish(0).refused).toBe('quality');
});

test('T-Q-P06-B: a round on the last day is inside', async () => {
  expect((await scheduled('2026-12-12,2026-12-13,2026-12-14')).ids(0)).not.toContain('p06');
});

test('T-Q-P06-E: rounds within the dates say nothing', async () => {
  expect((await scheduled('2026-12-12 10:00,2026-12-12 15:00,2026-12-13 10:00')).ids(0)).not.toContain('p06');
});

const LAST_YEAR = '2025-12-20 10:00,2025-12-21 10:00';

/** Last year's event, copied: the dates are left out until a start is given. */
async function copied() {
  const b = await bench();
  b.make({ name: 'Year End 2025', rounds: 2, info: { startDate: '2025-12-20', endDate: '2025-12-21', roundDates: LAST_YEAR } });
  b.change('organize', { call: { call: 'copy', index: 0, name: 'Year End 2026', players: false, results: false } });
  b.set(1, { startDate: '2026-12-19' });
  return b;
}

test('T-Q-P07-N: a new start date moves the schedule of the copy', async () => {
  const b = await copied();
  expect(b.all[1].info.roundDates).toBe('2026-12-19 10:00,2026-12-20 10:00');
  expect(b.says(1, 'p07')).toBe('日程是按 2025-12-20 排的，已按新开始日期整体平移 364 天。');
  b.act(1, { do: 'unshift' });
  expect(b.all[1].info.roundDates).toBe(LAST_YEAR);
  expect(b.ids(1)).not.toContain('p07');
});

test('T-Q-P07-B: going back to the old start date leaves the schedule as it was', async () => {
  const b = await copied();
  b.set(1, { startDate: '2025-12-20' });
  expect(b.ids(1)).not.toContain('p07');
  expect(b.all[1].info.roundDates).toBe(LAST_YEAR);
});

test('T-Q-P07-E: an event that was not copied is never shifted', async () => {
  const b = await dated('2026-12-20', '2026-12-28');
  b.set(0, { roundDates: '2026-12-20 10:00', startDate: '2026-12-21' });
  expect(b.ids(0)).not.toContain('p07');
  expect(b.all[0].info.roundDates).toBe('2026-12-20 10:00');
});

const times = (n: number) => Array.from({ length: n }, (_, i) => `2026-12-${20 + i} 10:00`).join(',');
async function timed(roundDates: string) {
  const b = await bench();
  b.make({ info: { startDate: '2026-12-20', endDate: '2026-12-28', roundDates } });
  return b;
}

test('T-Q-P08-N: rounds without a time are listed', async () => {
  const b = await timed(times(1));
  expect(b.says(0, 'p08')).toBe('第 2、3、4、5、6、7、8、9 轮没有时间，选手不知道几点到。');
});

test('T-Q-P08-B: only the last round missing lists only that one', async () => {
  expect((await timed(times(8))).says(0, 'p08')).toBe('第 9 轮没有时间，选手不知道几点到。');
});

test('T-Q-P08-E: every round timed, or said to be open, says nothing', async () => {
  expect((await timed(`${times(8)},2026-12-28 待定`)).ids(0)).not.toContain('p08');
});

async function played(rounds: number) {
  const b = await bench();
  b.make({ players: list(16) });
  for (let n = 0; n < rounds; n++) b.round(0);
  return b;
}

test('T-Q-P09-N: a tenth round of nine asks for the plan to change, then pairs', async () => {
  const b = await played(9);
  expect(b.says(0, 'p09')).toBe('计划 9 轮，现在要排第 10 轮。要把总轮数改成 10 吗？');
  b.act(0, { do: 'extraRound' });
  expect(b.all[0].roundsPlanned).toBe(10);
  expect(b.ids(0)).not.toContain('p09');
  b.change('pair', { index: 0 });
  expect(b.all[0].rounds).toHaveLength(10);
});

test('T-Q-P09-B: with round 9 still to pair nothing is asked', async () => {
  expect((await played(8)).ids(0)).not.toContain('p09');
});

test('T-Q-P09-E: without the yes the plan stays at nine', async () => {
  const b = await played(9);
  expect(b.one(0, 'p09')!.level).toBe('must');
  expect(b.all[0].roundsPlanned).toBe(9);
  expect(b.all[0].rounds).toHaveLength(9);
});
