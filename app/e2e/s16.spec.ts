// S16: other formats in the window. Players are invented.
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { zh } from '../src/locales/formats/zh';
import { event, open } from './event';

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
  await page.getByRole('checkbox', { name: /每轮两盘/ }).click();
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
