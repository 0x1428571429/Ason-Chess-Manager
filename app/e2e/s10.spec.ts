// S10: the pairing window, accelerated pairings, forbidden pairs and how many
// rounds a Swiss can have, in the window. Invented players only.
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event, open } from './event';
import { at, fx, openFx } from './fx';

const pairing = (page: Page) => page.getByRole('alertdialog', { name: /^编排第 \d+ 轮/ });
const box = (page: Page, name: string | RegExp) => pairing(page).getByRole('checkbox', { name });
const submit = (page: Page) => pairing(page).getByRole('button', { name: '编排 (Enter)' });
const kept = (page: Page) => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[])[0]);

/** A Swiss with nothing paired yet, on its pairings. */
async function fresh(page: Page, players: number, rounds: number) {
  const made = await event(0, players, rounds);
  await open(page, made);
  return made;
}

async function ask(page: Page) {
  await page.keyboard.press('F6');
  await expect(pairing(page)).toBeVisible();
}

/** Answers the window, and whatever is said after it. */
async function pairThrough(page: Page) {
  const done = async () => (await kept(page)).rounds.length;
  const before = await done();
  await submit(page).click();
  const go = page.getByRole('button', { name: /^(直接编排|继续编排)$/ });
  await expect.poll(async () => (await go.count()) || (await done()) > before).toBeTruthy();
  while (await go.count()) await go.first().click();
}

test('S10 T01: the window starts from the choices of the last round', async ({ page }) => {
  const made = await event(0, 12, 5);
  made.send('pair', { index: 0, options: { accelerated: false, groupSize: 0, avoid: true, avoidRounds: 3, avoidBy: 'federation', useForbidden: false, colour: 'white', seed: 0, tables: 0 } });
  for (let board = 0; board < 6; board++) made.set(1, board + 1, 'draw');
  await open(page, made);
  await ask(page);
  await expect(box(page, '同单位回避')).toBeChecked();
  await expect(pairing(page).getByRole('spinbutton', { name: '前' })).toHaveValue('3');
  await expect(pairing(page).getByRole('radio', { name: '协会' })).toBeChecked();
  await expect(box(page, /使用禁止配对/)).not.toBeChecked();
  // Round 1 is past: its colour and acceleration cannot be chosen any more.
  await expect(pairing(page).getByRole('radio', { name: '抽签' })).toHaveCount(0);
  await expect(box(page, '加速编排（巴库法）')).toBeDisabled();
});

test('S10-N01: the colour of No. 1 is drawn and said above the pairings', async ({ page }) => {
  await fresh(page, 8, 3);
  await ask(page);
  await expect(pairing(page).getByRole('radio', { name: '抽签' })).toBeChecked();
  await expect(pairing(page)).toContainText('参赛 8 人 · 0 人轮空 · 0 人请假');
  await pairThrough(page);
  await expect(page.getByText(/^抽签：1 号执[白黑]$/)).toBeVisible();
  const t = await kept(page);
  const black = t.rounds[0].boards.some((b) => b.black === 1);
  await expect(page.getByText(`抽签：1 号执${black ? '黑' : '白'}`)).toBeVisible();
});

test('S10-N02: only tables 1 to 5 are paired, with a warning', async ({ page }) => {
  await openFx(page, at(5));
  await ask(page);
  await box(page, '只编排部分台次').check();
  await expect(pairing(page)).toContainText('只编排部分台次可能让余下的人无法得到最优配对。');
  await pairing(page).getByRole('spinbutton', { name: '只编排部分台次' }).fill('5');
  await pairThrough(page);
  await expect.poll(async () => (await kept(page)).rounds[5]?.boards.length).toBe(5);
  await page.getByRole('button', { name: '编排第 6 轮其余台次' }).click();
  await expect(pairing(page)).toContainText('参赛');
  await submit(page).click();
  await expect.poll(async () => (await kept(page)).rounds[5].boards.length).toBe(20);
  expect((await kept(page)).rounds).toHaveLength(6);
});

test('S10-E03: an odd group A turns the field red and holds pairing back', async ({ page }) => {
  await fresh(page, 87, 9);
  await ask(page);
  await box(page, '加速编排（巴库法）').check();
  const group = pairing(page).getByRole('spinbutton', { name: 'A 组：前' });
  await expect(group).toHaveValue('44');
  await expect(pairing(page)).toContainText('前 5 轮');
  await pairing(page).getByRole('button', { name: '详情…' }).click();
  await expect(pairing(page)).toContainText('加速轮的前一半给 A 组每人 1 分，后一半给 ½ 分，只用于编排。');
  await group.fill('43');
  await expect(group).toHaveAttribute('aria-invalid', 'true');
  await expect(submit(page)).toBeDisabled();
  await group.fill('44');
  await expect(submit(page)).toBeEnabled();
});

test('S10-E04 S10-E05: the pairs in the way are listed and one can be lifted', async ({ page }) => {
  const made = await event(0, 4, 3);
  made.send('set_pairing_desk', { index: 0, casual: false, forbidden: [[1, 2], [1, 3], [1, 4]], avoidTags: false, tagRules: [], clubRounds: 2 });
  await open(page, made);
  await ask(page);
  await submit(page).click();
  const go = page.getByRole('button', { name: '继续编排' });
  const failed = page.getByText('按现有规则找不到合法编排。可能原因：禁止配对过多。');
  await expect(go.or(failed)).toBeVisible();
  if (await go.count()) await go.click();
  await expect(failed).toBeVisible();
  await expect(page.getByRole('button', { name: '手工配对' })).toBeVisible();
  expect((await kept(page)).rounds).toHaveLength(0);
  await page.getByRole('button', { name: '查看冲突' }).click();
  const list = page.getByRole('alertdialog', { name: '查看冲突' });
  await expect(list).toContainText('1 Player 1 号无人可配');
  await expect(list.getByRole('listitem')).toHaveCount(3);
  await expect(list.getByRole('button', { name: '删除这条后重试' })).toHaveCount(3);
  await list.getByRole('listitem').filter({ hasText: 'Player 2' }).getByRole('button').click();
  await expect.poll(async () => (await kept(page)).rounds[0]?.boards.length).toBe(2);
  const first = (await kept(page)).rounds[0].boards.find((b) => b.white === 1 || b.black === 1)!;
  expect(first.white + first.black).toBe(3);
});

test('S10-E06: with no checker installed the settings say so and nothing differs', async ({ page }) => {
  await openFx(page, at(5));
  await expect(page.getByText('与校验引擎结果不同')).toHaveCount(0);
  await page.getByRole('tab', { name: '设置' }).click();
  await expect(page.getByText('校验引擎未安装')).toBeVisible();
});

test('S10-B01: from 301 players the window says pairing may take long', async ({ page }) => {
  await fresh(page, 300, 9);
  await ask(page);
  await expect(pairing(page)).not.toContainText('荷兰制编排可能超过 10 秒');
});

test('S10-B01: 301 players', async ({ page }) => {
  await fresh(page, 301, 9);
  await ask(page);
  await expect(pairing(page)).toContainText('参赛 301 人，荷兰制编排可能超过 10 秒，进度见下方。');
});

test('T-R2-05: pairing 500 players shows progress and cancelling changes nothing', async ({ page }) => {
  test.slow();
  const made = await event(3, 500, 9);
  for (let board = 0; board < 250; board++) made.set(3, board + 1, board % 3 ? 'whiteWins' : 'draw');
  await open(page, made, { requireCheck: '0' });
  const before = await kept(page);
  await ask(page);
  await submit(page).click();
  const progress = page.getByRole('status').filter({ has: page.getByRole('progressbar') });
  const go = page.getByRole('button', { name: /^(直接编排|继续编排)$/ });
  await expect(go.or(progress).first()).toBeVisible();
  while (await go.count()) await go.first().click();
  await progress.getByRole('button', { name: '取消' }).click();
  await expect(progress).toHaveCount(0);
  await expect(page.getByRole('alert')).toHaveCount(0);
  // The core that comes up again holds what was there, and still works.
  await page.getByRole('tab', { name: '棋手' }).click();
  await page.getByRole('tab', { name: '对阵' }).click();
  await expect(page.getByRole('button', { name: '第 4 轮', exact: true })).toHaveCount(0);
  expect(await kept(page)).toEqual(before);
});

test('S10-B02 T-C-08: 8 players can have 7 rounds, not 8 or 9', async ({ page }) => {
  await fresh(page, 8, 5);
  await page.getByRole('tab', { name: '设置' }).click();
  const rounds = page.getByRole('spinbutton', { name: '轮数' });
  const save = page.getByRole('button', { name: '保存' });
  for (const many of ['8', '9']) {
    await rounds.fill(many);
    await expect(rounds).toHaveAttribute('aria-invalid', 'true');
    await expect(page.getByText('8 人最多可编 7 轮，否则后面会编不出来')).toBeVisible();
    await save.click();
    expect((await kept(page)).roundsPlanned).toBe(5);
  }
  await rounds.fill('6');
  await expect(page.getByText('轮数接近人数上限，后面几轮可能很难编。')).toBeVisible();
  await rounds.fill('7');
  await save.click();
  await expect.poll(async () => (await kept(page)).roundsPlanned).toBe(7);
});

test('S10-N04 T-C-76: 7 rounds for 8 players is offered as a round robin', async ({ page }) => {
  await fresh(page, 8, 5);
  await page.getByRole('tab', { name: '设置' }).click();
  const rounds = page.getByRole('spinbutton', { name: '轮数' });
  const hint = page.getByText('8 人下 7 轮，每人会和其余 7 人各下一盘，这就是单循环。');
  await expect(rounds).toHaveValue('5');
  await expect(page.getByText('这就是单循环')).toHaveCount(0);
  await rounds.fill('7');
  await expect(hint).toBeVisible();
  await page.getByRole('button', { name: '保持瑞士制' }).click();
  await expect(hint).toHaveCount(0);
  await rounds.fill('6');
  await rounds.fill('7');
  await page.getByRole('button', { name: '改成单循环' }).click();
  await expect.poll(async () => (await kept(page)).system).toBe('roundRobin');
  expect(await kept(page)).toMatchObject({ roundsPlanned: 7, players: { length: 8 } });
});

test('T-C-11: with no network round 6 is paired as usual', async ({ page, context }) => {
  const online = await fx(at(5));
  const expected = online.send('pair', { index: 0 })[0].rounds[5].boards;
  await openFx(page, at(5));
  await context.setOffline(true);
  await ask(page);
  await pairThrough(page);
  await expect.poll(async () => (await kept(page)).rounds[5]?.boards.length).toBe(20);
  expect((await kept(page)).rounds[5].boards).toEqual(expected);
  await expect(page.getByRole('alert')).toHaveCount(0);
});
