// The player card, the check lists and the statistics (S06, sections 4 to 8).
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event, open } from './event';
import { at, fx } from './fx';

const card = (page: Page) => page.getByRole('dialog', { name: '棋手卡' });
const ranking = (page: Page) => page.getByRole('tab', { name: '排名' }).click();
const segment = (page: Page, name: string) => page.locator('.toolbar').getByRole('button', { name, exact: true }).click();
const lists = async (page: Page, name: string) => {
  await page.getByRole('button', { name: '列表 ▾' }).click();
  await page.getByRole('menuitem', { name, exact: true }).click();
};

test('S06-T08 PageDown on a card goes to the next player by rank, PageUp back', async ({ page }) => {
  const made = await fx(at(9));
  const t = made.send('load', { all: made.saved() })[0];
  const name = (place: number) => t.players[t.standings[place].number - 1].name;
  await open(page, made);
  await ranking(page);
  await page.locator(`tr[data-player="${t.standings[1].number}"] td`).nth(1).click();
  await page.keyboard.press('ControlOrMeta+i');
  await expect(card(page).getByRole('heading')).toContainText(name(1));
  await page.keyboard.press('PageDown');
  await expect(card(page).getByRole('heading')).toContainText(name(2));
  await expect(card(page)).toContainText('当前第 3 名');
  await page.keyboard.press('PageUp');
  await page.keyboard.press('PageUp');
  await expect(card(page).getByRole('heading')).toContainText(name(0));
  await expect(card(page).getByRole('button', { name: '上一个' })).toBeDisabled();
  await card(page).getByRole('button', { name: '下一个' }).click();
  await expect(card(page).getByRole('heading')).toContainText(name(1));
  await page.keyboard.press('Escape');
  await expect(card(page)).toHaveCount(0);
});

test('S06 the card says number, rounds, opponents, average, performance and colours', async ({ page }) => {
  const made = await fx(at(9));
  const t = made.send('load', { all: made.saved() })[0];
  await open(page, made);
  await ranking(page);
  const first = t.standings[0].number;
  await segment(page, '棋手卡');
  await expect(card(page)).toContainText(`起始号 ${first}`);
  await expect(card(page).getByRole('heading')).toHaveText(`棋手卡 · ${t.players[first - 1].name} (CHN, ${t.players[first - 1].rating})`);
  await expect(card(page).locator('thead th')).toHaveText(['轮次', '台次', '执色', '对手', '等级分', '结果', '对手积分', '增减（预估）']);
  await expect(card(page).locator('tbody tr')).toHaveCount(9);
  const board = t.rounds[0].boards.findIndex((b) => b.white === first || b.black === first);
  const game = t.rounds[0].boards[board];
  const other = game.white === first ? game.black : game.white;
  const points = t.standings.find((s) => s.number === other)!.points;
  await expect(card(page).locator('tbody tr').first().locator('td')).toHaveText([
    '1', String(board + 1), game.white === first ? '白' : '黑', `${other} ${t.players[other - 1].name}`, String(t.players[other - 1].rating ?? '—'),
    /.+/, String(points), /.+/,
  ]);
  await expect(card(page).locator('.summary:not(.estimate)')).toHaveText(/^平均对手等级分 \d+ · 表现分 \d+ · 颜色 [WB-]{9}$/);
  // Printing takes this player alone, and comes back to the card.
  await card(page).getByRole('button', { name: '打印' }).click();
  await expect(page.getByLabel('分类')).toHaveValue(`player:${first}`);
});

test('S06 the lists menu opens the crosstable, a card, the statistics and the four check lists', async ({ page }) => {
  const t = structuredClone(at(5)) as Tournament;
  t.rounds[4].boards[2].result = null;
  await open(page, await fx(t));
  await lists(page, '交叉表');
  await expect(page.locator('table.cross')).toBeVisible();
  await segment(page, '排名');
  await expect(page.locator('table.cross')).toHaveCount(0);
  await lists(page, '统计');
  await expect(page.locator('.statistics')).toBeVisible();
  await lists(page, '棋手卡');
  await expect(card(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '列表 ▾' }).click();
  await expect(page.getByRole('group', { name: '核对清单' }).getByRole('menuitem')).toHaveText(['对阵表（按姓名）', '成绩核对表', '未录清单', '状态清单']);
});

const paper = (page: Page) => page.getByRole('dialog', { name: '打印与导出' }).locator('iframe').contentFrame();

test('S06-T09 150 players by name come in two columns', async ({ page }) => {
  await open(page, await event(1, 150));
  await lists(page, '对阵表（按姓名）');
  const halves = paper(page).locator('.columns.c2').first().locator('> *');
  await expect(halves).toHaveCount(2);
  const [left, right] = [await halves.nth(0).boundingBox(), await halves.nth(1).boundingBox()];
  expect(right!.x).toBeGreaterThanOrEqual(left!.x + left!.width);
  expect(right!.y).toBeCloseTo(left!.y, 0);
});

test('S06 a check list with nothing on it says so', async ({ page }) => {
  await open(page, await fx(at(5)));
  await lists(page, '未录清单');
  await expect(paper(page).locator('p.empty')).toHaveText('没有未录成绩的对局。');
  await page.keyboard.press('Escape');
  await lists(page, '状态清单');
  await expect(paper(page).locator('p.empty')).toHaveText('本轮没有轮空、请假、缺席或退赛的棋手。');
});

test('S06 the check lists: blank results, games without one, and who sits out', async () => {
  const t = structuredClone(at(4)) as Tournament;
  const made = await fx(t);
  const rest = Array.from({ length: 36 }, (_, i) => i + 5);
  const boards = rest.flatMap((n, i) => (i % 2 ? [] : [[n, rest[i + 1]]]));
  made.send('pair_by_hand', { index: 0, boards, byes: [[1, 'half'], [2, 'zero'], [3, 'full'], [4, 'pairing']] });
  boards.slice(2).forEach((_, i) => made.set(5, i + 3, 'whiteWins'));
  const table = (list: string) => JSON.parse(made.send<{ text: string }>('report', { index: 0, request: { items: [{ list, round: 5 }] }, format: 'json' }).text)[0];
  const check = table('resultCheck');
  expect(check.rows).toHaveLength(18);
  const at4 = check.columns.findIndex((c: { key: string }) => c.key === 'result');
  expect(JSON.stringify(check.rows.map((r: unknown[]) => r[at4]))).not.toMatch(/[01½]/);
  expect(table('missingResults').rows).toHaveLength(2);
  expect(table('roundStatus').rows).toHaveLength(4);
});

test('S06 statistics: shares, results, forfeits, and each round’s completion, pairing time and changes', async ({ page }) => {
  const t = structuredClone(at(5)) as Tournament;
  t.rounds[4].boards[0].result = null;
  t.rounds[3].boards[0].result = 'whiteForfeitWin';
  const made = await fx(t);
  await open(page, made, { [`pairingTimes:${t.name}`]: '{"5":1234}' });
  await ranking(page);
  await segment(page, '统计');
  const all = t.rounds.flatMap((r) => r.boards.map((b) => b.result));
  const whites = all.filter((r) => r === 'whiteWins').length;
  const games = all.filter((r) => r && !r.includes('orfeit')).length;
  const fact = (name: string) => page.locator('.statistics dl > div').filter({ has: page.locator('dt', { hasText: new RegExp(`^${name}$`) }) }).locator('dd');
  await expect(fact('白胜')).toHaveText(`${whites} · ${((whites * 100) / games).toFixed(1)}%`);
  await expect(page.locator('.statistics tbody tr').last().locator('td')).toHaveText(['5', '19 / 20 · 95.0%', '1.23 秒', '0']);
  await expect(page.locator('.statistics tbody tr').first().locator('td').nth(2)).toHaveText('—');
});

test('S06 before a round is finished the statistics only say who takes part', async ({ page }) => {
  await open(page, await event(1));
  await ranking(page);
  await segment(page, '统计');
  await expect(page.locator('.statistics')).toContainText('棋手数10');
  await expect(page.locator('.statistics table')).toHaveCount(0);
  await expect(page.locator('.statistics')).not.toContainText('白胜');
});
