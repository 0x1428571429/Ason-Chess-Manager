// S09: age groups, categories and category standings, on screen.
import { expect, test, type Page } from '@playwright/test';
import { at, openFx } from './fx';

const date = (page: Page) => page.getByLabel('年龄参考日期');

async function settings(page: Page, what = at(3)) {
  await openFx(page, what);
  await page.getByRole('tab', { name: '设置' }).click();
  return page.locator('#categories');
}

async function reference(page: Page, value: string) {
  await date(page).fill(value);
  await date(page).blur();
  await expect(date(page)).toHaveValue(value);
}

test('S09-N01 an event with no categories says so and offers the age groups', async ({ page }) => {
  const panel = await settings(page);
  await expect(panel.getByText('还没有分类。')).toBeVisible();
  await reference(page, '2027-01-01');
  await panel.getByRole('button', { name: '按年龄组一键生成' }).click();
  await expect(panel.getByRole('row')).toHaveCount(10);
  await expect(panel.getByRole('row', { name: /S65/ })).toContainText('无人');
});

test('S09 T06 players without a year of birth are counted, listed and left out', async ({ page }) => {
  const t = at(3);
  t.players.slice(0, 6).forEach((p) => { p.birth = ''; });
  const panel = await settings(page, t);
  await panel.getByRole('button', { name: '按年龄组一键生成' }).click();
  await expect(panel.getByText('6 人没有出生年，不会进入年龄分类。')).toBeVisible();
  await panel.getByRole('button', { name: '查看' }).click();
  await expect(panel.getByRole('list', { name: '查看' }).getByRole('listitem')).toHaveText([1, 2, 3, 4, 5, 6].map((n) => `${n}. ${t.players[n - 1].name}`));
});

test('S09-N02 S09 T-F11 the example follows the reference date', async ({ page }) => {
  const panel = await settings(page);
  await reference(page, '2027-12-31');
  await expect(panel.getByText('按此设置，2014-09-15 出生的选手属于 U14')).toBeVisible();
  await reference(page, '2027-08-31');
  await expect(panel.getByText('按此设置，2014-09-15 出生的选手属于 U12')).toBeVisible();
});

test('S09 T03 a category is written, counted as it is written, and ranked on its own', async ({ page }) => {
  const t = at(3);
  const women = t.players.filter((p) => p.sex === 'f').length;
  const panel = await settings(page, t);
  await panel.getByRole('button', { name: '新建分类' }).click();
  const box = page.getByRole('alertdialog');
  await box.getByLabel('名称').fill('女子');
  await box.getByLabel('性别').selectOption('f');
  await expect(box.getByRole('status')).toHaveText(`当前 ${women} 人`);
  await box.getByRole('button', { name: '保存' }).click();
  await expect(panel.getByRole('row', { name: /女子/ })).toContainText(String(women));
  await page.getByRole('tab', { name: '排名' }).click();
  await page.getByRole('combobox', { name: '分类' }).selectOption({ label: '女子' });
  await expect(page.getByRole('columnheader', { name: '总排名' })).toBeVisible();
  const places = page.locator('tbody tr td:first-child');
  await expect(places).toHaveCount(Math.min(women, await places.count()));
  await expect(places.first()).toHaveText('1');
  // Printing starts on the category shown, with the others to add to it.
  await page.getByRole('button', { name: '打印', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: '打印与导出' });
  await expect(dialog.getByRole('checkbox', { name: '女子' })).toBeChecked();
});
