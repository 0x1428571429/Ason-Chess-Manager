// S04: changes to a pairing by hand, on the shared fixtures (spec 14.3).
// Board numbers here count from 1, as the spec does.
import { expect, test, type Locator, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event, open, confirmPair } from './event';
import { at, fx, json } from './fx';

type Side = 'w' | 'b';
const seat = (page: Page, board: number, side: Side) => page.locator(`[data-seat="${board - 1}-${side}"]`);
const line = (page: Page, board: number) => page.locator('.arrange-table tbody tr:not(.engine-line)').nth(board - 1);
const box = (page: Page, name: string) => page.getByRole('alertdialog', { name, exact: true });
const press = (page: Page, name: string) => page.getByRole('button', { name, exact: true }).click();
const state = async (page: Page) => (JSON.parse((await page.evaluate(() => sessionStorage.getItem('open-pairing-demo-zh')))!) as Tournament[])[0];
const pairs = (t: Tournament, round: number) => t.rounds[round - 1].boards.map((b) => [b.white, b.black]);
const log = async (page: Page) => (await state(page)).desk.log;
const full = (t: Tournament, n: number) => `${n}. ${t.players[n - 1].name}`;

/** FX-02 with `played` rounds done and the next one paired, or not. */
async function drawn(played = 5, next = true): Promise<Tournament> {
  return (await fx(at(played), { next })).saved()[0] as Tournament;
}
async function show(page: Page, t: Tournament, stored: Record<string, string> = {}) {
  const made = await fx(t);
  await open(page, made, stored);
}
/** S on the first, S on the second; with `force`, Shift on the second. */
async function swap(a: Locator, b: Locator, force = false) {
  await a.press('s');
  await b.press(force ? 'Shift+S' : 's');
}
const goOn = (page: Page) => box(page, '偏离引擎配对').getByRole('button', { name: '继续' }).click();

test('S04-T01 S04-E01 S04-B02: a swap asks once, can be taken back, and is marked and recorded', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  const before = pairs(t, 6);
  await swap(seat(page, 7, 'w'), seat(page, 9, 'b'));
  await expect(box(page, '偏离引擎配对')).toContainText('这个改动会使第 6 轮配对偏离 FIDE 引擎结果，将记入偏差记录并写入导出的 TRF。FIDE C.04.2 1.5 禁止为使某人获益而修改正确配对。继续吗？');
  await box(page, '偏离引擎配对').getByRole('button', { name: '取消' }).click();
  expect(pairs(await state(page), 6)).toEqual(before);
  expect(await log(page)).toEqual([]);

  await swap(seat(page, 7, 'w'), seat(page, 9, 'b'));
  await goOn(page);
  await expect(seat(page, 7, 'w')).toHaveText(full(t, before[8][1]));
  await expect(seat(page, 9, 'b')).toHaveText(full(t, before[6][0]));
  for (const board of [7, 9]) await expect(line(page, board).locator('.mark.warn')).toHaveAttribute('title', /^引擎原配：/);
  await expect(page.getByText('改动记录（1）')).toBeVisible();
  expect((await log(page)).map((c) => c.action)).toEqual(['swap']);
  await expect(page.getByText('手工调整模式')).toBeVisible();

  await swap(seat(page, 13, 'w'), seat(page, 14, 'w'));
  await expect(page.getByText('改动记录（2）')).toBeVisible();
  await expect(box(page, '偏离引擎配对')).toHaveCount(0);
});

test('S04-N01 S04-N02: the icons say what the engine had and which club both are of', async ({ page }) => {
  const t = await drawn();
  const [white, black] = pairs(t, 6)[6];
  const other = pairs(t, 6)[7][1];
  t.players[white - 1].name = '张三';
  t.players[other - 1].name = '王五';
  t.players[white - 1].club = t.players[other - 1].club = 'XX 棋院';
  const engine = t.players[black - 1].name;
  // The arbiter keeps clubs apart for longer than the two rounds it starts with.
  t.protectClub = true;
  t.desk = { ...t.desk, clubRounds: 9 };
  await show(page, t);
  await swap(seat(page, 7, 'b'), seat(page, 8, 'b'));
  await goOn(page);
  await expect(seat(page, 7, 'b')).toHaveText(`${other}. 王五`);
  await expect(line(page, 7).locator('.mark.warn[title^="引擎原配"]')).toHaveAttribute('title', `引擎原配：张三 – ${engine}`);
  await expect(line(page, 7).locator('.mark.warn[title^="同单位"]')).toHaveAttribute('title', '同单位：XX 棋院');
});

test('S04-T02: moving boards 7 and 8 asks nothing', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  const before = pairs(t, 6);
  await seat(page, 7, 'w').press('Alt+ArrowDown');
  await expect(seat(page, 8, 'w')).toHaveText(full(t, before[6][0]));
  await expect(seat(page, 7, 'w')).toHaveText(full(t, before[7][0]));
  await expect(seat(page, 8, 'w')).toBeFocused();
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  expect((await log(page)).map((c) => c.action)).toEqual(['moveBoard']);
});

test('S04-B01: a board number typed in, and one out of range', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  const before = pairs(t, 6);
  const number = async (board: number, typed: string) => {
    await line(page, board).locator('td').first().dblclick();
    await page.getByRole('textbox', { name: '台号' }).fill(typed);
    await page.keyboard.press('Enter');
  };
  await number(1, '20');
  await expect(seat(page, 20, 'w')).toHaveText(full(t, before[0][0]));
  await expect(seat(page, 1, 'w')).toHaveText(full(t, before[19][0]));
  const after = pairs(await state(page), 6);
  for (const wrong of ['21', '0']) {
    await number(2, wrong);
    await expect(box(page, '无法执行')).toContainText('台号应在 1–20 之间');
    await box(page, '无法执行').getByRole('button', { name: '知道了' }).click();
  }
  expect(pairs(await state(page), 6)).toEqual(after);
});

test('S04-T03 S04-E05: two who have met are refused, and forced only with a reason', async ({ page }) => {
  const t = await drawn();
  const [a, c] = pairs(t, 6)[0];
  const second = t.rounds[1].boards.find((x) => x.white === a || x.black === a)!;
  const b = second.white === a ? second.black : second.white;
  const where = pairs(t, 6).findIndex((x) => x.includes(b));
  const there = seat(page, where + 1, pairs(t, 6)[where][0] === b ? 'w' : 'b');
  await show(page, t);
  await swap(seat(page, 1, 'b'), there);
  await expect(box(page, '无法执行')).toContainText(/已在第 2 轮相遇/);
  await expect(box(page, '无法执行')).toContainText(t.players[a - 1].name);
  await expect(box(page, '无法执行')).toContainText(t.players[b - 1].name);
  await box(page, '无法执行').getByRole('button', { name: '知道了' }).click();
  expect(pairs(await state(page), 6)[0]).toEqual([a, c]);

  await swap(seat(page, 1, 'b'), there, true);
  const force = box(page, '强制执行');
  await expect(force.getByRole('button', { name: '确定' })).toBeDisabled();
  await force.getByLabel('理由（至少 5 个字）').fill('四个字啊');
  await expect(force.getByRole('button', { name: '确定' })).toBeDisabled();
  await force.getByLabel('理由（至少 5 个字）').fill('双方同意再赛一局');
  await force.getByRole('button', { name: '确定' }).click();
  await expect(seat(page, 1, 'b')).toHaveText(full(t, b));
  await expect(line(page, 1).locator('.mark.bad').first()).toHaveAttribute('title', /已在第 2 轮相遇/);
  expect((await log(page)).at(-1)!.reason).toBe('双方同意再赛一局');
});

test('S04-N06: a third White running is a red cross', async ({ page }) => {
  const t = await drawn();
  const white = (round: number, n: number) => t.rounds[round - 1].boards.some((x) => x.white === n);
  const board = t.rounds[5].boards.findIndex((x) => white(4, x.black) && white(5, x.black));
  expect(board).toBeGreaterThanOrEqual(0);
  const player = t.rounds[5].boards[board].black;
  t.players[player - 1].name = '张三';
  await show(page, t);
  await seat(page, board + 1, 'b').press('Shift+C');
  await expect(box(page, '强制执行')).toContainText('张三将连续第 3 次执白');
  await box(page, '强制执行').getByLabel('理由（至少 5 个字）').fill('裁判长决定如此');
  await box(page, '强制执行').getByRole('button', { name: '确定' }).click();
  await expect(line(page, board + 1).locator('.mark.bad[title="张三将连续第 3 次执白"]')).toBeVisible();
});

test('S04-T05: unpair, tick two in the panel and press P', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  const [a, b] = pairs(t, 6)[0];
  await expect(page.getByRole('button', { name: '未配对（0）' })).toHaveAttribute('aria-expanded', 'false');
  await seat(page, 1, 'w').press('u');
  await expect(page.getByRole('button', { name: '未配对（2）' })).toBeVisible();
  const panel = page.getByRole('complementary', { name: '未配对（2）' });
  await panel.getByRole('checkbox').nth(0).press('Space');
  await panel.getByRole('checkbox').nth(0).press('ArrowDown');
  await expect(panel.getByRole('checkbox').nth(1)).toBeFocused();
  await panel.getByRole('checkbox').nth(1).press('Space');
  await panel.getByRole('checkbox').nth(1).press('p');
  await expect(page.getByRole('button', { name: '未配对（0）' })).toBeVisible();
  const after = pairs(await state(page), 6);
  expect(after).toHaveLength(20);
  expect([...after[19]].sort()).toEqual([a, b].sort());
});

test('S04-T11: a late entry is offered the player with the bye', async ({ page }) => {
  const made = await event(1, 9);
  const t = (await fx(made.saved()[0] as Tournament)).send('add_players', { index: 0, text: 'Late One, 2000' })[0];
  await show(page, t);
  const bye = t.rounds[0].byes.find((x) => x.kind === 'pairing')!.player;
  await press(page, `可与本轮轮空的 ${bye} 号配对`);
  await goOn(page);
  await expect(page.getByRole('button', { name: '未配对（0）' })).toBeVisible();
  const after = await state(page);
  expect(after.rounds[0].boards).toHaveLength(5);
  expect(after.rounds[0].byes).toEqual([]);
});

test('S04-T05 S04-T04: B gives the bye, the right button turns colours, a dragged name swaps', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  const before = pairs(t, 6);
  await seat(page, 6, 'w').dragTo(seat(page, 7, 'w'));
  await goOn(page);
  await expect(seat(page, 7, 'w')).toHaveText(full(t, before[5][0]));
  await seat(page, 20, 'w').press('u');
  const panel = page.getByRole('complementary', { name: '未配对（2）' });
  await panel.getByRole('checkbox').first().press('b');
  await expect(page.getByRole('button', { name: '未配对（1）' })).toBeVisible();
  await expect(page.getByText('还剩一人')).toHaveCount(0);
  expect((await state(page)).rounds[5].byes.filter((x) => x.kind === 'pairing')).toHaveLength(1);
  // A second allocated bye is refused.
  await page.getByRole('complementary').getByRole('checkbox').press('b');
  await expect(box(page, '无法执行')).toContainText('一轮只能有一个编排轮空');
  await box(page, '无法执行').getByRole('button', { name: '知道了' }).click();
  await seat(page, 2, 'w').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '换色' }).click();
  await expect.poll(async () => (await log(page)).map((c) => c.action)).toContain('flip');
});

test('S04-T10 S04-E03: a published pairing is changed only with a reason from C.04.2 4.4', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  await expect(page.locator('.round-state').first()).toHaveText('草稿');
  await press(page, '发布');
  await expect(page.locator('.round-state').first()).toHaveText('已发布');
  await seat(page, 2, 'w').press('c');
  const asked = box(page, '修改已发布对阵');
  await expect(asked).toContainText('已发布的对阵只有主裁判认为符合赛事最佳利益时才能修改（FIDE C.04.2 4.4）。');
  for (const reason of ['两名已相遇过的棋手被误配（4.4.1）', '竞赛规程明确允许（4.4.2）', '两名积分接近的未配对棋手同意对弈（4.4.3）', '接纳迟到者，改动最小且相关棋手同意（4.4.4）', '突发情况影响末轮上台（4.4.5）', '其他（必须填写说明）']) {
    await expect(asked.getByRole('radio', { name: reason })).toBeVisible();
  }
  await expect(asked.getByRole('button', { name: '确定' })).toBeDisabled();
  await asked.getByRole('radio', { name: '其他（必须填写说明）' }).check();
  await expect(asked.getByRole('button', { name: '确定' })).toBeDisabled();
  await asked.getByRole('radio', { name: /4\.4\.3/ }).check();
  await asked.getByRole('button', { name: '确定' }).click();
  await box(page, '是否重新发布').getByRole('button', { name: '重新发布' }).click();
  await expect(seat(page, 2, 'w')).toHaveText(full(t, pairs(t, 6)[1][1]));
  expect((await log(page)).at(-1)!.reason).toBe('4.4.3');
});

test('S04-T13: verifying lists each difference, comparing shows the engine’s game', async ({ page }) => {
  const t = await drawn();
  await show(page, t);
  await press(page, '验证本轮');
  await expect(box(page, '验证本轮')).toContainText('本轮与 FIDE 引擎结果一致');
  await box(page, '验证本轮').getByRole('button', { name: '关闭' }).click();
  await swap(seat(page, 7, 'w'), seat(page, 9, 'b'));
  await goOn(page);
  await press(page, '验证本轮');
  const listed = box(page, '验证本轮').getByRole('listitem');
  await expect(listed).toHaveCount(2);
  const name = (n: number) => t.players[n - 1].name;
  for (const board of [7, 9]) await expect(listed.filter({ hasText: `引擎为 ${name(pairs(t, 6)[board - 1][0])} – ${name(pairs(t, 6)[board - 1][1])}` })).toHaveCount(1);
  await box(page, '验证本轮').getByRole('button', { name: '关闭' }).click();
  await expect(page.locator('.engine-line')).toHaveCount(0);
  await press(page, '与引擎对比');
  await expect(page.locator('.engine-line')).toHaveCount(2);
});

test('S04-N03 S04-N04: games set before pairing are kept, and again when paired again', async ({ page }) => {
  const engine = await drawn();
  // Two games the engine would not make, both allowed.
  const [nine, ten] = [pairs(engine, 6)[8], pairs(engine, 6)[9]];
  const set = [[nine[0], ten[1]], [ten[0], nine[1]]];
  const t = await drawn(5, false);
  await show(page, t, { 'standingsOutput:FX-02': '5' });
  await press(page, '预设第 6 轮');
  await expect(page.getByRole('button', { name: '未配对（40）' })).toBeVisible();
  for (const pair of set) {
    for (const n of pair) await page.getByRole('checkbox', { name: new RegExp(`^${n}\\. `) }).check();
    await press(page, '配对');
    // Asked the first time only; after that the arbiter is arranging by hand.
    if (pair === set[0]) await goOn(page);
    await expect(page.getByRole('checkbox', { name: new RegExp(`^${pair[0]}\\. `) })).toHaveCount(0);
  }
  await press(page, '编排第 6 轮 (F6)');
  await confirmPair(page);
  const asked = page.getByRole('alertdialog');
  await expect(asked).toContainText('有 2 对手工预设，本轮配对不完全是 FIDE 引擎结果，将记入偏差记录。');
  await asked.getByRole('button', { name: '编排', exact: true }).click();
  await expect(page.getByRole('button', { name: '第 6 轮', exact: true })).toBeVisible();
  const made = await state(page);
  const has = (all: number[][], [w, b]: number[]) => all.some(([x, y]) => (x === w && y === b) || (x === b && y === w));
  for (const pair of set) expect(has(pairs(made, 6), pair)).toBe(true);
  expect(made.desk.log.filter((c) => c.round === 6 && c.severity === 'deviation')).toHaveLength(2);

  await press(page, '重新编排本轮');
  const again = box(page, '重新编排本轮');
  await expect(again).toContainText('丢弃第 6 轮现有对阵并重新编排？手工预设的 2 对保留。');
  await expect(again.getByRole('button', { name: '连手工预设也丢弃' })).toBeVisible();
  await again.getByRole('button', { name: '重新编排本轮' }).click();
  await expect(again).toHaveCount(0);
  const after = await state(page);
  expect(pairs(after, 6).map(String).sort()).toEqual(pairs(made, 6).map(String).sort());
});

test('S04-T09: pairing again over results takes the round number, and undo brings them back', async ({ page }) => {
  const made = await fx(at(5), { next: true });
  for (let board = 1; board <= 12; board++) made.set(6, board, 'draw');
  await open(page, made);
  await press(page, '重新编排本轮');
  const asked = box(page, '重新编排会删除第 6 轮 12 个已录结果');
  await expect(asked.getByRole('button', { name: '确定' })).toBeDisabled();
  await asked.getByLabel('请输入轮次号 6').fill('5');
  await expect(asked.getByRole('button', { name: '确定' })).toBeDisabled();
  await asked.getByLabel('请输入轮次号 6').fill('6');
  await asked.getByRole('button', { name: '确定' }).click();
  const results = async () => (await state(page)).rounds[5].boards.filter((x) => x.result).length;
  await expect.poll(results).toBe(0);
  await page.keyboard.press('Control+z');
  await expect.poll(results).toBe(12);
});

test('S04-E02: an earlier round cannot be paired again', async ({ page }) => {
  const t = await drawn(6);
  await show(page, t);
  await press(page, '第 6 轮');
  await press(page, '重新编排本轮');
  await expect(box(page, '无法执行')).toContainText('请先删除第 7 轮及以后的轮次（设置 → 删除轮次）。');
  await box(page, '无法执行').getByRole('button', { name: '知道了' }).click();
  expect((await state(page)).rounds).toHaveLength(7);
});

test('S04-T12: after its two rounds club avoidance says it is off', async ({ page }) => {
  const t = await drawn(2);
  t.protectClub = true;
  await show(page, t);
  await expect(page.getByText('同单位回避只用于前 2 轮，本轮起已停用。')).toBeVisible();
});

const WARNING = '禁止配对会让对阵偏离 FIDE 编排规则，FIDE 审核称号常模申请时可能不予认可。确定要开启吗？';
const NOTE = '同单位回避不属于 FIDE 配对规则，正式比赛应在规程中写明（FIDE C.04.2 1.2）。';
const settings = (page: Page) => page.getByRole('tab', { name: '设置' }).click();
const add = async (page: Page, a: number, b: number) => {
  await page.getByRole('textbox', { name: '禁止配对 1' }).fill(String(a));
  await page.getByRole('textbox', { name: '禁止配对 2' }).fill(String(b));
  await press(page, '添加');
};
const listed = (page: Page) => page.locator('#forbid li');

test('S04-E04 S04-N05 T-C-68: forbidding in a FIDE event is warned of once', async ({ page }) => {
  await show(page, await drawn());
  await settings(page);
  await add(page, 1, 2);
  const warn = box(page, '开启禁止配对');
  await expect(warn).toContainText(WARNING);
  await expect(warn.getByRole('button', { name: '开启' })).toBeVisible();
  await warn.getByRole('button', { name: '取消' }).click();
  await expect(listed(page)).toHaveCount(0);
  expect((await state(page)).desk?.forbidden ?? []).toEqual([]);

  await page.getByRole('checkbox', { name: '同单位回避' }).click();
  await box(page, '开启禁止配对').getByRole('button', { name: '开启' }).click();
  await expect(page.getByRole('checkbox', { name: '同单位回避' })).toBeChecked();
  await expect(page.locator('#forbid')).toContainText(NOTE);
  await add(page, 1, 2);
  await expect(listed(page)).toHaveCount(1);
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
});

test('T-C-68: an event FIDE does not rate is not warned', async ({ page }) => {
  await show(page, await drawn());
  await settings(page);
  const casual = page.getByRole('checkbox', { name: '非 FIDE 赛事（不送级别分）' });
  await casual.click();
  await expect(casual).toBeChecked();
  await add(page, 1, 2);
  await expect(listed(page)).toHaveCount(1);
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
});

test('S04-R46: tags are written on the player and can be kept apart', async ({ page }) => {
  await show(page, await drawn());
  await page.getByRole('tab', { name: '棋手' }).click();
  await page.locator('tbody tr').first().getByRole('button', { name: '编辑' }).click();
  await page.getByLabel('回避标签').fill('一队, 兄弟');
  await press(page, '保存');
  await expect(page.getByRole('columnheader', { name: '回避标签' })).toBeVisible();
  await settings(page);
  await page.getByRole('checkbox', { name: '一队' }).click();
  await box(page, '开启禁止配对').getByRole('button', { name: '开启' }).click();
  await expect(page.getByRole('spinbutton', { name: /^一队/ })).toHaveValue('0');
  await expect.poll(async () => (await state(page)).desk.tagRules).toEqual([{ tag: '一队', rounds: 0 }]);
});

/** FX-06b, the ten-player round robin, with six rounds played. */
async function robin() {
  const made = await fx(json('FX-06b'));
  let all = made.saved() as Tournament[];
  for (let round = 1; round <= 6; round++) {
    all = made.send('pair', { index: 0 });
    all[0].rounds[round - 1].boards.forEach((_, i) => made.set(round, i + 1, i % 2 ? 'draw' : 'whiteWins'));
  }
  return made;
}

test('T-C-69: two rounds of a round robin trade places, and undo', async ({ page }) => {
  await open(page, await robin());
  const before = await state(page);
  await press(page, '交换轮次');
  const asked = box(page, '交换轮次');
  await expect(asked).toContainText('把第 5 轮和第 6 轮对调');
  await expect(asked).toContainText('循环赛：对阵、已录成绩、请假一起换位，排名重算。');
  await asked.getByRole('button', { name: '交换第 5、6 轮' }).click();
  await expect(asked).toHaveCount(0);
  const after = await state(page);
  expect(after.rounds[4].boards).toEqual(before.rounds[5].boards);
  expect(after.rounds[5].boards).toEqual(before.rounds[4].boards);
  await page.keyboard.press('Control+z');
  await expect.poll(async () => (await state(page)).rounds).toEqual(before.rounds);
});

test('T-C-70: a Swiss round with results does not move', async ({ page }) => {
  const made = await fx(at(5), { next: true });
  made.set(6, 1, 'draw');
  await open(page, made);
  const before = (await state(page)).rounds;
  await press(page, '交换轮次');
  await expect(box(page, '交换轮次')).toContainText('瑞士制：只能交换尚未录入成绩、且之后没有其他轮次的轮次。');
  await box(page, '交换轮次').getByRole('button', { name: '交换第 5、6 轮' }).click();
  await expect(box(page, '交换轮次').getByRole('alert')).toHaveText('已录入成绩，请先清除。');
  expect((await state(page)).rounds).toEqual(before);
});

test('S04-N03: a round not yet paired says so', async ({ page }) => {
  await show(page, await drawn(5, false), { 'standingsOutput:FX-02': '5' });
  await press(page, '预设第 6 轮');
  await expect(page.getByText('本轮尚未编排；可先预设部分对阵。')).toBeVisible();
});

test('S04-T11: one left over is told the two ways, and dropping them on a seat asks', async ({ page }) => {
  const made = await fx(at(5), { next: true });
  const t = made.send('add_players', { index: 0, text: 'Late One, 2000' })[0];
  await show(page, t);
  await expect(page.getByText('还剩一人：可给轮空，或记为本轮缺席（0 分）。')).toBeVisible();
  await page.getByRole('complementary').getByRole('listitem').dragTo(seat(page, 1, 'w'));
  await expect(box(page, `用 Late One 替换 ${t.players[pairs(t, 6)[0][0] - 1].name}？`)).toBeVisible();
});
