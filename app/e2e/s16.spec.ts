// S16: other formats in the window. Players are invented.
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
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
