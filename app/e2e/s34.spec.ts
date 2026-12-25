// S34, the screens of the data checks. Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { zh } from '../src/locales/quality/zh';
import { confirmPair, event, open } from './event';

const panel = (page: Page) => page.getByRole('dialog', { name: zh.qcTitle });
const players = (page: Page) => page.getByRole('tab', { name: '棋手' }).click();
const box = (page: Page) => page.locator('.paste textarea');
const add = async (page: Page, text: string) => {
  await box(page).fill(text);
  await page.locator('.paste').getByRole('button', { name: '添加', exact: true }).click();
};

/** Six players, round 1 played unless no round is asked for. */
async function start(page: Page, planned = 5, rounds = 1) {
  const made = await event(rounds, 6, planned);
  if (rounds) [1, 2, 3].forEach((board) => made.set(1, board, 'whiteWins'));
  await open(page, made);
}

test('S34 T-Q-P09 pairing past the last round asks to plan one more', async ({ page }) => {
  await start(page, 1);
  await page.keyboard.press('F6');
  await panel(page).getByRole('button', { name: zh.qcToRounds.replace('{n}', '2') }).click();
  await expect(panel(page)).toBeHidden();
  await confirmPair(page);
});

test('S34 T-Q-P19 a tidied name is said, and undone', async ({ page }) => {
  await start(page, 5, 0);
  await players(page);
  await page.getByRole('row', { name: /Player 6/ }).getByRole('button', { name: '编辑', exact: true }).click();
  await page.locator('input[name="name"]').fill('Sample,, JR');
  await page.locator('input[name="name"]').press('Enter');
  const said = page.locator('.quality-saved');
  await expect(said).toContainText(zh.qcUndo);
  await said.getByRole('button', { name: zh.qcUndo }).click();
  await expect(page.locator('table')).toContainText('Sample,, JR');
});

test('S34 T-Q-P23 a bye typed as a player is not saved', async ({ page }) => {
  await start(page, 5, 0);
  await players(page);
  await add(page, 'Mister X\nSample, Anna');
  const asked = page.getByRole('alertdialog', { name: zh.qcTitle });
  await expect(asked).toBeVisible();
  await asked.getByRole('button', { name: zh.qcDropRow }).click();
  await expect(page.locator('table')).toContainText('Sample, Anna');
  await expect(page.locator('table')).not.toContainText('Mister X');
});

test('S34 T-Q-P25 what must be put right keeps publishing closed', async ({ page }) => {
  const made = await event(1, 6);
  made.send('load', { all: made.saved() });
  const t = made.saved()[0] as { players: { fideId?: number }[] };
  t.players[0]!.fideId = 8600001;
  t.players[1]!.fideId = 8600001;
  made.send('load', { all: [t] });
  await open(page, made, { 'publish.fake': '1', 'publish.account': 'arbiter-a' });
  await page.getByRole('button', { name: '互联网', exact: true }).click();
  await page.getByRole('menuitem', { name: '发布' }).click();
  await page.getByRole('dialog').getByRole('button', { name: '发布', exact: true }).click();
  await expect(panel(page)).toContainText('FIDE ID 相同');
  await expect(panel(page).getByRole('button', { name: '发布', exact: true })).toBeDisabled();
});
