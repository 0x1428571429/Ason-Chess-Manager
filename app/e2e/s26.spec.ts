// S26: the cycle of a round in the window — the states, the status bar and the
// step bar. Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { confirmPair, entry, event, f7, open } from './event';
import { at, fx } from './fx';

const status = (page: Page) => page.locator('.statusbar-text');
const steps = (page: Page) => page.getByRole('navigation', { name: '本轮进度' });
const label = (page: Page) => page.locator('.round-state').first();
const bar = (page: Page, key: string) => page.locator('.statusbar').getByRole('button', { name: key, exact: true });

/** FX-02 with round `k + 1` paired, nothing of it played. */
async function paired(page: Page, k: number) {
  const made = await fx(at(k), { next: true });
  await open(page, made);
  return made;
}

/** FX-02 with every board of round `k + 1` but the last recorded. */
async function oneLeft(page: Page, k: number) {
  const made = await fx(at(k), { next: true });
  const boards = made.send('save')[0] as unknown as { rounds: { boards: unknown[] }[] };
  const count = boards.rounds[k].boards.length;
  for (let board = 1; board < count; board++) made.set(k + 1, board, 'draw');
  await open(page, made);
  await f7(page);
  await page.keyboard.press('1');
  await page.keyboard.press('Escape');
  await expect(entry(page)).toHaveCount(0);
}

test('S26 T01: by default F6, F7 and F5 bring no window of their own', async ({ page }) => {
  await open(page, await fx(at(5)));
  await page.keyboard.press('F6');
  await confirmPair(page);
  // The one question about the standings not yet printed is older than S26.
  await page.getByRole('button', { name: '直接编排' }).click();
  await expect(label(page)).toHaveText('草稿');
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await f7(page);
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.keyboard.press('F5');
  await expect(page.getByRole('tab', { name: '排名' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
});

test('S26 T02: printing the pairing list for the first time publishes the draft', async ({ page }) => {
  await page.addInitScript(() => { window.print = () => {}; });
  await paired(page, 5);
  await expect(label(page)).toHaveText('草稿');
  await expect(status(page)).toHaveText('第 6 轮草稿待复核和发布');
  await bar(page, 'Ctrl+P').click();
  const center = page.getByRole('dialog', { name: '打印与导出' });
  await center.getByRole('button', { name: '打印', exact: true }).click();
  await expect(label(page)).toHaveText('已发布');
  await expect(label(page)).toHaveAttribute('title', /打印/);
});

test('S26 T05: with review required a draft is reviewed before it is published', async ({ page }) => {
  await paired(page, 5);
  await page.getByRole('tab', { name: '设置' }).click();
  const review = page.getByRole('checkbox', { name: '发布需复核' });
  await review.click();
  await expect(review).toBeChecked();
  await page.getByRole('tab', { name: '对阵' }).click();
  await page.getByRole('button', { name: '发布', exact: true }).click();
  await expect(page.getByText('发布前需要先复核通过。')).toBeVisible();
  await expect(label(page)).toHaveText('草稿');
  await page.getByRole('button', { name: '复核通过' }).click();
  await expect(label(page)).toHaveText('已复核');
  await page.getByRole('button', { name: '发布', exact: true }).click();
  await expect(label(page)).toHaveText('已发布');
});

test('S26 T06: swapping colours after publication asks for the reason of C.04.2 4.4', async ({ page }) => {
  // Round 2: turning a board round there breaks no colour rule.
  await paired(page, 1);
  await page.getByRole('button', { name: '发布', exact: true }).click();
  await expect(label(page)).toHaveText('已发布');
  await page.locator('[data-seat="0-w"]').press('c');
  await expect(page.getByRole('alertdialog', { name: '修改已发布对阵', exact: true })).toBeVisible();
});

test('S26 T08: the results step opens result entry', async ({ page }) => {
  await paired(page, 4);
  await steps(page).getByRole('link', { name: /录成绩/ }).click();
  await expect(entry(page)).toBeVisible();
});

test('S26 T-R2-12: a round walks through its states, said at the bottom', async ({ page }) => {
  const made = await event(0, 8, 3);
  made.send('set_round_options', { index: 0, reviewBeforePublish: true, publicExplanations: false });
  await open(page, made);
  await expect(status(page)).toHaveText('第 1 轮还没编排（F6）');
  await bar(page, 'F6').click();
  await confirmPair(page);
  await expect(status(page)).toHaveText('第 1 轮草稿待复核和发布');
  await page.getByRole('button', { name: '复核通过' }).click();
  await expect(status(page)).toHaveText('第 1 轮已复核，待发布');
  await page.getByRole('button', { name: '发布', exact: true }).click();
  await expect(status(page)).toHaveText('第 1 轮还有 4 台没录成绩（F7）');
  await bar(page, 'F7').click();
  await expect(entry(page)).toBeVisible();
  for (let board = 0; board < 4; board++) await page.keyboard.press('1');
  await page.keyboard.press('Escape');
  await expect(status(page)).toHaveText('第 1 轮已全部录入，可以编排第 2 轮（F6）');
  await expect(label(page)).toHaveText('已完成');
});

test('S26-N01: the last result of round 5 says round 6 can be paired', async ({ page }) => {
  await oneLeft(page, 4);
  await expect(status(page)).toHaveText('第 5 轮已全部录入，可以编排第 6 轮（F6）');
});

test('S26-B01: after the last round there is no round 10 to pair', async ({ page }) => {
  await oneLeft(page, 8);
  await expect(status(page)).toHaveText('比赛已结束，可以出报告');
  await expect(page.locator('.statusbar')).not.toContainText('编排第 10 轮');
});
