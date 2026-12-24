// S06, section 9: the crosstable of 2000 players is there within 300 ms.
import { expect, test } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event, open } from './event';

test('S06 the crosstable of 2000 players shows within 300 ms', async ({ page }) => {
  test.setTimeout(90_000);
  const made = await event(0, 2000, 11);
  const [t] = made.saved() as Tournament[];
  // By halves, turned each round: what counts is how much there is to show.
  t.rounds = Array.from({ length: 11 }, (_, r) => ({
    boards: Array.from({ length: 1000 }, (_, i) => ({ white: i + 1, black: 1001 + ((i + r) % 1000), result: (['whiteWins', 'draw', 'blackWins'] as const)[(i + r) % 3], manual: true })),
    byes: [],
  }));
  await open(page, { ...made, saved: () => [t] });
  await page.getByRole('tab', { name: '排名' }).click();
  const button = page.getByRole('button', { name: '交叉表', exact: true });
  await expect(button).toBeVisible();
  const took = await button.evaluate((b: HTMLElement) => new Promise<number>((done) => {
    const begun = performance.now();
    b.click();
    // The second frame begins when the first has been drawn.
    requestAnimationFrame(() => requestAnimationFrame(() => done(performance.now() - begun)));
  }));
  await expect(page.locator('table.cross tbody tr:not([aria-hidden])').first()).toBeVisible();
  console.log(`crosstable: ${Math.round(took)} ms`);
  expect(took).toBeLessThanOrEqual(300);
});
