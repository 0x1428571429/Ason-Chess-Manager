// The operation log in the web app (spec S31). Invented players only.
import { expect, test } from '@playwright/test';
import { readFileSync } from 'node:fs';

test('S31 T01 T02 the log lists what was done and saves it as CSV', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('textbox', { name: /name/i }).first().fill('Log test');
  await page.getByRole('button', { name: 'Create', exact: true }).click();
  await page.getByPlaceholder(/./).first().waitFor();
  await page.locator('.paste textarea').fill('Ada Archer, 2000\nBram Bright, 1900');
  await page.locator('.paste').getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.getByText('Ada Archer').first()).toBeVisible();
  await page.getByRole('button', { name: 'More' }).click();
  await page.getByRole('menuitem', { name: 'Operation log' }).click();
  const log = page.getByRole('dialog', { name: 'Operation log' });
  await expect(log.locator('tbody tr')).not.toHaveCount(0);
  const saved = page.waitForEvent('download');
  await log.getByRole('button', { name: 'Export CSV' }).click();
  const text = readFileSync(await (await saved).path(), 'utf8');
  expect(text).toContain('Time,By,Device');
});
