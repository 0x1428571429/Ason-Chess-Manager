// S04: the time the spec allows, on FX-02 through the screen.
import { expect, test } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { open, confirmPair } from './event';
import { fx } from './fx';

test('S04-B03: round 1 is paired within two seconds with 500 forbidden pairs', async ({ page }) => {
  // Every pair of the same parity, and 120 of the others, the closest first.
  const pairs = Array.from({ length: 40 }, (_, i) => i + 1)
    .flatMap((a) => Array.from({ length: 40 - a }, (_, i) => [a, a + i + 1]))
    .sort(([a, b], [c, d]) => ((b - a) % 2) - ((d - c) % 2) || (b - a) - (d - c) || a - c)
    .slice(0, 500);
  const made = await fx('FX-02');
  made.send('set_pairing_desk', { index: 0, casual: false, forbidden: pairs, avoidTags: false, tagRules: [], clubRounds: 2 });
  await open(page, made);
  const started = Date.now();
  await page.keyboard.press('F6');
  await confirmPair(page);
  await expect(page.getByRole('button', { name: '第 1 轮', exact: true })).toBeVisible();
  expect(Date.now() - started).toBeLessThanOrEqual(2000);
  const t = (JSON.parse((await page.evaluate(() => sessionStorage.getItem('open-pairing-demo-zh')))!) as Tournament[])[0];
  expect(t.rounds[0].boards).toHaveLength(20);
  const barred = new Set(pairs.map(String));
  expect(t.rounds[0].boards.filter((b) => barred.has(String([Math.min(b.white, b.black), Math.max(b.white, b.black)])))).toEqual([]);
});
