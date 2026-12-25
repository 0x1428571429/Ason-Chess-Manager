// The operation log in the web app (spec S31). Invented players only.
import { expect, test } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { pairings, result, seeded } from './s14';

test.use({ locale: 'zh-CN' });

test('S31 T01 T02 the log lists what was done and saves it as CSV', async ({ page }) => {
  await seeded(page, { paired: 1 });
  await pairings(page);
  await result(page, 0).selectOption('whiteWins');
  await page.getByRole('button', { name: '更多' }).click();
  await page.getByRole('menuitem', { name: '操作日志' }).click();
  const log = page.getByRole('dialog', { name: '操作日志' });
  await expect(log.locator('tbody tr').filter({ hasText: 'result.set' })).toHaveCount(1);
  const saved = page.waitForEvent('download');
  await log.getByRole('button', { name: '导出 CSV' }).click();
  const text = readFileSync((await (await saved).path())!, 'utf8');
  expect(text).toContain('时间,操作人,设备,赛事,操作,轮次,对象,之前,之后,原因');
  expect(text).toContain('result.set');
});
