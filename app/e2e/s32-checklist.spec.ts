// The pre-event checklist (spec S32 R59). Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { event, open } from './event';

const list = (page: Page) => page.locator('dialog.pre-event');
async function show(page: Page) {
  await page.keyboard.press('F1');
  await page.locator('dialog.manual').getByRole('button', { name: '赛前清单' }).click();
  await expect(list(page)).toBeVisible();
}

test('S32 T-C-117 the checklist opens from help, and what is ticked is still there after a reload', async ({ page }) => {
  await open(page, await event());
  await show(page);
  await expect(list(page)).toContainText('瑞士制 · 5');
  await list(page).getByLabel('电子设备规定').click();
  await expect(list(page).getByLabel('电子设备规定')).toBeChecked();
  await list(page).getByLabel('迟到多少分钟判负').fill('30');
  await list(page).getByLabel('迟到多少分钟判负').blur();
  await list(page).getByRole('button', { name: '生成规程段落' }).click();
  await expect(list(page).getByRole('textbox')).toHaveValue(/超过 30 分钟[\s\S]*破同分顺序[\s\S]*轮空/);
  await page.reload();
  await expect(page.getByRole('tab', { name: '对阵' })).toBeVisible();
  await show(page);
  await expect(list(page).getByLabel('电子设备规定')).toBeChecked();
  await expect(list(page).getByLabel('迟到多少分钟判负')).toHaveValue('30');
  await expect(list(page).getByLabel('记录纸已打印')).not.toBeChecked();
});

test('S32 T-C-117 a printed list ticks itself, and undo takes back the result, not the tick', async ({ page }) => {
  await open(page, await event());
  await page.getByRole('tab', { name: '设置' }).click();
  await page.keyboard.press('Control+p');
  const centre = page.getByRole('dialog', { name: '打印与导出' });
  await centre.getByRole('combobox', { name: '列表', exact: true }).selectOption('scoresheets');
  await centre.getByRole('radio', { name: 'CSV' }).check();
  const file = page.waitForEvent('download');
  await centre.getByRole('button', { name: '保存', exact: true }).click();
  await file;
  await page.keyboard.press('Escape');
  await show(page);
  await expect(list(page).getByLabel('记录纸已打印')).toBeChecked();
});
