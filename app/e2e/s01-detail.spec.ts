// S01, the cases added on 12-24. Unless said otherwise the event is FX-02@R4+:
// forty players, rounds 1 to 4 played, round 5 paired with nothing entered.
import { expect, test, type Page } from '@playwright/test';
import type { GameResult, Tournament } from '../src/lib/api';
import { entry, f7, focused, open, progress, result, row, confirmPair, passChecks } from './event';
import { at, fx } from './fx';

type Made = Awaited<ReturnType<typeof fx>>;
type Listed = Tournament & { standings: { number: number; points: number }[] };

/** FX-02 with `played` rounds and the next one paired; `set` fills it in. */
async function ready(page: Page, { played = 4, prepare, stored = {} }: { played?: number; prepare?: (made: Made) => void; stored?: Record<string, string> } = {}) {
  const made = await fx(at(played), { next: true });
  prepare?.(made);
  await open(page, made, stored);
  return made;
}

/** FX-02 as it stands after `played` rounds, the last of them complete. */
async function finished(page: Page, played: number, stored: Record<string, string> = {}) {
  const made = await fx(at(played));
  await open(page, made, stored);
  return made;
}

/** Records the first `count` boards of round 5, leaving out `not`. */
const fill = (count: number, not: number[] = [], value: GameResult = 'whiteWins') => (made: Made) => {
  for (let board = 1; board <= count; board++) if (!not.includes(board)) made.set(5, board, value);
};

const kept = (page: Page) => page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!)[0]) as Promise<Tournament>;
const jumpBox = (page: Page) => entry(page).getByRole('textbox', { name: /跳转/ });
async function jumpTo(page: Page, text: string) {
  await page.keyboard.press('/');
  await jumpBox(page).fill(text);
  await page.keyboard.press('Enter');
}
const press = async (page: Page, keys: string[]) => { for (const key of keys) await page.keyboard.press(key); };
const done = (page: Page) => entry(page).getByRole('status').filter({ hasText: '已全部录入' });
const question = (page: Page) => page.getByRole('alertdialog');
const steps = (page: Page) => page.getByRole('dialog', { name: '撤销列表' }).locator('li > span');
const KEYS: Partial<Record<GameResult, string>> = { whiteWins: '1', draw: '2', blackWins: '3', whiteForfeitWin: '4', blackForfeitWin: '5', doubleForfeit: '6' };

test('S01-N01: the last result of a round brings the banner and its two buttons', async ({ page }) => {
  await ready(page, { prepare: fill(19) });
  await f7(page);
  await jumpTo(page, '20');
  await page.keyboard.press('2');
  await expect(done(page).locator('b')).toHaveText('第 5 轮已全部录入。');
  await expect(done(page).getByRole('button')).toHaveText(['看排名（F5）', '编排第 6 轮（F6）']);
});

test('S01-N02: pairing from the banner leaves the result window open (the S10 dialog does not exist yet)', async ({ page }) => {
  await ready(page, { prepare: fill(20) });
  await f7(page);
  await done(page).getByRole('button', { name: '编排第 6 轮（F6）' }).click();
  await confirmPair(page);
  await question(page).getByRole('button', { name: '直接编排' }).click();
  await expect(question(page)).toBeHidden();
  await expect(entry(page)).toBeVisible();
  await expect.poll(async () => (await kept(page)).rounds.length).toBe(6);
});

test('S01-N03: the list of steps reads back what each one changed', async ({ page }) => {
  await ready(page);
  await f7(page);
  await jumpTo(page, '12');
  await page.keyboard.press('2');
  await expect(result(page, 12)).toHaveText('½ – ½');
  await page.keyboard.press('Control+z');
  await expect(result(page, 12)).toHaveText('–');
  await entry(page).getByRole('button', { name: '撤销列表' }).click();
  await expect(steps(page).first()).toHaveText('第 5 轮第 12 台：（空） → ½ – ½');
  await page.keyboard.press('Escape');
  // Redone first: typed straight after the undo, board 12 would still be empty.
  await page.keyboard.press('Control+Shift+z');
  await expect(result(page, 12)).toHaveText('½ – ½');
  await jumpTo(page, '12');
  await page.keyboard.press('1');
  await expect(result(page, 12)).toHaveText('1 – 0');
  await entry(page).getByRole('button', { name: '撤销列表' }).click();
  await expect(steps(page).first()).toHaveText('第 5 轮第 12 台：½ – ½ → 1 – 0');
});

test('S01-N04: before pairing, a ranking not yet put out is offered once', async ({ page }) => {
  await ready(page, { prepare: fill(20) });
  await page.keyboard.press('F6');
  await confirmPair(page);
  await expect(question(page).locator('p')).toHaveText('编排第 6 轮后，第 5 轮的排名会变（未赛对局按 0 计）。要先打印或导出第 5 轮排名吗？');
  await expect(question(page).getByRole('button')).toHaveText(['先打印', '直接编排', '取消']);
  await question(page).getByRole('button', { name: '直接编排' }).click();
  await expect.poll(async () => (await kept(page)).rounds[5]?.boards.length).toBe(20);
  await page.keyboard.press('F6');
  await expect(question(page).locator('p')).toContainText('没有录入成绩');
});

test('S01-N05: the standings say that an adjourned game counts nothing yet', async ({ page }) => {
  const made = await ready(page, { prepare: (m) => { fill(20, [12])(m); m.set(5, 12, 'adjourned'); } });
  await page.keyboard.press('F5');
  await expect(page.getByText('含 1 局续赛，排名暂按续赛 0 分计算。')).toBeVisible();
  const now = made.send<Listed[]>('load', { all: made.saved() })[0];
  const before = made.send<Listed[]>('load', { all: [at(4)] })[0];
  const { white, black } = now.rounds[4].boards[11];
  for (const number of [white, black]) {
    const points = (rows: { number: number; points: number }[]) => rows.find((r) => r.number === number)!.points;
    expect(points(now.standings)).toBe(points(before.standings));
  }
});

test('S01-N06: an adjourned game keeps the round unfinished and is counted beside the progress', async ({ page }) => {
  await ready(page, { prepare: (m) => { fill(20, [12])(m); m.set(5, 12, 'adjourned'); } });
  await f7(page);
  await expect(progress(page)).toContainText('续赛 1 局待补录');
  await expect(done(page)).toHaveCount(0);
});

test('S01-N07: a blind check that agrees marks every board verified', async ({ page }) => {
  await finished(page, 5);
  const results = at(5).rounds[4].boards.map((b) => b.result!);
  await f7(page);
  await entry(page).getByRole('button', { name: '复核' }).click();
  for (const [i, value] of results.entries()) {
    await page.keyboard.press(KEYS[value]!);
    await expect(result(page, i + 1)).toContainText('✓');
    await expect(row(page, i + 1)).toHaveClass(/matched/);
  }
  await expect(entry(page).getByText('复核完成：20 台一致，0 台待处理。')).toBeVisible();
  await expect.poll(async () => (await kept(page)).rounds[4].boards.filter((b) => b.verified === true).length).toBe(20);
});

test('S01-N08: overwriting asks for the same key again', async ({ page }) => {
  await ready(page, { prepare: (m) => m.set(5, 2, 'whiteWins'), stored: { confirmOverwrite: '1' } });
  await f7(page);
  await jumpTo(page, '2');
  await page.keyboard.press('3');
  await expect(result(page, 2)).toHaveClass(/waiting/);
  await expect(row(page, 2).locator('.again')).toHaveText('再按一次 3 确认改为 0 – 1，Esc 取消');
  await expect(result(page, 2)).toHaveText('1 – 0');
  await page.keyboard.press('3');
  await expect(result(page, 2)).toHaveText('0 – 1');
  await expect(focused(page)).toHaveText('3');
});

test('S01-B01: an older round, complete again, offers the standings only', async ({ page }) => {
  await ready(page, { played: 5 });
  await f7(page);
  await entry(page).getByRole('button', { name: '第 5 轮', exact: true }).click();
  await entry(page).getByRole('button', { name: '第 4 轮', exact: true }).click();
  const old = (await result(page, 1).textContent())!;
  const was = at(5).rounds[3].boards[0].result!;
  await page.keyboard.press(was === 'draw' ? '1' : '2');
  await question(page).getByRole('button', { name: '修改' }).click();
  await jumpTo(page, '1');
  await page.keyboard.press(KEYS[was]!);
  if (await question(page).isVisible()) await question(page).getByRole('button', { name: '修改' }).click();
  await expect(result(page, 1)).toHaveText(old);
  await expect(done(page).getByRole('button')).toHaveText(['看排名（F5）']);
});

test('S01-B02: jumping to the last board works, one past it says there is none', async ({ page }) => {
  await ready(page);
  await f7(page);
  await jumpTo(page, '20');
  await expect(focused(page)).toHaveText('20');
  await expect(jumpBox(page)).toHaveCount(0);
  await jumpTo(page, '21');
  await expect(entry(page).locator('.jump .error')).toHaveText('第 5 轮没有第 21 台');
  await expect(jumpBox(page)).toBeVisible();
});

test('S01-B03: the player with the bye has no game to jump to', async ({ page }) => {
  const made = await fx('FX-03', { next: false });
  let all = made.send<Tournament[]>('load', { all: made.saved() });
  if (!all[0].rounds.length) all = made.send('pair', { index: 0 });
  const k = all[0].rounds[0].byes[0].player;
  await open(page, made);
  await f7(page);
  const before = await focused(page).textContent();
  await jumpTo(page, `#${k}`);
  await expect(entry(page).locator('.jump .error')).toHaveText(`${k} 号本轮没有对局（轮空）`);
  await expect(focused(page)).toHaveText(before!);
});

test('S01-B04: a name that matches many lists ten, walked with the arrows', async ({ page }) => {
  await ready(page);
  await f7(page);
  await page.keyboard.press('/');
  await jumpBox(page).fill('player');
  await page.keyboard.press('Enter');
  const found = entry(page).locator('.jump li');
  await expect(found).toHaveCount(10);
  for (const line of await found.allTextContents()) expect(line).toMatch(/^\d+ · Player\S* · Player\S*$/);
  const third = (await found.nth(2).textContent())!.split(' · ')[0];
  await press(page, ['ArrowDown', 'ArrowDown', 'Enter']);
  await expect(focused(page)).toHaveText(third);
});

for (const clears of [true, false]) {
  test(`S01-B05: 0 ${clears ? 'clears and moves on when the old habit is chosen' : 'only moves on otherwise'}`, async ({ page }) => {
    await ready(page, { prepare: (m) => m.set(5, 4, 'whiteWins') });
    if (clears) {
      await page.getByRole('button', { name: '软件设置' }).click();
      await page.getByRole('checkbox', { name: '0 键清空结果（旧版 Swiss-Manager 习惯）' }).check();
    }
    await f7(page);
    await jumpTo(page, '4');
    await page.keyboard.press('0');
    await expect(result(page, 4)).toHaveText(clears ? '–' : '1 – 0');
    await expect(focused(page)).toHaveText('5');
  });
}

test('S01-B06: the menu of 8 closes on Esc and changes nothing', async ({ page }) => {
  await ready(page);
  await f7(page);
  await jumpTo(page, '6');
  await page.keyboard.press('8');
  const menu = entry(page).getByRole('menu', { name: '结果' });
  await expect(menu.getByRole('button')).toHaveText(['1 = ½-0', '2 = 0-½', '3 = 0-0', 'Esc 取消']);
  await page.keyboard.press('Escape');
  await expect(menu).toHaveCount(0);
  await expect(result(page, 6)).toHaveText('–');
  await expect(focused(page)).toHaveText('6');
});

test('S01-B07: 8 then 3 records 0-0, which gives neither player a point', async ({ page }) => {
  const made = await ready(page);
  await f7(page);
  await jumpTo(page, '7');
  await press(page, ['8', '3']);
  await expect(result(page, 7)).toHaveText('0-0');
  await expect.poll(async () => (await kept(page)).rounds[4].boards[6].result ?? null).toBeNull();
  await page.keyboard.press('Escape');
  await expect.poll(async () => (await kept(page)).rounds[4].boards[6].result).toBe('zeroZero');
  const before = made.send<Listed[]>('load', { all: [at(4)] })[0].standings;
  const after = made.send<Listed[]>('load', { all: [await kept(page)] })[0];
  const { white, black } = (await kept(page)).rounds[4].boards[6];
  for (const number of [white, black]) {
    expect(after.standings.find((r) => r.number === number)!.points).toBe(before.find((r) => r.number === number)!.points);
  }
});

test('S01-E01: the mark of an unrated result explains itself', async ({ page }) => {
  await ready(page);
  await f7(page);
  await result(page, 3).click();
  await row(page, 3).locator('ul').getByRole('button', { name: '½ – ½ ⁿ' }).click();
  await expect(result(page, 3)).toHaveText('½ – ½ ⁿ');
  await expect(result(page, 3)).toHaveAttribute('title', '未满一步，不计等级分');
});

test('S01-E02: an adjourned game stops the TRF export and no file is made', async ({ page }) => {
  await ready(page, { prepare: (m) => { fill(20, [12])(m); m.set(5, 12, 'adjourned'); } });
  let downloads = 0;
  page.on('download', () => downloads++);
  await page.getByRole('tab', { name: '设置' }).click();
  await page.getByRole('button', { name: 'TRF16' }).click();
  await passChecks(page);
  await expect(page.getByRole('alert')).toHaveText('第 5 轮第 12 台还是续赛，请先录入最终结果再导出。');
  expect(downloads).toBe(0);
});

test('S01-E03: one past the last round says it has not been paired', async ({ page }) => {
  await finished(page, 5);
  await f7(page);
  await entry(page).getByRole('button', { name: '第 6 轮', exact: true }).click();
  await expect(entry(page).locator('.not-paired p')).toHaveText('第 6 轮还没有编排。');
  await expect(entry(page).locator('.not-paired button')).toHaveText('编排第 6 轮（F6）');
  await expect(entry(page).locator('.games')).toBeHidden();
});

test('S01-E04: with no round paired F7 opens nothing and says why', async ({ page }) => {
  const made = await fx(at(0));
  await open(page, made);
  await page.keyboard.press('F7');
  await expect(page.getByText('还没有编排任何轮次，请先编排第 1 轮（F6）。')).toBeVisible();
  await expect(entry(page)).toHaveCount(0);
});

/** FX-02@R5+: opens round `round` from the newest and changes its first board. */
async function changeOld(page: Page, round: number, sixth = 0) {
  await ready(page, { played: 5, prepare: (m) => { for (let b = 1; b <= sixth; b++) m.set(6, b, 'whiteWins'); } });
  await f7(page);
  for (let shown = 6; shown > round; shown--) await entry(page).getByRole('button', { name: `第 ${shown - 1} 轮`, exact: true }).click();
  await jumpTo(page, '1');
  const old = (await result(page, 1).textContent())!;
  await page.keyboard.press(at(5).rounds[round - 1].boards[0].result === 'draw' ? '1' : '2');
  await expect(question(page).locator('h2')).toHaveText(`修改第 ${round} 轮成绩`);
  return old;
}

test('S01-E05: changing the round before the paired one says the pairings stay; cancel keeps the result', async ({ page }) => {
  const old = await changeOld(page, 5);
  await expect(question(page).locator('p')).toHaveText('第 5 轮之后已编排第 6 轮。修改会进入排名；第 6 轮对阵不会自动重排，是否重排由你决定。确定修改吗？');
  await question(page).getByRole('button', { name: '取消' }).click();
  await expect(result(page, 1)).toHaveText(old);
});

test('S01-E06: with a result already in round 6 the change counts for round 7', async ({ page }) => {
  await changeOld(page, 5, 1);
  await expect(question(page).locator('p')).toHaveText('按 FIDE C.04.2 4.3，这个修改影响积分和排名，并用于第 7 轮编排；已编排的对阵不变。确定修改吗？');
});

test('S01-E07: two rounds back, nothing yet in round 6, the change counts for round 7', async ({ page }) => {
  await changeOld(page, 4);
  await expect(question(page).locator('p')).toHaveText('按 FIDE C.04.2 4.3，这个修改影响积分和排名，并用于第 7 轮编排；已编排的对阵不变。确定修改吗？');
});

test('S01-E08: an error found this late is corrected for the rating report only', async ({ page }) => {
  await changeOld(page, 3);
  await expect(question(page).locator('p')).toHaveText('按 FIDE C.04.2 4.3，这么晚发现的错误只在赛后为等级分上报修正。修改会改变当前积分和排名，已编排的对阵不变。确定修改吗？');
});

test('S01-E09: a result that could not be written is kept and written again by Ctrl+S', async ({ page }) => {
  await ready(page);
  await f7(page);
  await page.evaluate(() => Object.assign(window, { __WRITE_ERROR__: 'Input/output error' }));
  await page.keyboard.press('1');
  await expect(entry(page).getByRole('alert')).toHaveText('成绩没能保存到文件：Input/output error。请不要关闭程序，检查磁盘后按 Ctrl+S 重试。');
  await expect(result(page, 1)).toHaveText('1 – 0');
  await page.evaluate(() => { delete (window as { __WRITE_ERROR__?: string }).__WRITE_ERROR__; });
  await page.keyboard.press('Control+s');
  await expect(entry(page).getByRole('alert')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(entry(page)).toHaveCount(0);
  await page.reload();
  await page.getByRole('tab', { name: '对阵' }).click();
  await f7(page);
  await expect(result(page, 1)).toHaveText('1 – 0');
});

test('S01-E10: two results missing hold pairing back and lead to those two', async ({ page }) => {
  await ready(page, { prepare: fill(18) });
  await page.keyboard.press('F6');
  await expect(question(page).locator('p')).toHaveText('第 5 轮还有 2 局没有录入成绩，不能编排第 6 轮。');
  await expect(question(page).getByRole('button').filter({ hasText: /去录入|关闭/ })).toHaveText(['去录入（F7）', '关闭']);
  await expect(question(page).getByRole('button', { name: '继续编排' })).toBeDisabled();
  await question(page).getByRole('button', { name: '去录入（F7）' }).click();
  await expect(entry(page).locator('h2')).toHaveText('第 5 轮');
  await expect(entry(page).locator('.game:not(.head):not(.bye)')).toHaveCount(2);
});

test('S01-E11: an adjourned game lets the next round be paired, not the one after', async ({ page }) => {
  await ready(page, { prepare: (m) => { fill(20, [12])(m); m.set(5, 12, 'adjourned'); } });
  await page.keyboard.press('F6');
  await confirmPair(page);
  await question(page).getByRole('button', { name: '继续编排' }).click();
  await question(page).getByRole('button', { name: '直接编排' }).click();
  await expect.poll(async () => (await kept(page)).rounds.length).toBe(6);
  await f7(page);
  for (let board = 1; board <= 20; board++) {
    await page.keyboard.press('1');
    await expect(result(page, board)).toHaveText('1 – 0');
  }
  await page.keyboard.press('Escape');
  await expect(entry(page)).toHaveCount(0);
  await page.keyboard.press('F6');
  await expect(question(page).locator('p')).toHaveText('第 5 轮第 12 台还是续赛，请先录入最终结果，才能编排第 7 轮。');
});

/** Round 5 of FX-02 with board 12 recorded 1-0, checked blind up to a 2 there. */
async function clash(page: Page) {
  const made = await fx(at(5));
  made.set(5, 12, 'whiteWins');
  const results = made.send<Tournament[]>('load', { all: made.saved() })[0].rounds[4].boards.map((b) => b.result!);
  await open(page, made);
  await f7(page);
  await entry(page).getByRole('button', { name: '复核' }).click();
  for (let board = 1; board < 12; board++) {
    await page.keyboard.press(KEYS[results[board - 1]]!);
    await expect(result(page, board)).toContainText('✓');
  }
  await page.keyboard.press('2');
  await expect(question(page).locator('p')).toHaveText('第 12 台：原录 1 – 0，复核 ½ – ½。以哪个为准？');
  return results;
}

test('S01-E12: a disagreement locks the keys until it is answered, and may wait', async ({ page }) => {
  const results = await clash(page);
  await expect(question(page).getByRole('button')).toHaveText(['保留原录', '改为复核值', '稍后处理']);
  await page.keyboard.press('1');
  await expect(question(page)).toBeVisible();
  await question(page).getByRole('button', { name: '稍后处理' }).click();
  await expect(row(page, 12)).toHaveClass(/held/);
  for (let board = 13; board <= 20; board++) {
    await page.keyboard.press(KEYS[results[board - 1]]!);
    await expect(result(page, board)).toContainText('✓');
  }
  await expect(entry(page).getByText('复核完成：19 台一致，1 台待处理。')).toBeVisible();
});

test('S01-E13: taking the checked value records it, verified, as a step of its own', async ({ page }) => {
  await clash(page);
  await question(page).getByRole('button', { name: '改为复核值' }).click();
  await expect(result(page, 12)).toContainText('½ – ½');
  await expect.poll(async () => (await kept(page)).rounds[4].boards[11]).toMatchObject({ result: 'draw', verified: true });
  await entry(page).getByRole('button', { name: '撤销列表' }).click();
  await expect(steps(page).first()).toHaveText('第 5 轮第 12 台：1 – 0 → ½ – ½');
});

test('S01-N03: before anything has been done the list says there is nothing to take back', async ({ page }) => {
  await ready(page);
  await f7(page);
  await entry(page).getByRole('button', { name: '撤销列表' }).click();
  await expect(page.getByRole('dialog', { name: '撤销列表' }).getByText('还没有可撤销的操作。')).toBeVisible();
});

test('S01 T20: under 3/1/0 scoring keys 1, 2 and 4 give 3/0, 1/1 and 3/0, and the game not played moves no rating', async ({ page }) => {
  const made = await fx({ ...at(4), scoring: { win: 6, draw: 2, loss: 0 } } as unknown as Tournament, { next: true });
  const before = made.send<Listed[]>('list')[0]!.standings;
  await open(page, made);
  await f7(page);
  await press(page, ['1', '2', '4']);
  await expect.poll(async () => (await kept(page)).rounds[4]!.boards.slice(0, 3).map((b) => b.result)).toEqual(['whiteWins', 'draw', 'whiteForfeitWin']);
  const event = await kept(page) as Listed;
  made.send('load', { all: [event] });
  const [listed] = made.send<Listed[]>('list');
  const boards = event.rounds[4]!.boards.slice(0, 3);
  const points = (number: number) => listed!.standings.find((s) => s.number === number)!.points - before.find((s) => s.number === number)!.points;
  expect(boards.map((b) => [points(b.white), points(b.black)])).toEqual([[3, 0], [1, 1], [3, 0]]);
  const { changes } = made.send<{ changes: { number: number; rounds: { round: number; counted: boolean; change: number | null }[] }[] }>('post_report', { index: 0 });
  const gameOf = (number: number) => changes.find((c) => c.number === number)!.rounds.find((g) => g.round === 5)!;
  for (const number of [boards[2]!.white, boards[2]!.black]) expect([gameOf(number).counted, gameOf(number).change ?? 0]).toEqual([false, 0]);
  // The game played does move them.
  expect(gameOf(boards[0]!.white).change).not.toBe(0);
});
