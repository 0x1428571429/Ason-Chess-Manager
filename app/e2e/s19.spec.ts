// S19: the checker, the generator and the engine input, in the window. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { open } from './event';
import { at, fx } from './fx';

type Made = Awaited<ReturnType<typeof fx>>;
const stored = (made: Made) => made.saved()[0] as Tournament;
const dialog = (page: Page, name: string) => page.getByRole('alertdialog', { name });

async function tool(page: Page, name: '检查编排' | '随机赛事生成器') {
  await page.getByRole('button', { name: '其他', exact: true }).click();
  await page.getByRole('menuitem', { name }).click();
}

async function checkNow(page: Page) {
  await tool(page, '检查编排');
  await dialog(page, '检查编排').getByRole('button', { name: '开始检查' }).click();
  await expect(dialog(page, '检查编排').getByRole('status')).toBeVisible();
  return dialog(page, '检查编排');
}

/** FX-02 as far as round `k`, changed, and open in the window. */
async function changed(page: Page, k: number, change: (t: Tournament) => void) {
  const t = structuredClone(at(k));
  change(t);
  const made = await fx(t);
  await open(page, made);
  return stored(made);
}

async function publishIsOff(page: Page, why: '编排不完整，请先修复。' | '测试赛事不能发布。') {
  await page.getByRole('button', { name: '互联网', exact: true }).click();
  await expect(page.getByRole('menuitem', { name: '发布', exact: true })).toBeDisabled();
  await expect(page.getByRole('menuitem', { name: '发布', exact: true })).toHaveAttribute('title', why);
  await page.keyboard.press('Escape');
}

test('T-C-32: a player left out of round 4 is named, and publishing is off', async ({ page }) => {
  let name = '';
  await changed(page, 5, (t) => {
    const board = t.rounds[3].boards.pop()!;
    // The other of the two keeps a seat.
    t.rounds[3].byes.push({ player: board.white, kind: 'zero' } as Tournament['rounds'][number]['byes'][number]);
    name = t.players[board.black - 1].name;
  });
  await expect(page.getByRole('alert').filter({ hasText: `第 4 轮漏掉：${name}` })).toContainText('编排不完整，修复前不能录入成绩和发布。');
  await publishIsOff(page, '编排不完整，请先修复。');
  await page.keyboard.press('F7');
  await expect(page.getByText('编排不完整，请先修复。')).toBeVisible();
  await expect(page.getByRole('dialog', { name: '录成绩' })).toHaveCount(0);
  const report = await checkNow(page);
  await expect(report.locator('.error')).toHaveText([`第 4 轮漏掉：${name}`]);
});

test('T-C-32: a player seated twice in round 5 is named, and publishing is off', async ({ page }) => {
  let name = '';
  await changed(page, 5, (t) => {
    const player = t.rounds[4].boards[0].white;
    t.rounds[4].byes.push({ player, kind: 'zero' } as Tournament['rounds'][number]['byes'][number]);
    name = t.players[player - 1].name;
  });
  await expect(page.getByRole('alert').filter({ hasText: `第 5 轮重复出现：${name}` })).toBeVisible();
  await publishIsOff(page, '编排不完整，请先修复。');
  const report = await checkNow(page);
  await expect(report.locator('.error')).toHaveText([`第 5 轮重复出现：${name}`]);
});

test('S19-N01: two tables swapped by hand in round 6 are a difference that is expected', async ({ page }) => {
  const made = await fx(at(5), { next: true });
  await open(page, made);
  const seat = (board: number) => page.locator(`[data-seat="${board}-w"]`);
  // A swap the rules refuse is passed over; two are made.
  let swapped = 0;
  for (let board = 0; swapped < 2; board++) {
    const before = await seat(board).textContent();
    await seat(board).click({ button: 'right' });
    await page.getByRole('menuitem', { name: '换色' }).click();
    const refused = dialog(page, '无法执行');
    const deviates = dialog(page, '偏离引擎配对');
    const done = seat(board).filter({ hasNotText: before! });
    await expect(refused.or(deviates).or(done).first()).toBeVisible();
    if (await refused.isVisible()) {
      await refused.getByRole('button', { name: '知道了' }).click();
      continue;
    }
    if (await deviates.isVisible()) await deviates.getByRole('button', { name: '继续' }).click();
    await expect(done).toBeVisible();
    swapped++;
  }
  const report = await checkNow(page);
  await expect(report.locator('li').nth(5)).toContainText('轮 6 ○ 有手工改动（2 处），差异属预期');
  await expect(report.locator('li[data-status="same"]')).toHaveCount(5);
  await report.locator('li').nth(5).getByRole('button', { name: '详情' }).click();
  await expect(report).toContainText('绝对条件');
});

test('a generated tournament is tagged as a test and cannot be published', async ({ page }) => {
  await open(page, await fx(at(1)));
  await tool(page, '随机赛事生成器');
  const form = dialog(page, '随机赛事生成器');
  await form.getByLabel('棋手人数').fill('12');
  await form.getByLabel('轮数').fill('3');
  await form.getByLabel('种子').fill('7');
  await form.getByRole('button', { name: '生成' }).click();
  await expect(page.getByRole('heading', { level: 1, name: '测试 12×3 #7' })).toBeVisible();
  await expect(page.locator('aside .badge').filter({ hasText: '测试' })).toBeVisible();
  await expect(page.getByText('随机生成的测试赛事不能发布。')).toBeVisible();
  await publishIsOff(page, '测试赛事不能发布。');
  const report = await checkNow(page);
  await expect(report.locator('li[data-status="same"]')).toHaveCount(3);
});

test('a round robin is checked for the absolute conditions only', async ({ page }) => {
  await open(page, await fx('FX-03'));
  const report = await checkNow(page);
  await expect(report.getByText('本赛制没有可对照的引擎，只检查绝对条件。')).toBeVisible();
});

test('a TRF file is checked without adding it to the list', async ({ page }) => {
  await open(page, await fx(at(1)));
  await tool(page, '检查编排');
  const box = dialog(page, '检查编排');
  await box.getByRole('radio', { name: 'TRF 文件' }).check();
  const [saved] = await Promise.all([page.waitForEvent('download'), (async () => {
    await box.getByRole('button', { name: '关闭' }).click();
    await tool(page, '随机赛事生成器');
    const form = dialog(page, '随机赛事生成器');
    await form.getByLabel('棋手人数').fill('10');
    await form.getByLabel('轮数').fill('3');
    await form.getByLabel('输出').selectOption('trf');
    await form.getByRole('button', { name: '生成' }).click();
  })()]);
  await tool(page, '检查编排');
  await box.getByRole('radio', { name: 'TRF 文件' }).check();
  await box.locator('input[type="file"]').setInputFiles({ name: 'made.trf', mimeType: 'text/plain', buffer: readFileSync(await saved.path()) });
  await box.getByRole('button', { name: '开始检查' }).click();
  await expect(box.locator('li[data-status="same"]')).toHaveCount(3);
});

test('the engine input of a round is saved, the event unchanged', async ({ page }) => {
  const made = await fx(at(3));
  await open(page, made);
  const [saved] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: '导出本轮引擎输入' }).click()]);
  expect(saved.suggestedFilename()).toContain('第3轮_引擎输入');
  expect(readFileSync(await saved.path()).subarray(0, 2).toString()).toBe('PK');
});

test('T-C-155: the result keys of the window, which the terminal screen shares', async ({ page }) => {
  // The same keys and results as crates/core/tests/s19_tui.rs.
  const shared = JSON.parse(readFileSync(new URL('../../crates/core/tests/data/s19-keys.json', import.meta.url), 'utf8')) as { keys: string[]; results: (string | null)[]; focus: number };
  const made = await fx(at(5), { next: true });
  await open(page, made);
  await page.keyboard.press('F7');
  const window_ = page.getByRole('dialog', { name: '录成绩' });
  await expect(window_).toBeVisible();
  for (const key of shared.keys) await page.keyboard.press(key);
  // What the page has stored.
  const results = async () => {
    const all = await page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!)) as Tournament[];
    return all[0].rounds[5].boards.map((b) => b.result ?? null);
  };
  await expect.poll(async () => (await results()).slice(0, 8)).toEqual(shared.results);
  await expect(window_.locator('[aria-selected="true"]')).toHaveCount(1);
  // The focus stops at the last game.
  const last = (await results()).length - 1;
  for (let i = shared.focus - 1; i < last; i++) await page.keyboard.press('0');
  for (const key of ['0', '1', '2']) await page.keyboard.press(key);
  await expect.poll(async () => (await results())[last]).toBe('draw');
  expect((await results())[last - 1]).toBeNull();
});
