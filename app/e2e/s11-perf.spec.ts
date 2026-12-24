// S11 T09: two thousand rows imported within two seconds.
import { expect, test } from '@playwright/test';
import { fx, json } from './fx';
import { open } from './event';

test('S11 T09 2000 rows are imported within 2 s', async ({ page }) => {
  await open(page, await fx({ ...json('FX-02'), players: [] }));
  await page.getByRole('tab', { name: '棋手', exact: true }).click();
  await page.getByRole('button', { name: '导入…' }).click();
  const box = page.getByRole('dialog', { name: '导入棋手' });
  const lines = ['name,rating,fide id', ...Array.from({ length: 2000 }, (_, i) => `Player ${i},${2400 - (i % 900)},${8600000 + i}`)];
  const start = Date.now();
  await box.locator('input[type=file]').setInputFiles({ name: 'big.csv', mimeType: 'text/csv', buffer: Buffer.from(lines.join('\n')) });
  await box.getByRole('button', { name: '导入', exact: true }).click();
  await expect(box).toBeHidden();
  await expect(page.getByText('共 2000 人')).toBeVisible();
  const took = Date.now() - start;
  console.log(`S11 T09 import of 2000 rows: ${took} ms`);
  expect(took).toBeLessThanOrEqual(2000);
});
