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
