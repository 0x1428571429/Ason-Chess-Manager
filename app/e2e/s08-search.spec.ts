// S08: the search box at the top of the players page.
import { expect, test } from '@playwright/test';
import { box, install, installMonth, list, options, pick, saved, start, window_ } from './s08';

test('S08 T05: choosing a match fills every field and the cursor goes to the club', async ({ page }) => {
  await start(page);
  await installMonth(page, '2026-12');
  await pick(page, 'f8600002');
  const club = page.getByRole('textbox', { name: /^俱乐部 / });
  await expect(club).toBeFocused();
  const [player] = (await saved(page)).players;
  expect(player).toMatchObject({ fideId: 8600002, federation: 'CHN', rating: 2400 });
  expect(player.name).not.toBe('');
  expect(player.birth).toMatch(/^\d{4}/);
  expect(player.sex).not.toBe('');
});

test('S08 T06: someone already entered cannot be added again', async ({ page }) => {
  await start(page);
  await install(page, list([{ id: 9100001, name: '张三', rating: 1500 }]), 1);
  await pick(page, '张三');
  await page.getByRole('textbox', { name: /^俱乐部 / }).press('Enter');
  await box(page).fill('张三');
  await expect(options(page).first()).toContainText('已报名');
  await box(page).press('Enter');
  await expect(page.getByText('张三已在名单第 1 行')).toBeVisible();
  expect((await saved(page)).players).toHaveLength(1);
});

test('S08 T-F9: five players are added from the keyboard alone', async ({ page }) => {
  await start(page);
  await installMonth(page, '2026-12');
  await box(page).focus();
  for (let n = 1; n <= 5; n++) {
    await page.keyboard.type(`f860000${n}`);
    await expect(options(page).first()).toBeVisible();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('textbox', { name: /^俱乐部 / })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(box(page)).toBeFocused();
  }
  expect((await saved(page)).players.map((p) => p.fideId).sort()).toEqual([8600001, 8600002, 8600003, 8600004, 8600005]);
});

test('S08-B02: with no list the search says so and offers both ways in', async ({ page }) => {
  await start(page);
  await box(page).fill('张');
  await expect(page.getByText('还没有等级分库。')).toBeVisible();
  await expect(page.getByRole('button', { name: '下载 FIDE 表' })).toBeVisible();
  await expect(page.getByText('导入国家表')).toBeVisible();
});

test('S08-B03: at most fifty matches, the highest rating first', async ({ page }) => {
  await start(page);
  await install(page, list(Array.from({ length: 120 }, (_, i) => ({ id: 9100001 + i, name: `Quell, No${i}`, rating: 1000 + i }))), 120);
  await box(page).fill('Quell');
  await expect(options(page)).toHaveCount(50);
  await expect(options(page).first()).toContainText('1119');
  await expect(options(page).last()).toContainText('1070');
});

test('S08-E03: a name on no list is added as typed', async ({ page }) => {
  await start(page);
  await installMonth(page, '2026-12');
  await box(page).fill('Qwxyz Abc');
  await expect(page.getByText('没找到。按 Enter 按原文添加为新棋手。')).toBeVisible();
  await box(page).press('Enter');
  await expect.poll(async () => (await saved(page)).players.map((p) => p.name)).toEqual(['Qwxyz Abc']);
});

test('S08-E04 T-C-74: a very similar player is asked about, and may be left out or added', async ({ page }) => {
  await start(page, [{ name: '张三', birth: '2012' }]);
  const paste = page.locator('.paste textarea');
  for (const [button, count] of [['是同一个人，不添加', 1], ['不是，继续添加', 2]] as const) {
    await paste.fill('name,birth\nZhang San,2012');
    await page.locator('.paste').getByRole('button', { name: '添加' }).click();
    await expect(page.getByText('名单里已有一位很像的选手：Zhang San（2012，#1）。')).toBeVisible();
    await page.getByRole('button', { name: button }).click();
    // The box empties once the answer has been acted on.
    await expect(paste).toHaveValue('');
    await expect.poll(async () => (await saved(page)).players.length).toBe(count);
  }
});

test('S08 T-C-74: the same question when the player comes from the list', async ({ page }) => {
  await start(page, [{ name: '张三', birth: '2012' }]);
  await install(page, list([{ id: 9100001, name: 'Zhang, San', rating: 1500, born: '2012' }]), 1);
  await pick(page, 'f9100001');
  await expect(window_(page, '可能重复')).toContainText('名单里已有一位很像的选手：');
  await page.getByRole('button', { name: '是同一个人，不添加' }).click();
  await expect(box(page)).toBeFocused();
  expect((await saved(page)).players).toHaveLength(1);
});

test('S08 T-C-75: a rapid event orders by the standard rating only when asked, and marks it', async ({ page }) => {
  await start(page);
  await installMonth(page, '2026-12');
  await page.getByRole('tab', { name: '设置' }).click();
  await page.getByLabel('等级分类型').selectOption('rapid');
  await page.getByRole('tab', { name: '棋手' }).click();
  await pick(page, 'f8600002');
  await page.getByRole('textbox', { name: /^俱乐部 / }).press('Enter');
  await expect(page.locator('.players .mark', { hasText: '标' })).toHaveCount(0);
  await page.getByRole('tab', { name: '设置' }).click();
  const fallback = page.getByLabel('没有快棋等级分时用标准棋等级分排序');
  await expect(fallback).not.toBeChecked();
  await fallback.click();
  await expect(fallback).toBeChecked();
  await expect(page.getByText('请在竞赛规程里写明这条规则')).toBeVisible();
  await expect(page.getByText(/等级分：FIDE 2026-12 版/)).toBeVisible();
  await page.getByRole('tab', { name: '棋手' }).click();
  await expect(page.locator('.players .mark', { hasText: '2400 标' })).toBeVisible();
  expect((await saved(page)).players[0].rating).toBeNull();
});
