import { expect, test } from '@playwright/test';
import { event, open } from './event';

// S13 §8: 2000 players. The preview answers, the ranking is a PDF within two
// seconds and the whole set of a round within five.
test('S13-B02 §8 a 2000-player ranking and print set are ready in time', async ({ page }) => {
  test.setTimeout(300_000);
  const made = await event(1, 2000, 9);
  await page.addInitScript(() => { window.print = () => { (window as unknown as { done: number }).done = performance.now(); }; });
  await open(page, made);
  const center = page.getByRole('dialog', { name: '打印与导出' });

  const pdf = async (item: string) => {
    await page.getByRole('button', { name: '打印 ▾' }).click();
    await page.getByRole('menuitem', { name: item, exact: true }).click();
    await expect(center.frameLocator('iframe').locator('section').first()).toBeVisible();
    await page.emulateMedia({ media: 'screen' });
    const from = Date.now();
    await center.getByRole('button', { name: '打印', exact: true }).click();
    await page.waitForFunction(() => (window as unknown as { done?: number }).done);
    await page.emulateMedia({ media: 'print' });
    await page.pdf({ preferCSSPageSize: true });
    const took = Date.now() - from;
    await page.emulateMedia({ media: 'screen' });
    await page.evaluate(() => { delete (window as unknown as { done?: number }).done; window.dispatchEvent(new Event('afterprint')); });
    console.log(`${item}: ${took} ms`);
    return took;
  };
  const set = await pdf('打印本轮全套');
  await page.getByRole('tab', { name: '排名' }).click();
  const ranking = await pdf('排名表');
  expect(ranking).toBeLessThan(2000);
  expect(set).toBeLessThan(5000);

  // A change of paper reaches the preview at once.
  await page.getByRole('button', { name: '打印 ▾' }).click();
  await page.getByRole('menuitem', { name: '排名表', exact: true }).click();
  await expect(center.frameLocator('iframe').locator('section').first()).toBeVisible();
  const from = Date.now();
  await center.getByLabel('纸张').selectOption('A3');
  await expect.poll(() => center.locator('iframe').getAttribute('srcdoc'), { intervals: [10] }).toContain('width:297');
  console.log(`preview: ${Date.now() - from} ms`);
});
