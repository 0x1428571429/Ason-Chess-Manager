// S23: PGN game scores, imported, shown and exported.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';
import { open } from './event';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));

// Invented names, none of which reads "Wang Wei" or "Li Si".
const NAMES = [...'张赵周吴郑钱孙冯陈褚'].flatMap((surname) => [...'三五六七'].map((given) => surname + given));

/** 40 players, four rounds played and the fifth paired. */
async function chinese() {
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: [] });
  send('create', { name: 'T', system: 'swiss', rounds: 9 });
  let all = send('add_players', { index: 0, text: NAMES.map((n, i) => `${n}, ${2400 - 20 * i}`).join('\n') });
  for (let round = 0; round < 5; round++) {
    all = send('pair', { index: 0 });
    if (round < 4) all[0].rounds[round].boards.forEach((_, board) => send('set_result', { index: 0, round, board, result: 'whiteWins' }));
  }
  send('set_result', { index: 0, round: 4, board: 11, result: 'draw' });
  const boards = all[0].rounds[4].boards;
  return {
    core: send,
    set: () => [] as Tournament[],
    saved: () => send<object[]>('save'),
    /** White's and black's names on a table of round 5. */
    at: (table: number) => [all[0].players[boards[table - 1].white - 1].name, all[0].players[boards[table - 1].black - 1].name] as const,
  };
}

const game = (white: string, black: string, moves: string, result = '*', round = '5') =>
  `[Round "${round}"]\n[White "${white}"]\n[Black "${black}"]\n[Result "${result}"]\n\n${moves} ${result}\n`;

const dialog = (page: Page) => page.getByRole('dialog', { name: '导入 PGN' });

async function choose(page: Page, text: string) {
  await page.getByRole('button', { name: '导入 PGN…' }).click();
  await dialog(page).locator('input[type=file]').setInputFiles({ name: 'games.pgn', mimeType: 'application/x-chess-pgn', buffer: Buffer.from(text) });
}

const table = (page: Page, n: number) => page.locator('tbody tr').filter({ has: page.locator(`td:first-child:text-is("${n}")`) });

test('T-C-157 and T04: the five diagnoses word for word, and no recorded result changes', async ({ page }) => {
  const made = await chinese();
  const [w1, b1] = made.at(1);
  const [w12, b12] = made.at(12);
  const [w3, b3] = made.at(3);
  const [w4, b4] = made.at(4);
  // Twenty-two quiet moves, then a capture that is not there.
  const shuffle = Array.from({ length: 22 }, (_, i) => `${i + 1}. ${i % 2 ? 'Ng1 Ng8' : 'Nf3 Nf6'}`).join(' ');
  await open(page, made);
  const results = () => page.locator('tbody select').evaluateAll((all) => all.map((s) => (s as HTMLSelectElement).value));
  const before = await results();
  await choose(page, [
    game(b1, w1, '1. e4 e5'),
    game(w12, b12, '1. d4 d5', '1-0'),
    game(w3, b3, '1. c4 c5', '*', '4'),
    game('Wang Wei', 'Li Si', '1. e4 e5'),
    game(w4, b4, `${shuffle} 23. Nxe5`),
  ].join('\n'));
  const said = dialog(page);
  for (const message of [
    `第 5 轮 ${w1}–${b1}：PGN 里${w1}执黑，对阵表里${w1}执白。`,
    '第 5 轮第 12 台：PGN 结果 1-0，登记的成绩 ½-½。',
    'PGN 写的是第 4 轮，但这两人在第 5 轮相遇。',
    '找不到对应的对局：白方 Wang Wei，黑方 Li Si。',
    '第 23 步白方 Nxe5 不合法。',
  ]) await expect(said.getByText(message, { exact: true })).toBeVisible();
  await expect(said.getByText('第 23 步白方 Nxe5 不合法。')).toHaveClass(/error/);
  await expect(said.getByRole('status')).toHaveText('匹配 4 · 未匹配 1 · 结果不一致 1');
  await expect(said.getByRole('radio', { name: '保留录入' })).toBeChecked();
  // Only the game whose result differs goes in without the arbiter saying more.
  await said.getByRole('button', { name: '导入 1 局' }).click();
  await expect(said).toBeHidden();

  await expect(table(page, 12).getByRole('img', { name: '棋谱结果 1-0 与录入成绩 ½-½ 不一致' })).toBeVisible();
  await expect(table(page, 12).locator('select')).toHaveValue('draw');
  await expect(page.getByRole('button', { name: '查看棋谱' })).toHaveCount(1);
  expect(await results()).toEqual(before);
});

test('S23-T07: the viewer steps with the arrows, Home and End', async ({ page }) => {
  const made = await chinese();
  const [w, b] = made.at(1);
  await open(page, made);
  await choose(page, game(w, b, '1. e4 {king pawn} e5 2. Nf3 Nc6'));
  await dialog(page).getByRole('button', { name: '导入 1 局' }).click();
  await page.getByRole('button', { name: '查看棋谱' }).click();
  const viewer = page.getByRole('dialog', { name: '查看棋谱' });
  const on = (square: string) => viewer.locator(`[data-square=${square}]`);
  const shows = async (e2: string, e4: string, c6: string) => {
    await expect(on('e2')).toHaveAttribute('data-piece', e2);
    await expect(on('e4')).toHaveAttribute('data-piece', e4);
    await expect(on('c6')).toHaveAttribute('data-piece', c6);
  };
  await expect(viewer.getByText('king pawn')).toBeVisible();
  await shows('P', '', '');
  await page.keyboard.press('ArrowRight');
  await shows('', 'P', '');
  await page.keyboard.press('End');
  await shows('', 'P', 'n');
  await page.keyboard.press('ArrowLeft');
  await shows('', 'P', '');
  await page.keyboard.press('Home');
  await shows('P', '', '');
  await page.keyboard.press('ArrowLeft');
  await shows('P', '', '');
  // The page behind stays where it was: the app's own shortcuts wait.
  await page.keyboard.press('F7');
  await expect(page.getByRole('dialog', { name: '录成绩' })).toHaveCount(0);
  await viewer.getByRole('button', { name: '关闭' }).click();
  await expect(viewer).toBeHidden();
});

test('T04: “改为棋谱” changes the recorded result only when chosen', async ({ page }) => {
  const made = await chinese();
  const [w, b] = made.at(12);
  await open(page, made);
  await choose(page, game(w, b, '1. d4 d5', '1-0'));
  await dialog(page).getByRole('radio', { name: '改为棋谱' }).check();
  await dialog(page).getByRole('button', { name: '导入 1 局' }).click();
  await expect(table(page, 12).locator('select')).toHaveValue('whiteWins');
  await expect(table(page, 12).getByRole('img')).toHaveCount(0);
});

test('taking the score’s result in an earlier round asks first', async ({ page }) => {
  const made = await chinese();
  const [all] = made.saved() as [{ players: { name: string }[]; rounds: { boards: { white: number; black: number }[] }[] }];
  const first = all.rounds[0].boards[0];
  await open(page, made);
  await page.getByRole('tab', { name: '设置' }).click();
  await choose(page, game(all.players[first.white - 1].name, all.players[first.black - 1].name, '1. e4 e5', '0-1', '1'));
  await dialog(page).getByRole('radio', { name: '改为棋谱' }).check();
  await dialog(page).getByRole('button', { name: '导入 1 局' }).click();
  const asked = page.getByRole('button', { name: '修改', exact: true });
  await expect(asked).toBeVisible();
  await asked.click();
  await expect(dialog(page)).toBeHidden();
  await page.getByRole('tab', { name: '对阵' }).click();
  await page.getByRole('button', { name: '第 1 轮', exact: true }).click();
  await expect(table(page, 1).locator('select')).toHaveValue('blackWins');
});

test('the results page shows an imported score and saves it', async ({ page }) => {
  const made = await chinese();
  const [w, b] = made.at(1);
  made.core('pgn_import', { index: 0, text: game(w, b, '1. e4 e5', '1-0'), options: {} });
  const { text: html } = made.core<{ text: string }>('export', { index: 0, kind: 'page' });
  await page.setContent(html);
  await page.getByRole('button', { name: 'Game 1' }).click();
  await expect(page.locator('[data-square=e2]')).toHaveAttribute('data-piece', 'P');
  await page.keyboard.press('End');
  await expect(page.locator('[data-square=e5]')).toHaveAttribute('data-piece', 'p');
  const saved = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download PGN' }).click();
  const text = readFileSync(await (await saved).path(), 'utf8');
  expect(text).toContain('1. e4 e5 1-0');
  expect(text).toContain(`[White "${w}"]`);
});
