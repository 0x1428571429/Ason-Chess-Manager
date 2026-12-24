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
  await expect(sheet(page).getByRole('heading')).toContainText(`${number} 号 Player ${number}`);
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

const tab = (page: Page, name: string) => page.getByRole('tab', { name }).click();
const pairings = (page: Page) => page.locator('tbody tr');

test('T-C-63: deleting a round says what goes and keeps what was entered', async ({ page }) => {
  const made = await event(3, 11, 9, (round, send) => {
    if (round !== 3) return;
    send('set_absences', { index: 0, number: 2, changes: [[3, 'zero']], note: '', overrule: false });
    send('set_absences', { index: 0, number: 4, changes: [[3, 'half']], note: '', overrule: false });
    // Two boards the arbiter has locked in before pairing.
    for (const [a, b] of [[1, 3], [5, 6]]) send('adjust', { index: 0, round: 3, op: { op: 'pair', a, b }, consent: { force: true, reason: 'set by hand', at: '' } });
  });
  await open(page, made);
  await page.getByRole('button', { name: '第 3 轮', exact: true }).click();
  await page.getByRole('button', { name: '删除最后一轮' }).click();
  const asked = page.getByRole('dialog');
  await expect(asked).toContainText('删除第 3 轮？');
  await expect(asked).toContainText(/将删除 4 台对阵、0 个已录成绩/);
  await expect(asked).toContainText('缺席 1 人，半分轮空 1 人，全分轮空 0 人');
  await asked.getByRole('button', { name: '删除最后一轮' }).click();
  await expect(page.getByRole('button', { name: '第 3 轮', exact: true })).toHaveCount(0);
  await page.getByRole('button', { name: '预设第 3 轮' }).click();
  const locked = () => page.locator('[data-seat]').allTextContents();
  await expect(page.locator('[data-seat]')).toHaveCount(4);
  expect(await locked()).toEqual(['1. Player 1', '3. Player 3', '6. Player 6', '5. Player 5']);
  await absences(page, 4);
  await expect(cell(page, 3)).toHaveText('请假 ½');
  await page.keyboard.press('Escape');
  await absences(page, 2);
  await expect(cell(page, 3)).toHaveText('缺席 0');
});

test('T-C-65: a player with games cannot be removed, and is offered a withdrawal', async ({ page }) => {
  await open(page, await event(1, 11, 9));
  await tab(page, '棋手');
  const line = pairings(page).filter({ hasText: 'Player 5' });
  await line.getByRole('button', { name: '移除' }).click();
  const asked = page.getByRole('alertdialog');
  await expect(asked).toContainText('Player 5 已进入 1 轮对阵');
  await asked.getByRole('button', { name: '改为退赛' }).click();
  await expect(sheet(page)).toBeVisible();
  await sheet(page).getByRole('button', { name: '从第 2 轮起退赛' }).click();
  await page.getByRole('alertdialog').getByRole('button', { name: '确定' }).click();
  await expect(line).toContainText('退赛');
});

test('T-C-65: before the first round a player is simply removed', async ({ page }) => {
  await open(page, await event(0, 11, 9));
  await tab(page, '棋手');
  await pairings(page).filter({ hasText: 'Player 5' }).getByRole('button', { name: '移除' }).click();
  await expect(pairings(page)).toHaveCount(10);
});

test('T-C-66: a round robin withdrawal says how much was played', async ({ page }) => {
  for (const [rounds, text] of [[3, '已赛 3/9 盘，不到一半：建议不计入'], [6, '已赛 6/9 盘，已达一半：建议计入']] as const) {
    const made = await event(rounds, 10, 9, undefined, 'roundRobin');
    // The last round paired is finished too.
    for (let board = 1; board <= 5; board++) made.set(rounds, board, 'whiteWins');
    const fresh = await page.context().newPage();
    await open(fresh, made);
    await absences(fresh, 2);
    await expect(sheet(fresh)).toContainText(text);
    // S02-B08: what is suggested is what stands chosen.
    await expect(sheet(fresh).getByRole('radio', { name: rounds === 3 ? '不计入' : /^计入/ })).toBeChecked();
    await fresh.close();
  }
});

test('T-C-67: absence reasons are off by default, then score as set', async ({ page }) => {
  await open(page, await event(0, 11, 9));
  await absences(page, 3);
  await expect(sheet(page).getByRole('combobox', { name: '原因' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await tab(page, '设置');
  await page.getByText('缺席原因').click();
  const add = page.getByRole('button', { name: '添加原因' });
  await add.click();
  await page.getByRole('textbox', { name: '原因 1' }).fill('代表俱乐部出赛');
  await page.getByRole('combobox', { name: '积分 1' }).selectOption('full');
  await page.getByRole('button', { name: '保存' }).click();
  await expect(page.getByText('FIDE 计分下原因只能是 0 或 ½ 分。')).toBeVisible();
  await page.getByRole('textbox', { name: '原因 1' }).fill('提前请假');
  await page.getByRole('combobox', { name: '积分 1' }).selectOption('half');
  await page.getByRole('button', { name: '保存' }).click();
  await expect(page.getByText('FIDE 计分下原因只能是 0 或 ½ 分。')).toHaveCount(0);
  await tab(page, '对阵');
  await absences(page, 3);
  await sheet(page).getByRole('combobox', { name: '原因' }).selectOption('提前请假');
  await expect(cell(page, 1)).toHaveText('请假 ½');
  await page.keyboard.press('Escape');
});

test('T-C-33: rounds asked for ahead are marked, and can be taken back', async ({ page }) => {
  await open(page, await event(2, 11, 9));
  await absences(page, 5);
  for (const round of [4, 5, 6]) {
    await cell(page, round).focus();
    await page.keyboard.press('h');
    if (round === 5) await page.keyboard.press('ArrowLeft');
  }
  await page.keyboard.press('Enter');
  await page.getByRole('alertdialog').getByRole('button', { name: '仍然保存' }).click();
  await tab(page, '棋手');
  const line = pairings(page).filter({ hasText: 'Player 5' });
  await expect(line).toContainText('第 4 轮 第 5 轮 第 6 轮 预先登记');
  await line.getByRole('button', { name: /缺席与请假/ }).click();
  await cell(page, 6).focus();
  await page.keyboard.press('p');
  await page.keyboard.press('Enter');
  await expect(line).not.toContainText('第 6 轮');
});
