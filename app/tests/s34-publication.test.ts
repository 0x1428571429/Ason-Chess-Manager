// S34 4.1, the title and the publication: P10 to P18.
import { expect, test } from 'bun:test';
import { bench, list } from './s34';

async function called(name: string) {
  const b = await bench();
  b.make({ name });
  return b;
}

test('T-Q-P10-N: a telephone number is taken out of the title', async () => {
  const b = await called('汕头公开赛 电话 13800138000');
  expect(b.says(0, 'p10')).toBe('标题里有电话，会出现在所有排名和名单页上。');
  b.act(0, { do: 'moveContacts' });
  expect(b.all[0].name).toBe('汕头公开赛');
  expect(b.ids(0)).not.toContain('p10');
  b.set(0, { startDate: '2026-12-20' });
  b.change('rename_tournament', { index: 0, name: '汕头公开赛 2026' });
  b.publish(0);
  expect(b.sent(0).info.notice).toBe('电话 13800138000');
});

test('T-Q-P10-B: a year is no telephone number', async () => {
  expect((await called('2026 汕头公开赛')).ids(0)).not.toContain('p10');
});

test('T-Q-P10-E: a plain title says nothing', async () => {
  expect((await called('汕头公开赛')).ids(0)).not.toContain('p10');
});

test('T-Q-P11-N: symbols around the title are taken off', async () => {
  const b = await called('♟♟DCCC Open♙♙');
  expect(b.says(0, 'p11')).toBe('标题首尾有符号 ♟♟、♙♙，搜索和下游软件会把它当成名字的一部分。');
  b.act(0, { do: 'stripTitle' });
  expect(b.all[0].name).toBe('DCCC Open');
});

test('T-Q-P11-B: repeated marks at an end count, one mark and a symbol inside do not', async () => {
  expect((await called('A♟B Open')).ids(0)).not.toContain('p11');
  expect((await called('DCCC Open!!!')).ids(0)).toContain('p11');
  expect((await called('DCCC Open!')).ids(0)).not.toContain('p11');
});

test('T-Q-P11-E: a plain title says nothing', async () => {
  expect((await called('DCCC Open')).ids(0)).not.toContain('p11');
});

test('T-Q-P12-N: a first publication needs a year in the title', async () => {
  const b = await called('俱乐部快棋赛');
  expect(b.says(0, 'p12')).toBe('标题里没有年份，明年同名的比赛会撞名。');
  expect(b.one(0, 'p12')!.level).toBe('must');
  expect(b.publish(0).refused).toBe('needsYear');
});

test('T-Q-P12-B: an edition number serves as well as a year', async () => {
  const b = await called('第 5 届俱乐部快棋赛');
  expect(b.ids(0)).not.toContain('p12');
  expect(b.publish(0).ok).toBe(true);
});

test('T-Q-P12-E: an update of what is already online is not asked for a year', async () => {
  const b = await called('俱乐部快棋赛 2026');
  expect(b.publish(0).ok).toBe(true);
  b.change('rename_tournament', { index: 0, name: '俱乐部快棋赛' });
  expect(b.ids(0)).not.toContain('p12');
  expect(b.publish(0).ok).toBe(true);
});

async function hosted(organizer: string, arbiter: string) {
  const b = await bench();
  b.make({ info: { organizer, arbiter } });
  return b;
}

test('T-Q-P13-N: a missing organizer is asked about and is not published', async () => {
  const b = await hosted('', 'Ada Arbiter');
  expect(b.says(0, 'p13')).toBe('没有填主办方 / 主裁判，公开页这一行会空着。');
  expect(b.publish(0).ok).toBe(true);
  expect('organizer' in b.sent(0).info).toBe(false);
});

test('T-Q-P13-B: spaces are not an organizer', async () => {
  expect((await hosted('   ', 'Ada Arbiter')).ids(0)).toContain('p13');
});

test('T-Q-P13-E: both filled in says nothing', async () => {
  expect((await hosted('Sample Club', 'Ada Arbiter')).ids(0)).not.toContain('p13');
});

test('T-Q-P14-N: another scoring is said, and sent with the event', async () => {
  const b = await called('Sample Open 2026');
  b.change('set_ranking', { index: 0, scoring: { win: 6, draw: 2, loss: 0 }, ranking: b.all[0].ranking });
  expect(b.says(0, 'p14')).toBe('这场按 3-1-0 计分，排名页会注明。');
  expect(b.publish(0).ok).toBe(true);
  expect((b.sent(0).info as { scoring?: number[] }).scoring).toEqual([3, 1, 0]);
});

test('T-Q-P14-B: the usual scoring says nothing', async () => {
  const b = await called('Sample Open 2026');
  expect(b.ids(0)).not.toContain('p14');
  expect(b.publish(0).ok).toBe(true);
  expect('scoring' in b.sent(0).info).toBe(false);
});

async function rated(ratedFide: boolean | null, fideEvent = '') {
  const b = await called('Sample Open 2026');
  b.online(0, { op: 'event', fideEvent, ratedFide, ratedNational: null });
  return b;
}

test('T-Q-P15-N: rated by FIDE with no event number is asked about', async () => {
  const b = await rated(true);
  expect(b.says(0, 'p15')).toBe('还没填 FIDE 赛事号 / 没选是否计 FIDE 等级分，上报时会缺。');
});

test('T-Q-P15-B: not rated needs no number', async () => {
  expect((await rated(false)).ids(0)).not.toContain('p15');
});

test('T-Q-P15-E: chosen and numbered says nothing', async () => {
  expect((await rated(true, '123456')).ids(0)).not.toContain('p15');
});

async function finished(last?: number) {
  const b = await bench();
  b.make({ players: list(16) });
  for (let n = 0; n < 8; n++) b.round(0);
  b.round(0, last);
  return b;
}

test('T-Q-P16-N: with every round recorded the event is offered as finished', async () => {
  const b = await finished();
  expect(b.says(0, 'p16')).toBe('这场已经下完全部 9 轮，要标记为已结束吗？标记后公开页显示最终排名。');
  b.act(0, { do: 'finished' });
  expect(b.ids(0)).not.toContain('p16');
  expect(b.publish(0).ok).toBe(true);
  expect(b.sent(0).info.stage).toBe('finished');
});

test('T-Q-P16-B: one result short and nothing is offered', async () => {
  expect((await finished(7)).ids(0)).not.toContain('p16');
});

test('T-Q-P16-E: after "a play-off follows" it is not offered again', async () => {
  const b = await finished();
  b.act(0, { do: 'playoff' });
  expect(b.ids(0)).not.toContain('p16');
});

async function cancelled() {
  const b = await called('Sample Open 2026');
  expect(b.publish(0).ok).toBe(true);
  b.change('set_cancelled', { index: 0, cancelled: true });
  return b;
}

test('T-Q-P17-N: a cancelled event says what readers will see', async () => {
  const b = await cancelled();
  expect(b.says(0, 'p17')).toStartWith('赛事已设为取消，公开页会显示取消横幅');
  expect(b.publish(0).ok).toBe(true);
  expect(b.sent(0).info.stage).toBe('cancelled');
  expect(b.says(0, 'p17')).toBe('赛事已设为取消，公开页会显示取消横幅，并从“进行中”列表移除。');
});

test('T-Q-P17-B: going on again takes the cancellation back', async () => {
  const b = await cancelled();
  b.publish(0);
  b.change('set_cancelled', { index: 0, cancelled: false });
  b.change('pair', { index: 0 });
  b.publish(0);
  expect(b.sent(0).info.stage).toBe('inProgress');
  expect(b.ids(0)).not.toContain('p17');
});

test('T-Q-P17-E: publishing again while cancelled stays cancelled', async () => {
  const b = await cancelled();
  b.publish(0);
  b.publish(0);
  expect(b.sent(0).info.stage).toBe('cancelled');
});

/** Six rounds online. */
async function online() {
  const b = await bench();
  b.make({ players: list(16) });
  for (let n = 0; n < 6; n++) b.round(0);
  expect(b.publish(0).ok).toBe(true);
  return b;
}
const overturn = (b: Awaited<ReturnType<typeof online>>, boards: number[]) => boards.forEach((board) =>
  b.change('set_result', { index: 0, round: 5, board, result: b.all[0].rounds[5].boards[board].result === 'draw' ? 'whiteWins' : 'draw' }));

test('T-Q-P18-N: three results changed since publishing are counted', async () => {
  const b = await online();
  overturn(b, [0, 1, 2]);
  expect(b.says(0, 'p18')).toBe('公开页落后本地 3 处修改：第 6 轮 3 个成绩。');
});

test('T-Q-P18-B: nothing changed, nothing said', async () => {
  expect((await online()).ids(0)).not.toContain('p18');
});

test('T-Q-P18-E: changes made offline keep adding up', async () => {
  const b = await online();
  b.online(0, { op: 'network', online: false });
  overturn(b, [0, 1]);
  b.publish(0);
  overturn(b, [2]);
  expect(b.says(0, 'p18')).toBe('公开页落后本地 3 处修改：第 6 轮 3 个成绩。');
});
