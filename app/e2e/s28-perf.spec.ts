import { expect, test } from '@playwright/test';
import { f7, open } from './event';
import { published, report } from './phone';

test('S28 T10 five hundred reports are in the queue within three seconds', async ({ page }) => {
  const made = await published(500);
  for (let number = 1; number <= 250; number++) {
    report(made, number, 'draw');
    report(made, number, 'draw', { side: 'black' });
  }
  await open(page, made);
  const started = Date.now();
  await f7(page);
  await expect(page.locator('.phone-queue tbody')).toHaveCount(250, { timeout: 3000 });
  expect(Date.now() - started).toBeLessThan(3000);
});
