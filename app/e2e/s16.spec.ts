// S16: other formats in the window. Players are invented.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { zh } from '../src/locales/formats/zh';
import { loadCore } from '../src/lib/core';
import { event, open } from './event';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));

const kept = (page: Page) => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[])[0]);
const settings = async (page: Page) => {
  await page.getByRole('tab', { name: '设置' }).click();
};

test('S16 T-C-162 T-F17: cycles, the swap and the draw of lots are set before round 1', async ({ page }) => {
  await open(page, await event(0, 6, 5, undefined, 'roundRobin'));
  await settings(page);
  await page.getByLabel('循环次数').fill('2');
  await page.getByRole('button', { name: '保存' }).click();
  await expect.poll(async () => (await kept(page)).cycles).toBe(2);
  await expect(page.getByText('第一循环的第 4 轮与第 5 轮已交换。')).toBeVisible();
  const swap = page.getByRole('checkbox', { name: /第一循环交换最后两轮/ });
  await swap.click();
  await expect.poll(async () => (await kept(page)).swapLast ?? false).toBe(false);
  await expect(page.getByText(/已交换。/)).toHaveCount(0);

  await page.getByRole('button', { name: '抽签', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('抽到的号 Player 1', { exact: true }).fill('2');
  await dialog.getByRole('button', { name: '按所填号码' }).click();
  await expect(page.getByText('抽到的号必须从 1 起每人一个，不能重复。')).toBeVisible();
  await dialog.getByLabel('抽到的号 Player 2', { exact: true }).fill('1');
  await dialog.getByRole('button', { name: '按所填号码' }).click();
  await expect.poll(async () => (await kept(page)).players[0].name).toBe('Player 2');

  await page.getByRole('button', { name: '抽签', exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: '随机抽签' }).click();
  await expect(page.getByText(/随机抽签种子 \d+。/)).toBeVisible();
});

test('S16 T06: a double Swiss shows both games with colours swapped', async ({ page }) => {
  await open(page, await event(0, 4, 3));
  await settings(page);
  await page.getByRole('combobox', { name: '赛制' }).selectOption('doubleSwiss');
  await expect.poll(async () => (await kept(page)).twoGames ?? false).toBe(true);
  await expect(page.getByText('这里的轮数按盘计：每场占两轮。')).toBeVisible();
  await page.getByRole('tab', { name: '对阵' }).click();
  await page.keyboard.press('F6');
  const go = page.getByRole('button', { name: /^(直接编排|继续编排|编排 \(Enter\))$/ });
  await expect.poll(async () => (await go.count()) || (await kept(page)).rounds.length).toBeTruthy();
  while (await go.count()) await go.first().click();
  await expect.poll(async () => (await kept(page)).rounds.length).toBe(2);
  const [first, second] = (await kept(page)).rounds;
  expect(second!.boards.map((b) => [b.black, b.white])).toEqual(first!.boards.map((b) => [b.white, b.black]));
  await expect(page.getByText('第 1 场第 2 盘')).toBeVisible();
  await page.getByRole('tab', { name: '排名' }).click();
  await expect(page.getByText(zh.dsMatchRank.replace('{n}', ''))).toBeVisible();
});

/** Presses F6 and answers whatever it asks until `rounds` rounds are paired. */
async function pair(page: Page, rounds: number) {
  await page.keyboard.press('F6');
  const go = page.getByRole('button', { name: /^(直接编排|继续编排|编排 \(Enter\))$/ });
  await expect.poll(async () => (await go.count()) || (await kept(page)).rounds.length >= rounds).toBeTruthy();
  while (await go.count()) await go.first().click();
  await expect.poll(async () => (await kept(page)).rounds.length).toBe(rounds);
}

test('S16 S16-N01 T07: groups and a knockout are a format, greyed after round 1', async ({ page }) => {
  await open(page, await event(0, 8, 3));
  await settings(page);
  const format = page.getByRole('combobox', { name: '赛制' });
  await format.selectOption({ label: '小组赛 + 淘汰赛' });
  await expect(page.getByText(zh.fmGroupsAbout)).toBeVisible();
  for (const [value, about] of [['swiss', zh.fmSwissAbout], ['doubleSwiss', zh.fmDoubleAbout], ['roundRobin', zh.fmRobinAbout], ['knockout', zh.fmKnockoutAbout]] as const) {
    await format.selectOption(value);
    await expect(page.getByText(about)).toBeVisible();
  }
  // Undo takes the format back, on the screen too, and redo brings it again.
  await format.selectOption('groups');
  await expect.poll(async () => !!(await kept(page)).knockout).toBe(true);
  await page.getByRole('button', { name: '撤销', exact: true }).click();
  await expect(format).toHaveValue('knockout');
  await page.getByRole('button', { name: '重做', exact: true }).click();
  await expect(format).toHaveValue('groups');
  // More groups than the players can fill is refused when pairing.
  await page.getByLabel('组数').fill('8');
  await expect.poll(async () => (await kept(page)).knockout?.groups).toBe(8);
  await page.getByRole('tab', { name: '对阵' }).click();
  await page.keyboard.press('F6');
  await expect(page.getByText(zh.badGroups)).toBeVisible();
  await page.keyboard.press('Escape');
  await settings(page);
  await page.getByLabel('组数').fill('2');
  await page.getByLabel('每组出线人数').fill('2');
  await expect.poll(async () => (await kept(page)).knockout?.groups).toBe(2);
  await page.getByRole('tab', { name: '对阵' }).click();
  await pair(page, 1);
  await settings(page);
  await expect(format).toBeDisabled();
});

test('S16 T-C-161: a level group says which places and takes them by hand', async ({ page }) => {
  const made = await event(0, 8, 3);
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: made.saved() });
  send('set_knockout', { index: 0, groups: 2, qualifiers: 2, games: 2 });
  for (let r = 0; r < 3; r++) {
    // Group A: the first wins all, the next two draw and both beat the last.
    send('pair', { index: 0 }).at(0)!.rounds[r]!.boards.forEach(({ white, black }, board) => {
      const level = [4, 5].includes(white) && [4, 5].includes(black);
      const lower = white === 8 ? false : black === 8 || white < black;
      send('set_result', { index: 0, round: r, board, result: level ? 'draw' : lower ? 'whiteWins' : 'blackWins' });
    });
  }
  await open(page, { ...made, saved: () => send<object[]>('save') });
  await expect(page.getByText('A 组第 2、3 名并列，请先用加赛或抽签决定')).toBeVisible();
  await page.keyboard.press('F6');
  await page.getByRole('alertdialog').getByRole('button', { name: /编排/ }).click();
  await expect(page.getByText(zh.groupTie)).toBeVisible();
  await page.getByRole('button', { name: '保存名次' }).click();
  await expect(page.getByRole('alert')).toHaveCount(0);
  await pair(page, 4);
  await expect(page.getByRole('list', { name: '第 1 阶段' })).toBeVisible();
  await page.getByRole('button', { name: '撤销', exact: true }).click();
  await expect.poll(async () => (await kept(page)).knockout!.stages.length).toBe(0);
  await page.getByRole('button', { name: '重做', exact: true }).click();
  await expect.poll(async () => (await kept(page)).knockout!.stages.length).toBe(1);
  await page.getByRole('button', { name: '历史与恢复' }).click();
  const history = page.getByRole('dialog');
  await expect(history).toBeVisible();
  await expect(history.getByText(/编排第 4 轮/).first()).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('tab', { name: '排名' }).click();
  await expect(page.getByRole('tab', { name: '小组 B' })).toBeVisible();
  await page.getByRole('tab', { name: '淘汰赛' }).click();
  await expect(page.getByRole('list', { name: '第 1 阶段' })).toBeVisible();
});

test('S16 S16-N01: a new event can be made with groups and a knockout', async ({ page }) => {
  await open(page, await event(0, 4, 3));
  await page.getByRole('button', { name: /新建/ }).first().click();
  await page.getByRole('combobox', { name: '赛制' }).selectOption('groups');
  await expect(page.getByText(zh.fmGroupsAbout)).toBeVisible();
  await page.getByLabel('组数').fill('3');
  await page.getByRole('button', { name: '创建', exact: true }).click();
  await expect.poll(async () => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[]).at(-1)!.knockout?.groups)).toBe(3);
});

test('S16 T-C-161: a wider tie lists every level place', async ({ page }) => {
  const made = await event(0, 8, 3);
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: made.saved() });
  send('set_knockout', { index: 0, groups: 2, qualifiers: 2, games: 2 });
  for (let r = 0; r < 3; r++) {
    send('pair', { index: 0 }).at(0)!.rounds[r]!.boards.forEach((_, board) => send('set_result', { index: 0, round: r, board, result: 'draw' }));
  }
  await open(page, { ...made, saved: () => send<object[]>('save') });
  await expect(page.getByText(zh.koTies.replace('{n}', 'A').replace('{m}', '1、2、3、4'))).toBeVisible();
});
