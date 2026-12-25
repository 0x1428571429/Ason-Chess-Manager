// Help from anywhere (spec S32 section 4). Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { event, open } from './event';

const help = (page: Page) => page.locator('dialog.manual');
const tab = (page: Page, name: string) => page.getByRole('tab', { name });
const close = async (page: Page) => {
  await help(page).getByRole('button', { name: '关闭' }).click();
  await expect(help(page)).toHaveCount(0);
};

test('S32 T06 F1 opens the chapter of the tab on screen', async ({ page }) => {
  await open(page, await event());
  for (const [name, chapter] of [['棋手', 'players'], ['对阵', 'pairings'], ['排名', 'standings'], ['邀请', 'invite'], ['设置', 'settings'], ['大屏', 'screen']]) {
    await tab(page, name!).click();
    await page.keyboard.press('F1');
    await expect(help(page)).toHaveAttribute('data-chapter', chapter!);
    await close(page);
  }
});

test('S32 T-C-18 the pages and their windows each have a “?” that opens a chapter', async ({ page }) => {
  await open(page, await event());
  await tab(page, '对阵').click();
  await page.getByRole('button', { name: '帮助' }).or(page.getByRole('button', { name: '?', exact: true })).first().click();
  await expect(help(page)).toHaveAttribute('data-chapter', 'pairings');
  await close(page);
  // Result entry and the print centre are windows over the page.
  for (const [press, chapter] of [['F7', 'results'], ['Control+p', 'print']]) {
    await page.keyboard.press(press!);
    const window = page.getByRole('dialog').first();
    await expect(window).toBeVisible();
    const mark = window.locator('.help-mark');
    await expect(mark).toHaveCount(1);
    // It covers none of the window's own buttons.
    const covered = await mark.evaluate((m) => {
      const a = m.getBoundingClientRect();
      return [...m.closest('[role="dialog"], dialog')!.querySelectorAll('button, input, select')].filter((other) => {
        const b = other.getBoundingClientRect();
        return other !== m && b.width > 0 && a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
      }).map((other) => `${m.parentElement!.className} | ${other.textContent}`);
    });
    expect(covered).toEqual([]);
    await mark.click();
    await expect(help(page)).toHaveAttribute('data-chapter', chapter!);
    await close(page);
    await page.keyboard.press('F1');
    await expect(help(page)).toHaveAttribute('data-chapter', chapter!);
    await close(page);
    await page.keyboard.press('Escape');
    await expect(window).toBeHidden();
  }
});

test('S32 T-C-19 searching “退赛” gives the steps and takes the reader there', async ({ page }) => {
  await open(page, await event());
  await tab(page, '对阵').click();
  await page.keyboard.press('F1');
  await help(page).getByRole('searchbox').fill('退赛');
  await expect(help(page)).toHaveAttribute('data-chapter', 'withdraw');
  await expect(help(page).locator('article')).toContainText('退赛…');
  await help(page).getByRole('button', { name: '带我去' }).click();
  await expect(help(page)).toHaveCount(0);
  await expect(tab(page, '棋手')).toHaveAttribute('aria-selected', 'true');
});
