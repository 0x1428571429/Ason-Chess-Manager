// Result entry spec (S01), T29 [P]: 2000 players in the web build.
import { expect, test } from '@playwright/test';
import { event, f7, open, progress } from './event';

test('T29: keys in a row are answered within 50 ms each', async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, await event(1, 2000));
  await f7(page);
  await expect(progress(page)).toHaveText('已录 0 / 1000');
  const times = await page.evaluate(async () => {
    const at = () => document.querySelector('.entry .game.current > span')!.textContent;
    const frame = () => new Promise(requestAnimationFrame);
    const taken: number[] = [];
    for (let board = 1; board <= 100; board++) {
      const started = performance.now();
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', code: 'Digit1', bubbles: true, cancelable: true }));
      while (at() !== String(board + 1)) await frame();
      taken.push(performance.now() - started);
    }
    return taken;
  });
  console.log(`slowest key: ${Math.max(...times).toFixed(1)} ms`);
  expect(Math.max(...times)).toBeLessThanOrEqual(50);
  await expect(progress(page)).toHaveText('已录 100 / 1000');
});

test('T22: a key held down over 1000 boards drops none', async ({ page }) => {
  test.setTimeout(180_000);
  await open(page, await event(1, 2000));
  await f7(page);
  await expect(progress(page)).toHaveText('已录 0 / 1000');
  // The autorepeat of a keyboard, one key per frame and no waiting for answers.
  await page.evaluate(async () => {
    for (let i = 0; i < 1000; i++) {
      window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', code: 'Digit1', repeat: i > 0, bubbles: true, cancelable: true }));
      await new Promise(requestAnimationFrame);
    }
  });
  await expect(progress(page)).toHaveText('已录 1000 / 1000');
});
