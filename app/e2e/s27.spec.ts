// S27: why a round was paired as it was, in the window. Invented players only.
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event, open } from './event';
import { at, fx } from './fx';

type Made = Awaited<ReturnType<typeof fx>>;
const stored = (made: Pick<Made, 'saved'>) => made.saved()[0] as Tournament;
const explain = (page: Page) => page.getByRole('alertdialog');
const seat = (page: Page, board: number, side: 'w' | 'b') => page.locator(`[data-seat="${board}-${side}"]`);
const consent = { force: false, reason: '', at: '2026-01-01 10:00' };

/** FX-02 with round 6 paired, open in the window. */
async function sixth(page: Page, change?: (made: Made) => void) {
  const made = await fx(at(5), { next: true });
  change?.(made);
  await open(page, made);
  return made;
}

/** The window of one board, asked for with E. */
async function why(page: Page, board: number) {
  await seat(page, board, 'w').focus();
  await page.keyboard.press('e');
  await expect(explain(page)).toBeVisible();
}

async function ask(page: Page, other: number) {
  await explain(page).getByRole('button', { name: '为什么不是…' }).click();
  await explain(page).getByRole('combobox').selectOption(String(other));
}

test('S27 T06: E opens the explanation and Esc closes it', async ({ page }) => {
  await sixth(page);
  await why(page, 0);
  await expect(explain(page)).toHaveAccessibleName(/^第 6 轮 · 第 1 台：.+（白）– .+（黑）$/);
  await expect(explain(page)).toContainText('分组');
  await expect(explain(page)).toContainText('执白：');
  await page.keyboard.press('Escape');
  await expect(explain(page)).toHaveCount(0);
  await seat(page, 0, 'b').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '为什么这样配' }).click();
  await explain(page).getByRole('button', { name: '关闭' }).click();
  await expect(explain(page)).toHaveCount(0);
});

test('S07-N04: one absent from round 1 is told the colours follow the draw', async ({ page }) => {
  const start = structuredClone(at(0));
  start.players[0].name = '张三';
  const made = await fx(start);
  made.send('set_absences', { index: 0, number: 1, changes: [[1, 'zero']], note: '', overrule: false });
  made.send('pair', { index: 0 });
  (made.saved()[0] as Tournament).rounds[0].boards.forEach((_, board) => made.send('set_result', { index: 0, round: 0, board, result: 'whiteWins' }));
  made.send('pair', { index: 0 });
  await open(page, made);
  const second = (made.saved()[0] as Tournament).rounds[1].boards;
  const board = second.findIndex((b) => b.white === 1 || b.black === 1);
  await why(page, board);
  await expect(explain(page)).toContainText('张三：第 1 轮缺席，无颜色记录，按初始颜色抽签结果分配');
});

test('S27-E01: two who met in round 3 are answered with that round', async ({ page }) => {
  const made = await sixth(page);
  const t = stored(made);
  const white = t.rounds[5].boards[0].white;
  const game = t.rounds[2].boards.find((b) => b.white === white || b.black === white)!;
  await why(page, 0);
  await ask(page, game.white === white ? game.black : game.white);
  await expect(explain(page).getByRole('status')).toHaveText('两人已在第 3 轮相遇（绝对条件）。');
  expect(stored(made).rounds).toEqual(t.rounds);
});

test('S27-N01: a pairing that would float two says how many and on which criterion', async ({ page }) => {
  const made = await event(2, 8, 3);
  await open(page, made);
  const t = made.saved()[0] as unknown as Tournament;
  const [first] = t.rounds[1].boards;
  const before = t.rounds[0].boards.find((b) => b.white === first.white || b.black === first.white)!;
  // Round 1 was all White wins, so the second board of round 2 to ask about
  // is someone on the other score whom the winner has not met.
  const winners = new Set(t.rounds[0].boards.map((b) => b.white));
  const other = [1, 2, 3, 4, 5, 6, 7, 8].find((n) => winners.has(n) !== winners.has(first.white) && n !== before.white && n !== before.black)!;
  await why(page, 0);
  await ask(page, other);
  await expect(explain(page).getByRole('status')).toHaveText('这样配会让 2 人浮动，当前配对只有 0 人（质量条件 C6 更差）。');
});

test('S27-N02: a pairing just as good gives way to the order of the numbers', async ({ page }) => {
  const made = await sixth(page);
  const { boards } = stored(made).rounds[5];
  let found: [number, number] | undefined;
  for (const [board, game] of boards.entries()) {
    const other = Array.from({ length: 40 }, (_, i) => i + 1).find((x) => x !== game.white && x !== game.black
      && made.send<{ kind: string }>('pairing_why_not', { index: 0, round: 6, player: game.white, other: x }).kind === 'equal');
    if (other) { found = [board, other]; break; }
  }
  await why(page, found![0]);
  await ask(page, found![1]);
  await expect(explain(page).getByRole('status')).toHaveText('这样配同样合法且同样好，当前配对按编号顺序优先。');
});

test('S27-N03: a board changed by hand names the engine\'s game', async ({ page }) => {
  let engine = { white: 0, black: 0 };
  await sixth(page, (made) => {
    const [one, two] = stored(made).rounds[5].boards;
    engine = one;
    made.send('adjust', { index: 0, round: 6, op: { op: 'swap', a: one.black, b: two.black }, consent: { ...consent, force: true, reason: '现场调整对手' } });
  });
  await why(page, 0);
  await expect(explain(page)).toContainText(`这一台经过手工调整，引擎原配为 ${engine.white} – ${engine.black}。`);
});

test('S27-E02: a round with no record says so, and works one out when asked', async ({ page }) => {
  const made = await fx({ ...at(5), desk: { ...at(5).desk, traces: {} } });
  await open(page, made);
  const before = stored(made).rounds;
  await why(page, 0);
  await expect(explain(page)).toContainText('这一轮不是由本软件编排的，没有配对记录。');
  await explain(page).getByRole('button', { name: '用引擎重算说明' }).click();
  await expect(explain(page)).toContainText('分组');
  await expect(explain(page)).not.toContainText('没有配对记录');
  expect(stored(made).rounds).toEqual(before);
});

/** Round 6 with board 1 and the board of one White has met taken apart. */
async function taken(page: Page) {
  let pair = { white: 0, black: 0, met: 0, round: 0 };
  const made = await sixth(page, (core) => {
    const t = stored(core);
    const [first, ...rest] = t.rounds[5].boards;
    const earlier = t.rounds.slice(0, 5).flatMap((r, i) => r.boards.map((b) => ({ ...b, round: i + 1 })))
      .filter((b) => b.white === first.white || b.black === first.white).map((b) => ({ met: b.white === first.white ? b.black : b.white, round: b.round }));
    const where = rest.findIndex((b) => earlier.some((e) => e.met === b.white || e.met === b.black)) + 1;
    const other = t.rounds[5].boards[where];
    const before = earlier.find((e) => e.met === other.white || e.met === other.black)!;
    pair = { white: first.white, black: first.black, ...before };
    core.send('adjust', { index: 0, round: 6, op: { op: 'unpair', board: where }, consent });
    core.send('adjust', { index: 0, round: 6, op: { op: 'unpair', board: 0 }, consent });
  });
  const waiting = page.getByRole('complementary');
  await waiting.getByRole('checkbox', { name: new RegExp(`^${pair.white}\\. `) }).check();
  return { made, ...pair, list: page.locator('.candidates') };
}

test('S27 T-R2-10: the engine\'s opponent leads the candidates with 100%', async ({ page }) => {
  const { black, list } = await taken(page);
  const first = list.locator('tbody tr').first();
  await expect(first.locator('td').first()).toContainText(`${black}. `);
  await expect(first.locator('td').nth(1)).toHaveText('100%');
});

test('S27 T-R2-11: one already met is last, grey, and pairing them asks first', async ({ page }) => {
  const { made, met, round, list } = await taken(page);
  const last = list.locator('tbody tr').last();
  await expect(last).toHaveClass('barred');
  await expect(last).toContainText(`第 ${round} 轮`);
  const before = stored(made).rounds;
  await last.getByRole('button', { name: new RegExp(`^${met}\\. `) }).click();
  await expect(page.getByRole('alertdialog')).toBeVisible();
  await page.keyboard.press('Escape');
  expect(stored(made).rounds).toEqual(before);
});

test('S27-N04: the header of the rest explains itself and the met column says no', async ({ page }) => {
  const { list } = await taken(page);
  await expect(list.getByRole('columnheader', { name: '剩余可编' })).toHaveAttribute('title', '这两人配对后，本轮其余选手按规则还能否编出来');
  await expect(list.locator('tbody tr').first().locator('td').nth(4)).toHaveText('否');
});

test('S27: a round that relaxed a condition says how many, and which', async ({ page }) => {
  const t = at(5);
  t.desk.traces = { ...t.desk.traces, 5: { ...(t.desk.traces?.['5'] as object), criteriaRelaxed: ['C12'] } };
  await open(page, await fx(t));
  await expect(page.getByText('本轮放宽了 1 条条件')).toBeVisible();
  await page.getByRole('button', { name: '查看' }).click();
  await expect(explain(page)).toContainText('C12：有人的颜色偏好未满足');
});
