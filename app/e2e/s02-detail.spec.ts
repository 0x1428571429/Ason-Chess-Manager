// S02, the cases added on 12-24. Unless said otherwise the event is FX-03:
// eleven players, a Swiss of nine rounds, two half-point byes each.
import { expect, test, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event, open, confirmPair } from './event';
import { at, fx, json } from './fx';

/** FX-03 with `rounds` rounds paired and played, `rules` changed, 5 named 张三. */
async function ready(page: Page, { rounds = 0, rules = {}, prepare, stored }: {
  rounds?: number; rules?: object; prepare?: (send: Awaited<ReturnType<typeof fx>>['send']) => void; stored?: Record<string, string>;
} = {}) {
  const t = json('FX-03');
  t.players[4] = { ...t.players[4], name: '张三', rating: 1856 };
  Object.assign(t.byeRules, rules);
  t.rounds = [];
  const made = await fx(t);
  for (let round = 0; round < rounds; round++) playRound(made.send);
  prepare?.(made.send);
  await open(page, made, stored);
  return made;
}

/** Pairs the next round and gives every game to White. */
function playRound(send: Awaited<ReturnType<typeof fx>>['send']) {
  const t = send('pair', { index: 0 })[0];
  const round = t.rounds.length - 1;
  t.rounds[round].boards.forEach((b, board) => { if (!b.result) send('set_result', { index: 0, round, board, result: 'whiteWins' }); });
}

const sheet = (page: Page) => page.getByRole('dialog', { name: '缺席与请假' });
const cell = (page: Page, round: number) => sheet(page).locator(`[data-round="${round}"]`);
const question = (page: Page) => page.getByRole('alertdialog');
const picker = (page: Page) => sheet(page).getByRole('textbox', { name: '姓名或初始编号' });
const kept = (page: Page) => page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!)[0]) as Promise<Tournament>;
const requested = async (page: Page) => (await kept(page)).players[4].requested ?? {};

async function pick(page: Page, text: string) {
  await page.keyboard.press('Control+Shift+E');
  await picker(page).fill(text);
  await page.keyboard.press('Enter');
}

/** Opens 张三's dialog, puts `key` on a round and presses the OK button. */
async function enter(page: Page, round: number, key: 'H' | 'F') {
  await pick(page, '张三');
  await cell(page, round).focus();
  await page.keyboard.press(key);
  await sheet(page).getByRole('button', { name: '确定' }).click();
}

test('S02-N01: a name that matches one player opens the dialog straight away', async ({ page }) => {
  await ready(page);
  await pick(page, '张三');
  await expect(sheet(page).getByRole('heading')).toHaveText('缺席与请假：5 号 张三（1856）');
});

test('S02-N02: a half-point bye entered is one step in the list', async ({ page }) => {
  await ready(page, { rounds: 5 });
  await enter(page, 6, 'H');
  await expect(sheet(page)).toHaveCount(0);
  await page.getByRole('button', { name: '撤销列表' }).click();
  await expect(page.getByRole('dialog', { name: '撤销列表' }).locator('li > span').first()).toHaveText('5 号 张三：第 6 轮 参赛 → 请假 ½');
});

test('S02-N03: the pairings tab counts who plays the next round', async ({ page }) => {
  await ready(page, { rounds: 5, prepare: (send) => {
    send('set_absences', { index: 0, number: 1, changes: [[6, 'half']], note: '', overrule: false });
    send('set_absences', { index: 0, number: 2, changes: [[6, 'zero']], note: '', overrule: false });
    send('withdraw', { index: 0, number: 3, from: 6, counts: false });
  } });
  await expect(page.locator('.presummary > summary')).toHaveText('第 6 轮待编排 · 参赛 8 · 请假 1 ▾ · 缺席 1 ▾ · 退赛 1 ▾');
  await expect(page.locator('.precheck')).toHaveText('本轮 8 人参赛，请假 1 人，缺席 1 人，退赛 1 人。');
});

test('S02-N04: withdrawing names the rounds it costs', async ({ page }) => {
  await ready(page, { rounds: 5 });
  await pick(page, '张三');
  await sheet(page).getByRole('button', { name: '从第 6 轮起退赛…' }).click();
  await expect(question(page).locator('h2')).toHaveText('张三从第 6 轮起退赛，第 6–9 轮都记为缺席 0 分，不再参加编排（FIDE C.04.2 3.2）。已下的对局保留。确定吗？');
});

test('S02 a withdrawal is one step in the list, and so is coming back', async ({ page }) => {
  await ready(page, { rounds: 5 });
  await pick(page, '张三');
  await sheet(page).getByRole('button', { name: '从第 6 轮起退赛…' }).click();
  await question(page).getByRole('button', { name: '确定' }).click();
  await expect(sheet(page)).toHaveCount(0);
  await pick(page, '张三');
  await sheet(page).getByRole('button', { name: '恢复参赛' }).click();
  await question(page).getByRole('button', { name: '确定' }).click();
  await expect(sheet(page)).toHaveCount(0);
  await page.getByRole('button', { name: '撤销列表' }).click();
  await expect(page.getByRole('dialog', { name: '撤销列表' }).locator('li > span')).toHaveText(['5 号 张三：恢复参赛', '5 号 张三：从第 6 轮起退赛']);
});

test('S02-N05: coming back keeps the missed rounds missed', async ({ page }) => {
  await ready(page, { rounds: 5, prepare: (send) => {
    send('withdraw', { index: 0, number: 5, from: 6, counts: false });
    playRound(send);
    playRound(send);
  } });
  await pick(page, '张三');
  await sheet(page).getByRole('button', { name: '恢复参赛' }).click();
  await expect(question(page).locator('h2')).toHaveText('张三从第 8 轮起恢复参赛。第 6–7 轮保持缺席 0 分。');
  await question(page).getByRole('button', { name: '确定' }).click();
  await expect.poll(async () => (await kept(page)).players[4].withdrawnFromRound ?? null).toBeNull();
  const t = await kept(page);
  for (const round of [6, 7]) expect(t.rounds[round - 1].byes).toContainEqual(expect.objectContaining({ player: 5, kind: 'zero' }));
  await pick(page, '张三');
  for (const round of [8, 9]) await expect(cell(page, round)).toHaveText('参赛');
});

test('S02-N06: counted games stand and the rest go to the opponents', async ({ page }) => {
  const made = await event(3, 8, 7, undefined, 'roundRobin');
  for (let board = 1; board <= 4; board++) made.set(3, board, 'whiteWins');
  await open(page, made);
  await pick(page, '3');
  await sheet(page).getByRole('radio', { name: '计入，未赛的判对手不战胜' }).check();
  await sheet(page).getByRole('button', { name: '从第 4 轮起退赛…' }).click();
  await question(page).getByRole('button', { name: '确定' }).click();
  await expect.poll(async () => (await kept(page)).players[2].withdrawnFromRound).toBe(4);
  for (let round = 4; round <= 7; round++) {
    await page.keyboard.press('F6');
    await confirmPair(page);
    await question(page).getByRole('button', { name: '直接编排' }).click();
    await expect.poll(async () => (await kept(page)).rounds.length).toBe(round);
    const board = (await kept(page)).rounds[round - 1].boards.find((b) => b.white === 3 || b.black === 3)!;
    expect(board.result).toBe(board.white === 3 ? 'blackForfeitWin' : 'whiteForfeitWin');
    if (round === 7) break;
    await page.keyboard.press('F7');
    for (let i = 0; i < 4; i++) await page.keyboard.press('1');
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog', { name: '录成绩' })).toHaveCount(0);
  }
  await page.keyboard.press('F5');
  await expect(page.getByRole('cell', { name: /^Player 3退赛/ })).toBeVisible();
});

test('S02-B01: past the limit the dialog asks, and saves if told to (the log entry waits for S04)', async ({ page }) => {
  await ready(page, { rules: { halfMax: 0 } });
  await enter(page, 6, 'H');
  await expect(question(page).locator('h2')).toHaveText('张三本次后将请假半分 1 次，超过赛事上限 0 次。');
  await expect(question(page).getByRole('button')).toHaveText(['仍然保存', '返回修改']);
  await question(page).getByRole('button', { name: '仍然保存' }).click();
  await expect.poll(() => requested(page)).toEqual({ 6: 'half' });
});

test('S02-B02: with no real limit every round may be asked off', async ({ page }) => {
  await ready(page, { rules: { halfMax: 99, halfClosed: 0 } });
  await pick(page, '张三');
  for (let round = 1; round <= 9; round++) {
    await cell(page, round).focus();
    await page.keyboard.press('H');
  }
  await sheet(page).getByRole('button', { name: '确定' }).click();
  await expect(sheet(page)).toHaveCount(0);
  await expect(question(page)).toHaveCount(0);
  await expect.poll(async () => Object.keys(await requested(page)).length).toBe(9);
});

test('S02-B03: only the closed rounds at the end refuse a half-point bye', async ({ page }) => {
  await ready(page);
  await enter(page, 7, 'H');
  await expect(sheet(page)).toHaveCount(0);
  await expect(question(page)).toHaveCount(0);
  await enter(page, 8, 'H');
  await expect(question(page).locator('h2')).toHaveText('第 8 轮属于最后 2 轮，赛事规定不允许请假半分。');
});

test('S02-B04: with every round paired there is nothing to set', async ({ page }) => {
  await ready(page, { rounds: 9 });
  await pick(page, '张三');
  await expect(sheet(page).getByText('没有未编排的轮次可以设置。')).toBeVisible();
  for (let round = 1; round <= 9; round++) await expect(cell(page, round)).toHaveClass(/played|pairing|zero|half/);
  await expect(sheet(page).getByRole('button', { name: /轮起退赛…/ })).toBeDisabled();
});

test('S02-B05: the player list stops at twenty, each with number, name, rating and points', async ({ page }) => {
  await open(page, await event(0, 30, 9));
  await page.keyboard.press('Control+Shift+E');
  await picker(page).fill('Player');
  const found = sheet(page).getByRole('option');
  await expect(found).toHaveCount(20);
  await expect(found.first()).toHaveText('1 · Player 1 · 2400 · 0');
});

test('S02-B06: a name nobody has opens nothing', async ({ page }) => {
  await ready(page);
  await pick(page, '不存在的人');
  await expect(sheet(page).getByText('没有找到“不存在的人”。')).toBeVisible();
  await expect(picker(page)).toBeVisible();
});

test('S02-B07: a note stops at 200 characters', async ({ page }) => {
  await ready(page);
  await pick(page, '张三');
  const note = sheet(page).getByRole('textbox', { name: '备注' });
  await note.click();
  await note.pressSequentially('字'.repeat(201));
  await expect(note).toHaveValue('字'.repeat(200));
});

for (const [rounds, chosen, text] of [[3, '不计入', '已赛 3/9 盘，不到一半'], [5, '计入，未赛的判对手不战胜', '已赛 5/9 盘']] as const) {
  test(`S02-B08: after round ${rounds} of a round robin the suggestion is ${chosen}`, async ({ page }) => {
    const made = await event(rounds, 10, 9, undefined, 'roundRobin');
    for (let board = 1; board <= 5; board++) made.set(rounds, board, 'whiteWins');
    await open(page, made);
    await pick(page, '3');
    await expect(sheet(page)).toContainText(text);
    await expect(sheet(page).getByRole('radio', { name: chosen, exact: true })).toBeChecked();
  });
}

for (const [id, rules, key, round, words] of [
  ['S02-E01', { halfAllowed: false }, 'H', 6, '本赛事未开启请假半分。'],
] as const) {
  test(`${id}: ${words} Nothing is saved`, async ({ page }) => {
    await ready(page, { rules });
    await enter(page, round, key);
    await expect(sheet(page).getByRole('alert')).toHaveText(words);
    await page.keyboard.press('Escape');
    expect(await requested(page)).toEqual({});
  });
}

test('S02-E04: with full-point byes off, F for round 6 is refused and nothing is saved', async ({ page }) => {
  await ready(page, { rules: { fullAllowed: false } });
  await enter(page, 6, 'F');
  await expect(sheet(page).getByRole('alert')).toHaveText('本赛事未开启全分轮空。');
  await page.keyboard.press('Escape');
  expect(await requested(page)).toEqual({});
});

test('S02-E02: a third half-point bye asks, and going back saves nothing', async ({ page }) => {
  await ready(page, { prepare: (send) => { send('set_absences', { index: 0, number: 5, changes: [[2, 'half'], [3, 'half']], note: '', overrule: false }); } });
  await enter(page, 6, 'H');
  await expect(question(page).locator('h2')).toHaveText('张三本次后将请假半分 3 次，超过赛事上限 2 次。');
  await question(page).getByRole('button', { name: '返回修改' }).click();
  await page.keyboard.press('Escape');
  expect(await requested(page)).toEqual({ 2: 'half', 3: 'half' });
});

test('S02-E03: the last round refuses a half-point bye', async ({ page }) => {
  await ready(page);
  await enter(page, 9, 'H');
  await expect(question(page).locator('h2')).toHaveText('第 9 轮属于最后 2 轮，赛事规定不允许请假半分。');
});

test('S02-E05: a full-point bye is confirmed first', async ({ page }) => {
  await ready(page, { rules: { fullAllowed: true } });
  await enter(page, 6, 'F');
  await expect(question(page).locator('h2')).toHaveText('FIDE 不建议给全分轮空。该棋手之后不能再得到编排轮空（FIDE C.04.1 第 4 条）。确定吗？');
  await question(page).getByRole('button', { name: '确定' }).click();
  await expect.poll(() => requested(page)).toEqual({ 6: 'full' });
});

test('S02-E06: a player with games played is withdrawn, not deleted', async ({ page }) => {
  await ready(page, { rounds: 2 });
  await page.getByRole('tab', { name: '棋手' }).click();
  await page.getByRole('row').filter({ hasText: '张三' }).click({ button: 'right' });
  await page.getByRole('menuitem', { name: '删除' }).click();
  await expect(question(page).locator('h2')).toHaveText('张三已下过 2 盘，删除会让对手的成绩出错。');
  await expect(question(page).getByRole('button')).toHaveText(['改为退赛', '取消']);
  await question(page).getByRole('button', { name: '取消' }).click();
  expect((await kept(page)).players[4].name).toBe('张三');
});

test('S02-E08: when the file cannot be written the dialog says so and keeps the choice', async ({ page }) => {
  await ready(page);
  await pick(page, '张三');
  await cell(page, 6).focus();
  await page.keyboard.press('H');
  await page.evaluate(() => Object.assign(window, { __WRITE_ERROR__: 'Input/output error' }));
  await sheet(page).getByRole('button', { name: '确定' }).click();
  await expect(sheet(page).getByRole('alert')).toHaveText('成绩没能保存到文件：Input/output error。请不要关闭程序，检查磁盘后按 Ctrl+S 重试。');
  await expect(cell(page, 6)).toHaveText('请假 ½');
  await page.evaluate(() => { delete (window as { __WRITE_ERROR__?: string }).__WRITE_ERROR__; });
  await page.keyboard.press('Control+s');
  await expect(sheet(page)).toHaveCount(0);
  await expect.poll(() => requested(page)).toEqual({ 6: 'half' });
});
