// Absences and byes spec (S02), section 10: the [W] cases.
import { expect, test, type Page } from '@playwright/test';
import { entry, event, f7, open } from './event';

const sheet = (page: Page) => page.getByRole('dialog', { name: '缺席与请假' });
const cell = (page: Page, round: number) => sheet(page).locator(`[data-round="${round}"]`);

/** Ctrl+Shift+E, then the player by starting number. */
async function absences(page: Page, number: number) {
  await page.keyboard.press('Control+Shift+E');
  await sheet(page).getByRole('textbox', { name: '姓名或初始编号' }).fill(String(number));
  await page.keyboard.press('Enter');
  await expect(sheet(page).getByRole('heading')).toContainText(`${number}. Player ${number}`);
}

test('T03: a third half-point bye is over the limit, and can be kept', async ({ page }) => {
  await open(page, await event(0, 11, 9));
  for (const round of [3, 4]) {
    await absences(page, 5);
    await expect(cell(page, 1)).toBeFocused();
    for (let i = 1; i < round; i++) await page.keyboard.press('ArrowRight');
    await page.keyboard.press('h');
    await page.keyboard.press('Enter');
    await expect(sheet(page)).toHaveCount(0);
  }
  await absences(page, 5);
  await cell(page, 5).focus();
  await page.keyboard.press('h');
  await page.keyboard.press('Enter');
  const asked = page.getByRole('alertdialog');
  await expect(asked).toContainText('Player 5本次后将请假半分 3 次，超过赛事上限 2 次。');
  await asked.getByRole('button', { name: '仍然保存' }).click();
  await expect(sheet(page)).toHaveCount(0);
  await absences(page, 5);
  await expect(cell(page, 5)).toHaveText('请假 ½');
});

test('T05: a full-point bye the tournament does not allow is not saved', async ({ page }) => {
  await open(page, await event(0, 11, 9));
  await absences(page, 7);
  await page.keyboard.press('f');
  await page.keyboard.press('Enter');
  await expect(sheet(page).getByRole('alert')).toHaveText('本赛事未开启全分轮空。');
  await page.keyboard.press('Escape');
  await absences(page, 7);
  await expect(cell(page, 1)).toHaveText('参赛');
});

test('T07: a paired round cannot be withdrawn from', async ({ page }) => {
  await open(page, await event(5, 11, 9));
  await absences(page, 9);
  await expect(cell(page, 6)).toBeFocused();
  const from = sheet(page).getByRole('combobox', { name: '退赛' });
  await expect(from.locator('option')).toHaveText(['第 6 轮', '第 7 轮', '第 8 轮', '第 9 轮']);
  // Round 5 is paired and not played: nothing named "withdraw from round 5" is
  // offered for it, only the way out that asks what becomes of the board.
  await cell(page, 5).click();
  await expect(sheet(page).getByRole('menuitem', { name: '从第 5 轮起退赛' })).toHaveCount(0);
  await sheet(page).getByRole('menuitem', { name: '本轮起退出（第 5 轮）…' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: '返回' }).click();
  // A round with its game played is closed.
  await expect(cell(page, 4)).toHaveAttribute('aria-disabled', 'true');
  await sheet(page).getByRole('button', { name: '从第 6 轮起退赛' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: '确定' }).click();
  await expect(sheet(page)).toHaveCount(0);
  await page.getByRole('tab', { name: '棋手' }).click();
  await expect(page.locator('tr.out')).toContainText('Player 9');
  await expect(page.locator('tr.out .mark')).toHaveText('退赛');
});

test('T14: Z in the result window turns a requested bye into an absence, undoably', async ({ page }) => {
  await open(page, await event(3, 11, 9, (round, send) => {
    if (round === 3) send('set_absences', { index: 0, number: 5, changes: [[3, 'half']], note: '', overrule: false });
  }));
  await f7(page);
  const line = entry(page).locator('.game.bye').filter({ hasText: 'Player 5' });
  await expect(line.locator('span').nth(5)).toHaveText('0.5');
  // Down past the last board onto the line itself.
  await page.keyboard.press('End');
  await page.keyboard.press('ArrowDown');
  await expect(line).toHaveAttribute('aria-current', 'true');
  await page.keyboard.press('z');
  await expect(line).toContainText('缺席');
  await expect(line.locator('span').nth(5)).toHaveText('0');
  await page.keyboard.press('Control+z');
  await expect(line).toContainText('半分轮空');
  await expect(line.locator('span').nth(5)).toHaveText('0.5');
});

test('T-F2, T-F3: dropping out of a paired round asks how to put it right', async ({ page }) => {
  await open(page, await event(3, 11, 9));
  const boards = page.locator('tbody tr');
  const before = await boards.allTextContents();
  await absences(page, 5);
  const current = cell(page, 3);
  await current.focus();
  await page.keyboard.press('z');
  await page.keyboard.press('Enter');
  const asked = page.getByRole('alertdialog');
  await expect(asked).toContainText('第 3 轮已经编排');
  await expect(asked.getByRole('button', { name: '本轮全部重排（需重新打印）' })).toBeVisible();
  // The first answer is the one Enter takes.
  await page.keyboard.press('Enter');
  await expect(sheet(page)).toHaveCount(0);
  const after = await boards.allTextContents();
  const changed = before.filter((line) => !after.includes(line));
  expect(changed.every((line) => line.includes('Player 5') || line.includes('轮空'))).toBe(true);
  await page.keyboard.press('Control+z');
  await expect(boards).toHaveText(before);
});
