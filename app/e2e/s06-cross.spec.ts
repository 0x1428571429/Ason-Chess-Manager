// The crosstable (S06, section 3).
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { crossText, cells } from '../src/lib/cells';
import { event, open } from './event';
import { at, fx } from './fx';

/** After round 5, with one of everything: 20 v its opponent forfeited, 1 absent
 *  for half a point, 2 for none, 3 with the bye. */
async function mixed() {
  const t = structuredClone(at(4)) as Tournament;
  const made = await fx(t);
  const rest = Array.from({ length: 37 }, (_, i) => i + 4);
  const boards = rest.slice(1, 37).flatMap((n, i, all) => (i % 2 ? [] : [[n, all[i + 1]]]));
  made.send('pair_by_hand', { index: 0, boards, byes: [[1, 'half'], [2, 'zero'], [3, 'full'], [4, 'pairing']] });
  boards.forEach((_, i) => made.set(5, i + 1, i === 0 ? 'whiteForfeitWin' : i === 1 ? 'draw' : 'whiteWins'));
  return made;
}
type Made = Parameters<typeof open>[1];
async function cross(page: Page, made: Made, stored?: Record<string, string>) {
  await open(page, made, stored);
  await page.getByRole('tab', { name: '排名' }).click();
  await page.getByRole('button', { name: '交叉表', exact: true }).click();
}
const row = (page: Page, number: number) => page.locator('table.cross tbody tr').filter({ has: page.locator('td:nth-child(2)', { hasText: new RegExp(`^${number}$`) }) });
const inRound = (page: Page, number: number, round: number) => row(page, number).locator('td').nth(3 + round);

test('S06-T06 a bye shows -1, a win by forfeit +, and an absence h½ or z0', async ({ page }) => {
  await cross(page, await mixed());
  await expect(inRound(page, 4, 5)).toHaveText('-1');
  await expect(inRound(page, 5, 5)).toHaveText('+');
  await expect(inRound(page, 6, 5)).toHaveText('-');
  await expect(inRound(page, 1, 5)).toHaveText('h½');
  await expect(inRound(page, 2, 5)).toHaveText('z0');
  await expect(inRound(page, 3, 5)).toHaveText('f1');
});

test('S06 opponents go by their place, or by starting number, and colours by letter', async ({ page }) => {
  await cross(page, await mixed());
  const place = async (number: number) => (await row(page, number).locator('td').first().textContent())!;
  await expect(inRound(page, 7, 5)).toHaveText(`${await place(8)}w½`);
  await expect(inRound(page, 8, 5)).toHaveText(`${await place(7)}b½`);
  await page.getByRole('combobox', { name: '对手号' }).selectOption('start');
  await expect(inRound(page, 7, 5)).toHaveText('8w½');
  await page.getByRole('checkbox', { name: '颜色写成白/黑' }).check();
  await expect(inRound(page, 7, 5)).toHaveText('8白½');
});

test('S06-T07 a cell says which game it is and leads to its line in the entry', async ({ page }) => {
  const made = await mixed();
  await cross(page, made);
  const t = (made.saved() as { players: { name: string; rating: number }[] }[])[0];
  const cell = inRound(page, 7, 5).getByRole('button');
  await expect(cell).toHaveAttribute('title', `第 5 轮 · 白 · 对 ${t.players[7].name} (${t.players[7].rating}) · 和`);
  await cell.click();
  const entry = page.getByRole('dialog', { name: '录成绩' });
  await expect(entry.locator('h2')).toHaveText('第 5 轮');
  await expect(entry.locator('.game.current')).toHaveCount(1);
  await expect(entry.locator('.game.current')).toContainText(t.players[6].name);
});

test('S06 the round chosen is the one of the ranking', async ({ page }) => {
  await cross(page, await mixed());
  await page.locator('select[name=after]').selectOption('2');
  await expect(row(page, 7).locator('td')).toHaveCount(await page.locator('table.cross th').count());
  const narrow = await page.locator('table.cross th').count();
  await page.locator('select[name=after]').selectOption('5');
  await expect(page.locator('table.cross th')).toHaveCount(narrow + 3);
  await page.locator('.toolbar').getByRole('button', { name: '排名', exact: true }).click();
  await expect(page.locator('select[name=after]')).toHaveValue('5');
});

test('S06 before any result: the head of the table and one line', async ({ page }) => {
  await cross(page, await event(1));
  await expect(page.locator('table.cross th').first()).toBeVisible();
  await expect(page.locator('.wide .hint')).toHaveText('还没有成绩');
});

test('S06 a double round robin splits each cell, colour aside', async ({ page }) => {
  const made = await event(3, 4, 3, undefined, 'roundRobin');
  for (let board = 1; board <= 2; board++) made.set(3, board, 'draw');
  const t = made.saved()[0] as Tournament;
  t.cycles = 2;
  t.roundsPlanned = 6;
  await cross(page, await fx(t));
  await expect(page.locator('td.self')).toHaveText(['×', '×', '×', '×']);
  await expect(page.locator('tbody tr').first().locator('.halves').first().locator('> span')).toHaveCount(2);
  await expect(page.locator('table.cross th').last()).toHaveText('名次');
});

test('S06 the names stay in view while the rounds scroll', async ({ page }) => {
  await page.setViewportSize({ width: 700, height: 700 });
  await cross(page, await fx(at(9)));
  const name = page.locator('table.cross tbody td.held-column').first();
  await page.locator('.wide').evaluate((e) => { e.scrollLeft = e.scrollWidth; });
  const [box, frame] = [await name.boundingBox(), await page.locator('.wide').boundingBox()];
  expect(Math.abs(box!.x - frame!.x)).toBeLessThan(2);
});

test('S06 of 2000 players only the lines in view are drawn', async ({ page }) => {
  const made = await event(0, 2000);
  made.send('pair_by_hand', { index: 0, boards: Array.from({ length: 1000 }, (_, i) => [i + 1, i + 1001]), byes: [] });
  for (const board of [1, 2]) made.set(1, board, 'draw');
  await cross(page, made);
  const lines = page.locator('table.cross tbody tr:not([aria-hidden])');
  expect(await lines.count()).toBeLessThan(80);
  await page.locator('.wide').evaluate((e) => { e.scrollTop = e.scrollHeight; });
  await expect(lines.last().locator('td').first()).toHaveText('2000');
});

test('S06 paper and screen write every cell alike', async () => {
  const made = await mixed();
  const t = made.saved()[0] as Tournament;
  const all = made.send<Tournament[]>('load', { all: [t] });
  const shown = all[0];
  const line = new Map(shown.standings.map((s, i) => [s.number, i + 1]));
  const table = cells(shown);
  const { text } = made.send<{ text: string }>('report', { index: 0, request: { items: [{ list: 'crossTable', round: 5 }] }, format: 'json' });
  const [paper] = JSON.parse(text) as { columns: { key: string }[]; rows: (string | number)[][] }[];
  const from = paper.columns.findIndex((c) => c.key === 'round1');
  expect(paper.rows).toHaveLength(40);
  shown.standings.forEach((s, i) => {
    const screen = table[s.number - 1].slice(0, 5).map((c) => crossText(c, c.opponent === null ? 0 : line.get(c.opponent)!, shown));
    expect(paper.rows[i].slice(from, from + 5)).toEqual(screen);
  });
});
