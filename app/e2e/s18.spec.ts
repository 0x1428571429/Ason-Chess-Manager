// S18, the reports after an event. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { zh } from '../src/locales/office/zh';
import type { Tournament } from '../src/lib/api';
import { at, fx } from './fx';
import { open, passChecks } from './event';
import { pdfText } from './pdf-text';

const fill = (text: string, n: unknown = '') => text.replace('{n}', String(n));

function event(rounds = 9): Tournament {
  const t = at(rounds);
  t.name = '2026 汕头公开赛';
  t.info = { ...t.info, city: 'Shantou', federation: 'CHN', startDate: '2026-12-20', endDate: '2026-12-24', timeControl: '90+30', organizer: 'Shantou Chess', arbiter: 'Chief Person', arbiterFideId: '8600001', deputyArbiters: 'Deputy Person 8600002' };
  return t;
}

async function centre(page: Page) {
  await page.getByRole('button', { name: zh.ofReports, exact: true }).click();
  await passChecks(page);
  return page.getByRole('dialog', { name: zh.rpTitle });
}

async function saved(page: Page, label: string) {
  const dialog = await centre(page);
  await dialog.getByLabel(label).check();
  const download = page.waitForEvent('download');
  await dialog.getByRole('button', { name: zh.rpMake }).click();
  return readFileSync((await (await download).path())!, 'utf8');
}

/** The form as it would be printed, read back as text. */
async function printed(page: Page, html: string) {
  const sheet = await page.context().newPage();
  await sheet.setContent(html);
  const text = pdfText(await sheet.pdf({ format: 'A4' })).join('\n');
  await sheet.close();
  return text;
}

test('S18 T05 every field of the IT3 is filled in; T06 the signature is left blank', async ({ page }) => {
  await open(page, await fx(event()));
  const html = await saved(page, zh.rpIt3);
  const text = await printed(page, html);
  for (const value of ['IT3 Tournament Report', 'Shantou', 'CHN', '2026-12-20', '2026-12-24', '90+30', 'Shantou Chess', 'Chief Person', '8600001', 'Deputy Person', '8600002', 'Swiss']) {
    expect(text.replace(/\s/g, ''), value).toContain(value.replace(/\s/g, ''));
  }
  expect(html).toContain('<td class="sign"></td><td></td><td></td>');
  await expect(page.getByRole('dialog', { name: zh.rpTitle })).toContainText(zh.rpBlank);
});

test('S18 S18-E01 two games without a result are said at the top', async ({ page }) => {
  const made = await fx(event(8), { next: true });
  const boards = (made.saved()[0] as Tournament).rounds[8]!.boards.length;
  for (let board = 3; board <= boards; board++) made.set(9, board, 'draw');
  await open(page, made);
  await expect(await centre(page)).toContainText('还有 2 盘未录，报表可能不完整');
});

test('S18 S18-E02 rules older than the event are pointed out', async ({ page }) => {
  const t = event();
  t.info.endDate = '2027-03-01';
  await open(page, await fx(t));
  await expect(await centre(page)).toContainText(fill(zh.rpOutdated, 2026));
});

test('S18 T04 the norm table says what is missing', async ({ page }) => {
  await open(page, await fx(event()));
  const table = (await centre(page)).getByRole('table', { name: zh.rpNorms });
  await expect(table).toContainText('外国协会：');
});

test('S18 T-R2-25 the player card has the estimate, and games that do not count say so', async ({ page }) => {
  const t = event();
  const made = await fx(t);
  made.set(9, 1, 'whiteForfeitWin');
  const report = made.send<{ changes: { number: number; games: number }[] }>('post_report', { index: 0 });
  const white = (made.saved()[0] as Tournament).rounds[8]!.boards[0]!.white;
  const one = report.changes.find((c) => c.number === white)!;
  await open(page, made);
  await page.getByRole('tab', { name: '排名' }).click();
  const card = page.getByRole('dialog', { name: '棋手卡' });
  await page.getByRole('button', { name: '棋手卡' }).click();
  // The arrows go through the ranking.
  while (!(await card.getByRole('heading').textContent())!.includes(t.players[one.number - 1]!.name)) await page.keyboard.press('PageDown');
  await expect(card.getByRole('columnheader', { name: zh.rpChange })).toBeVisible();
  await expect(card).toContainText(zh.rpNotCounted);
  await expect(card.locator('.estimate')).toContainText(`${zh.rpGames} ${one.games}`);
});

test('S18 an event that is not rated shows no estimate, and the other forms are made', async ({ page }) => {
  const t = event();
  t.office = { ratedFide: false, ratedNational: false };
  await open(page, await fx(t));
  const arbiter = await saved(page, fill(zh.rpIa, 1));
  expect(arbiter).toContain('Deputy Person');
  const dialog = page.getByRole('dialog', { name: zh.rpTitle });
  await dialog.getByRole('button', { name: '关闭', exact: true }).click();
  await page.getByRole('tab', { name: '排名' }).click();
  await page.getByRole('button', { name: '棋手卡' }).click();
  await expect(page.getByRole('dialog', { name: '棋手卡' }).getByRole('columnheader', { name: zh.rpChange })).toHaveCount(0);
});
