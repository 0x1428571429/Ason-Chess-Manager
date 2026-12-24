// S23 「测试明细（12-24 自查补全）」: the [W] half of E01 and E02. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import { at, json, openFx } from './fx';

const golden = readFileSync(new URL('../../tests/golden/s23-fx08-r5.pgn', import.meta.url), 'utf8');
/** The golden score of a table of round 5. */
const scoreOf = (table: number) => golden.split(/(?=\[Round )/).find((game) => game.startsWith(`[Round "5.${table}"]`))!;

/** FX-08@R5 as crates/core/tests/s23_detail.rs makes it. */
function event() {
  const made = at(5);
  const names = json('FX-08').players;
  made.players = made.players.map((p, i) => ({ ...p, name: names[i]!.name, latinName: names[i]!.latinName }));
  const boards = made.rounds[4]!.boards;
  const game = boards.find((b) => b.white === 1 || b.black === 1)!;
  for (const [number, name] of [[game.white, '张三'], [game.black, '李四']] as const) {
    const from = made.players.findIndex((p) => p.name === name);
    const [a, b] = [made.players[from]!, made.players[number - 1]!];
    made.players[from] = { ...a, name: b.name, latinName: b.latinName };
    made.players[number - 1] = { ...b, name: a.name, latinName: a.latinName };
  }
  boards[11]!.result = 'draw';
  return { made, table: boards.indexOf(game) + 1 };
}

const dialog = (page: Page) => page.getByRole('dialog', { name: '导入 PGN' });
async function give(page: Page, text: string) {
  await page.getByRole('button', { name: '导入 PGN…' }).click();
  await dialog(page).locator('input[type=file]').setInputFiles({ name: 'games.pgn', mimeType: 'application/x-chess-pgn', buffer: Buffer.from(text) });
}

test('S23-E01: a score with the colours the other way round says who has which', async ({ page }) => {
  const { made, table } = event();
  await openFx(page, made);
  await give(page, scoreOf(table).replace('White "张三"', 'White "x"').replace('Black "李四"', 'Black "张三"').replace('White "x"', 'White "李四"'));
  await expect(dialog(page).getByText('第 5 轮 张三–李四：PGN 里张三执黑，对阵表里张三执白。', { exact: true })).toBeVisible();
});

test('S23-E02: a result that differs is told and the recorded one kept', async ({ page }) => {
  await openFx(page, event().made);
  await give(page, scoreOf(12).replaceAll('1/2-1/2', '1-0'));
  await expect(dialog(page).getByText('第 5 轮第 12 台：PGN 结果 1-0，登记的成绩 ½-½。', { exact: true })).toBeVisible();
  await dialog(page).getByRole('button', { name: '导入 1 局' }).click();
  await expect(dialog(page)).toBeHidden();
  await expect(page.locator('tbody tr').filter({ has: page.locator('td:first-child:text-is("12")') }).locator('select')).toHaveValue('draw');
});
