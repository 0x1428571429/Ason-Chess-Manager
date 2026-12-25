// Tie-breaks and standings spec (S03): the [F] and [W] cases.
import { expect, test, type Page } from '@playwright/test';
import { event, open } from './event';

const tab = (page: Page, name: string) => page.getByRole('tab', { name }).click();
const picker = (page: Page) => page.locator('fieldset.ties');
const chosen = (page: Page) => picker(page).locator('.chosen li b');
const offer = (page: Page, code: string) => picker(page).locator(`.available button[data-code="${code}"]`);

async function clear(page: Page) {
  await tab(page, '设置');
  await picker(page).getByRole('button', { name: '全部清空' }).click();
}

/** Adds a code whose dialog asks for a modifier. */
async function add(page: Page, code: string, modifier = '全部计入') {
  await offer(page, code).click();
  const asked = page.getByRole('dialog');
  await asked.getByLabel(modifier).check();
  await asked.getByRole('button', { name: '确定' }).click();
}

test('T01 T02: the same code with another modifier is listed, twice the same is not', async ({ page }) => {
  await open(page, await event(0));
  await clear(page);
  await add(page, 'BH');
  await add(page, 'BH', 'C1');
  await expect(chosen(page)).toHaveText(['BH', 'BH-C1']);
  await add(page, 'BH');
  await expect(picker(page).getByRole('alert')).toHaveText('已选过完全相同的破同分');
  await expect(chosen(page)).toHaveText(['BH', 'BH-C1']);
  // The keyboard: Alt+↑ moves, Delete removes.
  const list = picker(page).getByRole('listbox');
  await picker(page).locator('.chosen li').nth(1).click();
  await list.press('Alt+ArrowUp');
  await expect(chosen(page)).toHaveText(['BH-C1', 'BH']);
  await list.press('Delete');
  await expect(chosen(page)).toHaveText(['BH']);
});

test('T03: a round robin offers Koya and nothing built on Buchholz', async ({ page }) => {
  await open(page, await event(0, 6, 5, undefined, 'roundRobin'));
  await tab(page, '设置');
  for (const code of ['BH', 'AOB', 'FB']) await expect(offer(page, code)).toHaveCount(0);
  await expect(offer(page, 'KS')).toBeVisible();
});

test('T09: with someone unrated the rating columns are left out, with the reason', async ({ page }) => {
  const made = await event(1, 6, 5, (_, send) => {
    send('add_players', { index: 0, text: 'Unrated Player' });
    send('set_options', {
      index: 0, info: { organizer: '', arbiter: '', city: '', federation: '', startDate: '', endDate: '', timeControl: '', prizes: '' },
      rounds: 5, cycles: 1, protectClub: false, accelerated: false, tieBreaks: [{ code: 'ARO', modifier: 'NONE' }, { code: 'BH', modifier: 'NONE' }], rateSpecial: false,
    });
  });
  for (let board = 1; board <= 3; board++) made.set(1, board, 'whiteWins');
  await open(page, made);
  await tab(page, '排名');
  await expect(page.locator('th.dropped')).toHaveText('ARO');
  await expect(page.locator('th.dropped')).toHaveAttribute('title', '有棋手没有等级分，未计算');
  await expect(page.getByText('有棋手没有等级分，未计算：ARO')).toBeVisible();
  // The settings keep the organizer’s order, the one left out included.
  await tab(page, '设置');
  await expect(chosen(page)).toHaveText(['ARO', 'BH']);
});

test('T12: a tie-break value opens into its rounds', async ({ page }) => {
  await open(page, await event(3));
  await tab(page, '排名');
  // S33: a Chinese screen heads the column in both languages.
  const column = page.locator('th', { hasText: /^索伯分 \/ Sonneborn-Berger$/ });
  await expect(column).toHaveAttribute('title', /索伯分$/);
  const index = await column.evaluate((th) => [...th.parentElement!.children].indexOf(th));
  await page.locator('tbody tr').first().locator('td').nth(index).getByRole('button').click();
  const box = page.getByRole('dialog', { name: 'SB' });
  await expect(box.locator('tbody tr')).toHaveCount(2);
  await page.keyboard.press('Escape');
  await expect(box).toHaveCount(0);
});

test('T-C-35: a changed result shows in the table at once', async ({ page }) => {
  const made = await event(2);
  await open(page, made);
  await tab(page, '排名');
  const first = page.locator('tbody tr').first();
  const before = await page.locator('tbody').innerText();
  await expect(first.locator('b')).toHaveText('1');
  await tab(page, '对阵');
  await page.getByRole('button', { name: '第 1 轮' }).click();
  await page.locator('tbody tr').first().getByRole('combobox').selectOption('blackWins');
  await tab(page, '排名');
  await expect(page.locator('tbody')).not.toHaveText(before, { useInnerText: true });
});

test('lots are drawn for level players, and can be taken back', async ({ page }) => {
  const made = await event(1, 10, 5, (_, send) => send('set_options', {
    index: 0, info: { organizer: '', arbiter: '', city: '', federation: '', startDate: '', endDate: '', timeControl: '', prizes: '' },
    rounds: 5, cycles: 1, protectClub: false, accelerated: false, tieBreaks: [{ code: 'WIN', modifier: 'NONE' }], rateSpecial: false,
  }));
  for (let board = 1; board <= 5; board++) made.set(1, board, 'whiteWins');
  await open(page, made);
  await tab(page, '排名');
  await expect(page.getByRole('status')).toContainText('组同分需要抽签');
  await page.getByRole('button', { name: '抽签', exact: true }).click();
  await expect(page.getByRole('status')).toHaveCount(0);
  await page.getByRole('button', { name: '撤销抽签' }).click();
  await expect(page.getByRole('status')).toBeVisible();
});

test('changing tie-breaks after results asks first', async ({ page }) => {
  await open(page, await event(2));
  await clear(page);
  await page.getByRole('button', { name: '保存' }).click();
  const asked = page.getByRole('alertdialog');
  await expect(asked).toContainText('FIDE C.07');
  await asked.getByRole('button', { name: '返回' }).click();
  await expect(asked).toHaveCount(0);
});
