// S15: team events in the window. Teams and players are invented.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { GameResult, Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';
import { zh } from '../src/locales/team/zh';
import { entry, f7, focused, open } from './event';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));
const TEAMS = ['汕头一队', '潮州队', '广州二队', '汕头二队'];
const PEOPLE = ['张三', '李四', '王五', '赵六', '钱七'];
const name = (team: number, place: number) => `${PEOPLE[place]}${team + 1}`;

/** A team Swiss with this many members a team. */
async function teams(count: number, members: number[], paired = 0) {
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(call: string, args: object = {}) => core<T>({ [call]: args });
  send('load', { all: [] });
  send('create', { name: '团体赛', system: 'swiss', rounds: 3 });
  const change = (c: object) => send('team_change', { index: 0, change: c });
  change({ enable: { boards: 4 } });
  for (let t = 0; t < count; t++) {
    change({ add_team: { name: TEAMS[t], players: Array.from({ length: members[t] ?? members[0] }, (_, i) => ({ name: name(t, i), rating: 2400 - t * 50 - i * 10 })) } });
  }
  for (let r = 0; r < paired; r++) send('pair', { index: 0 });
  return {
    change, send,
    set: (round: number, board: number, result: GameResult) => send('set_result', { index: 0, round: round - 1, board: board - 1, result }),
    saved: () => send<object[]>('save'),
  };
}

const kept = (page: Page) => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[])[0]);
const board = (page: Page, team: string, n: number) => page.getByRole('combobox', { name: `${team} 第 ${n} 台` });
const alert = (page: Page, text: string) => page.getByRole('alert').filter({ hasText: text });

test('S15 S15-E01: a team of three is warned about and forfeits board 4', async ({ page }) => {
  await open(page, await teams(2, [5, 3]));
  await expect(page.getByText('潮州队只有 3 人，第 4 台将判弃权。')).toBeVisible();
  await page.keyboard.press('F6');
  const go = page.getByRole('button', { name: /^(直接编排|继续编排)$/ });
  await expect.poll(async () => (await go.count()) || (await kept(page)).rounds.length).toBeTruthy();
  while (await go.count()) await go.first().click();
  await expect.poll(async () => (await kept(page)).rounds.length).toBe(1);
  await expect(page.getByRole('cell', { name: '弃权胜' })).toBeVisible();
});

test('S15 S15-E02: a lineup out of team order is not saved', async ({ page }) => {
  await open(page, await teams(2, [4]));
  await board(page, '汕头一队', 1).selectOption({ label: '王五1' });
  await expect(alert(page, '王五1排在李四1后面，不能坐第 1 台。')).toBeVisible();
  expect((await kept(page)).teams!.teams.length).toBe(2);
  await expect(board(page, '汕头一队', 1).locator('option:checked')).toHaveText('张三1');
});

test('S15 S15-E03: a board with a result does not change hands', async ({ page }) => {
  const made = await teams(2, [5], 1);
  made.set(1, 2, 'draw');
  await open(page, made);
  const before = await board(page, '汕头一队', 2).inputValue();
  await board(page, '汕头一队', 2).selectOption({ label: '钱七1' });
  await expect(alert(page, '第 2 台已有成绩，先清除成绩再换人')).toBeVisible();
  await expect(board(page, '汕头一队', 2)).toHaveValue(before);
});

test('S15 S15-B01: four members fill the boards and nothing is missing', async ({ page }) => {
  await open(page, await teams(2, [4]));
  await expect(page.getByText(/只有 \d 人/)).toHaveCount(0);
  for (let n = 1; n <= 4; n++) await expect(board(page, '汕头一队', n)).not.toHaveValue('');
});

test('S15 T03: the order message names both players', async ({ page }) => {
  await open(page, await teams(2, [5]));
  await board(page, '潮州队', 1).selectOption({ label: '李四2' });
  await expect(alert(page, '李四2排在张三2后面')).toBeVisible();
});

test('S15 T08: after the last board of a match the cursor is on the next match', async ({ page }) => {
  await open(page, await teams(4, [4], 1));
  await f7(page);
  for (let n = 1; n <= 4; n++) await page.keyboard.press('1');
  await expect(focused(page)).toHaveText('5');
  await expect(entry(page)).toBeVisible();
});

test('S15 T-F15: changing board 2 keeps exactly what was handed in', async ({ page }) => {
  await open(page, await teams(2, [6]));
  await board(page, '汕头一队', 4).selectOption({ label: '钱七1' });
  await expect(board(page, '汕头一队', 4).locator('option:checked')).toHaveText('钱七1');
  await board(page, '汕头一队', 3).selectOption({ label: '赵六1' });
  await expect(board(page, '汕头一队', 3).locator('option:checked')).toHaveText('赵六1');
  await board(page, '汕头一队', 2).selectOption({ label: '王五1' });
  await expect(board(page, '汕头一队', 2).locator('option:checked')).toHaveText('王五1');
  for (const [n, who] of ['张三1', '王五1', '赵六1', '钱七1'].entries()) {
    await expect(board(page, '汕头一队', n + 1).locator('option:checked')).toHaveText(who);
  }
});

test('S15 T-C-87: a substitute after pairing shows at once', async ({ page }) => {
  await open(page, await teams(2, [5], 1));
  await board(page, '汕头一队', 4).selectOption({ label: '钱七1' });
  await expect(board(page, '汕头一队', 4).locator('option:checked')).toHaveText('钱七1');
});

test('S15 T-C-89: one choice records a match that was not played', async ({ page }) => {
  await open(page, await teams(2, [6], 1));
  await page.getByRole('combobox', { name: '整队弃权' }).selectOption('both');
  await expect(page.getByText('汕头一队 0 : 0 潮州队')).toBeVisible();
});

test('S15 T-F16: a signed score that the boards do not give is marked', async ({ page }) => {
  const made = await teams(2, [4], 1);
  made.change({ forfeit: { round: 1, table: 1, absent: 'black' } });
  made.change({ declare: { round: 1, table: 1, score: [6, 2] } });
  await open(page, made);
  await expect(alert(page, '台分合计 4 : 0 与签字比分 3 : 1 不一致。')).toBeVisible();
});

test('S15 team list: an empty event, the hints and removing a team', async ({ page }) => {
  await open(page, await teams(0, [4]));
  await page.getByRole('tab', { name: '棋手' }).click();
  await expect(page.getByText('还没有队伍。')).toBeVisible();
  await page.getByRole('textbox', { name: '队名' }).fill('汕头一队');
  await page.getByRole('button', { name: '添加队伍' }).click();
  await expect(page.getByText('队员不足 4 人').first()).toBeVisible();
  await expect(page.getByText('Alt+↑↓ 调整台序；首轮编排后顺序锁定，只能在末尾加替补。')).toBeVisible();
  await page.getByText('团体赛设置').click();
  await expect(page.getByText('编排按队分进行。')).toBeVisible();
  await page.getByRole('button', { name: '删除队伍' }).click();
  await expect(page.getByText('删除“汕头一队”和全部队员？')).toBeVisible();
});

test('S15: the refusals of the team rules have words', async () => {
  const one = await teams(1, [5]);
  expect(() => one.send('pair', { index: 0 })).toThrow('tooFewTeams');
  const made = await teams(2, [5]);
  expect(() => made.change({ lineup: { round: 1, team: 1, boards: [2, 1] } })).toThrow('lineupOrder');
  expect(() => made.change({ lineup: { round: 1, team: 1, boards: [6] } })).toThrow('lineupPlayer');
  made.send('pair', { index: 0 });
  expect(() => made.change({ move_member: { team: 1, from: 0, to: 1 } })).toThrow('orderLocked');
  expect(() => made.send('swap_colors', { index: 0, round: 0, board: 0 })).toThrow('teamEvent');
  expect([zh.tooFewTeams, zh.lineupOrder, zh.lineupPlayer, zh.orderLocked, zh.teamEvent]).toEqual(
    ['至少需要两支队伍。', '出场顺序不符合队内台序，不能保存。', '出场名单里有人不在本队、缺席或重复。', '首轮编排后台序已锁定。', '团体赛请通过出场名单调整。']);
});
