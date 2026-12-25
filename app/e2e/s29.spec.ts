// The hall's screen (spec S29). Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { event, open } from './event';
import { golden } from './reports';

type Made = Awaited<ReturnType<typeof event>>;
const settings = (more: object = {}) => ({ show: JSON.stringify(more) });
const show = (page: Page) => page.locator('.show');

async function screen(page: Page, made: Made, stored: object = {}, query = '') {
  await open(page, made, settings(stored));
  await page.goto(`/?screen=0&lang=zh${query}`);
  await expect(show(page)).toBeVisible();
}

async function round(players: number, publish = true) {
  const made = await event(1, players);
  if (publish) made.send('publish_round', { index: 0, round: 1 });
  return made;
}

test('S29 T01 pairings not yet published are not shown', async ({ page }) => {
  await screen(page, await round(8, false), { auto: false, preset: 'before' });
  await expect(show(page)).toContainText('第 1 轮对阵即将公布');
  await expect(show(page)).not.toContainText('Player 1');
});

test('S29 T02 two hundred boards take as many pages as needed, each for its time', async ({ page }) => {
  await page.clock.install();
  await screen(page, await round(400), { auto: false, preset: 'before', playlists: { before: [{ page: 'pairings', seconds: 15 }], during: [], checkin: [] } });
  const count = show(page).locator('[data-count]');
  const rows = await show(page).locator('tbody tr').count();
  await expect(count).toHaveText(`1 / ${Math.ceil(200 / rows)}`);
  await page.clock.runFor(14_500);
  await expect(count).toContainText('1 /');
  await page.clock.runFor(1000);
  await expect(count).toContainText('2 /');
});

test('S29 T-R2-21 three pages take fifteen seconds each, in turn', async ({ page }) => {
  await page.clock.install();
  await screen(page, await round(8), { auto: false, preset: 'before', startTime: '23:59' });
  for (const name of ['pairings', 'finder', 'countdown', 'pairings']) {
    await expect(show(page)).toHaveAttribute('data-page', name);
    await page.clock.runFor(15_000);
  }
});

test('S29 T04 after publication the preset before the round starts by itself', async ({ page }) => {
  const made = await round(8);
  await screen(page, made, { playlists: { before: [{ page: 'finder', seconds: 15 }], during: [{ page: 'standings', seconds: 15 }], checkin: [{ page: 'notice', seconds: 15 }] } });
  await expect(show(page)).toHaveAttribute('data-page', 'finder');
});

const countdown = { auto: false, preset: 'before', startTime: '14:30', playlists: { before: [{ page: 'countdown', seconds: 600 }], during: [], checkin: [] } };

test('S29-N01 the countdown says the time left, second by second', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-05-02T14:00:00') });
  await screen(page, await round(8), countdown);
  await page.clock.pauseAt(new Date('2026-05-02T14:17:55'));
  await expect(show(page)).toContainText('第 2 轮 14:30 开始');
  await expect(show(page)).toContainText('还有 12:05');
  await page.clock.runFor(1000);
  await expect(show(page)).toContainText('还有 12:04');
});

test('S29-B01 at the start time nothing is left to count', async ({ page }) => {
  await page.clock.install({ time: new Date('2026-05-02T14:30:00') });
  await screen(page, await round(8), countdown);
  await expect(show(page)).toContainText('14:30 开始');
  await expect(show(page)).not.toContainText('还有');
  await expect(show(page)).not.toContainText('-');
});

test('S29 T-C-115 with rating and unit hidden only board and name are left, and it stays', async ({ page }) => {
  const made = await round(8);
  await open(page, made, settings({ auto: false, preset: 'before' }));
  await page.getByRole('tab', { name: '大屏' }).click();
  const panel = page.locator('.show-panel');
  await panel.getByRole('checkbox', { name: '等级分' }).check();
  await page.reload();
  await page.getByRole('tab', { name: '大屏' }).click();
  await expect(panel.getByRole('checkbox', { name: '等级分' })).toBeChecked();
  await expect(panel.getByRole('checkbox', { name: '单位' })).toBeChecked();
  await page.goto('/?screen=0&lang=zh');
  await expect(show(page).locator('tbody tr').first()).toContainText('Player');
  await expect(show(page).locator('tbody small')).toHaveCount(0);
});

test('S29 T-C-116 only the chosen boards are live', async ({ page }) => {
  const made = await round(8);
  await screen(page, made, { auto: false, preset: 'during', boards: [1, 2, 3], playlists: { before: [], during: [{ page: 'live', seconds: 600 }], checkin: [] } });
  await expect(show(page).locator('[data-live]')).toHaveCount(3);
  await expect(show(page).locator('[data-live]').first()).toContainText('已断开');
});

for (const [name, width, height] of [['1080p', 1920, 1080], ['4k', 3840, 2160]] as const) {
  test(`S29 T05 the screen at ${name}`, async ({ page }) => {
    test.skip(!golden, 'goldens are drawn on macOS');
    await page.setViewportSize({ width, height });
    await screen(page, await round(8), { auto: false, preset: 'before' }, '&sample');
    await expect(page).toHaveScreenshot(`screen-${name}.png`, { maxDiffPixelRatio: 0.01 });
  });
}

for (const theme of ['light', 'dark', 'contrast', 'event']) {
  for (const font of ['standard', 'large', 'xlarge']) {
    test(`S29 T-R2-20 theme ${theme}, text ${font}`, async ({ page }) => {
      test.skip(!golden, 'goldens are drawn on macOS');
      await page.setViewportSize({ width: 1920, height: 1080 });
      await screen(page, await round(8), { auto: false, preset: 'before', theme, font }, '&sample');
      await expect(page).toHaveScreenshot(`theme-${theme}-${font}.png`, { maxDiffPixelRatio: 0.01 });
    });
  }
}

test('S29 T02 a page set to ten seconds turns after ten', async ({ page }) => {
  await page.clock.install();
  await screen(page, await round(80), { auto: false, preset: 'before', playlists: { before: [{ page: 'pairings', seconds: 10 }], during: [], checkin: [] } });
  const count = show(page).locator('[data-count]');
  await expect(count).toContainText('1 /');
  await page.clock.runFor(9500);
  await expect(count).toContainText('1 /');
  await page.clock.runFor(1000);
  await expect(count).toContainText('2 /');
});
