// The checks before pairing (S06, section 2), on FX-02 with four players renamed.
import { expect, test, type Page } from '@playwright/test';
import type { GameResult, Tournament } from '../src/lib/api';
import { open, confirmPair } from './event';
import { at, fx, json } from './fx';

const NAMES = ['张三', '张珊', '王五', '李四'];
const [ZHANG, SHAN, WANG, LI] = [1, 2, 3, 4];
const ALWAYS = { showChecks: '1' };
const PRINTED = { 'standingsOutput:FX-02': '5' };

type Made = Awaited<ReturnType<typeof fx>>;
/** FX-02@Rk, changed as a case asks. */
function event(k: number, change: (t: Tournament) => void = () => {}): Tournament {
  const t = structuredClone(at(k));
  NAMES.forEach((name, i) => { t.players[i].name = name; });
  change(t);
  return t;
}
/** Everything a case needs is in the file; `F6` then runs the checks. */
async function start(page: Page, t: Tournament, { prepare, stored = {} }: { prepare?: (m: Made) => void; stored?: Record<string, string> } = {}) {
  const made = await fx(t);
  prepare?.(made);
  await open(page, made, stored);
  await page.keyboard.press('F6');
  await confirmPair(page);
}
const panel = (page: Page) => page.getByRole('alertdialog', { name: /^编排第 \d+ 轮前检查$/ });
const line = (page: Page, id: string) => panel(page).locator(`[data-check="${id}"]`);
const words = (page: Page, id: string) => line(page, id).locator('span').nth(1);
const go = (page: Page) => panel(page).getByRole('button', { name: '继续编排' });
const fix = (page: Page, id: string) => line(page, id).getByRole('button').click();
const rounds = (page: Page) => page.evaluate(() => JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!)[0].rounds.length as number);
const last = (t: Tournament) => t.rounds[t.rounds.length - 1];
const forfeit = (t: Tournament, number: number) => {
  const board = last(t).boards.find((b) => b.white === number || b.black === number)!;
  board.result = (board.white === number ? 'blackForfeitWin' : 'whiteForfeitWin') satisfies GameResult;
};
const missing = (count: number) => (t: Tournament) => last(t).boards.slice(0, count).forEach((b) => { b.result = null; });
const absent = (...numbers: number[]) => (t: Tournament) => numbers.forEach((n) => { t.players[n - 1].requested = { 6: 'zero' }; });

test('S06-T01 one game without a result holds the pairing back', async ({ page }) => {
  await start(page, event(5, missing(1)));
  await expect(words(page, 'missing_result')).toHaveText('第 5 轮还有 1 盘没有成绩。');
  await expect(line(page, 'missing_result')).toHaveAttribute('data-level', 'error');
  await expect(go(page)).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(panel(page)).toHaveCount(0);
  expect(await rounds(page)).toBe(5);
});

test('S06-E07 a starting number changed after round 2 is warned about', async ({ page }) => {
  await start(page, event(2), { prepare: (m) => { m.send('move_number', { index: 0, number: 3, to: 5, reason: '录错了', at: '2026-05-02T10:00:00Z' }); } });
  await expect(words(page, 'renumbered')).toHaveText('第 2 轮后改过起始编号，已记录。');
  await expect(line(page, 'renumbered')).toHaveAttribute('data-level', 'warn');
});

test('S06-T02 S06-B02 with nothing but notes the round is paired at once', async ({ page }) => {
  // The ranking has been put out, so S01 has no question of its own.
  await start(page, event(5), { stored: { ...PRINTED } });
  await expect.poll(() => rounds(page)).toBe(6);
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
});

test('S06-E01 three games missing lead to those three', async ({ page }) => {
  await start(page, event(5, missing(3)));
  await expect(words(page, 'missing_result')).toHaveText('第 5 轮还有 3 盘没有成绩。');
  await fix(page, 'missing_result');
  await expect(page.getByRole('dialog', { name: '录成绩' }).locator('.game:not(.head):not(.bye)')).toHaveCount(3);
});

test('S06-T03 S06-E02 an adjourned game is said to count as a draw', async ({ page }) => {
  await start(page, event(5, (t) => { last(t).boards[0].result = 'adjourned'; }), { stored: { ...PRINTED } });
  await expect(words(page, 'adjourned')).toHaveText('第 5 轮有 1 盘封盘，本轮编排按和棋处理（C.04.2 3.1）。');
  await expect(line(page, 'adjourned')).toHaveAttribute('data-level', 'warn');
  // Enter goes on when nothing stands in the way.
  await page.keyboard.press('Enter');
  await expect.poll(() => rounds(page)).toBe(6);
  // Passed over, and so in the log of the round (T10).
  await page.locator('details.change-log summary').click();
  await expect(page.locator('details.change-log li')).toContainText(['第 5 轮有 1 盘封盘']);
});

test('S06-E03 who lost by forfeit is asked about, with the way to the absences', async ({ page }) => {
  await start(page, event(5, (t) => forfeit(t, WANG)));
  await expect(words(page, 'unknown_absence')).toHaveText('王五上一轮弃权输，本轮是否还来？');
  await fix(page, 'unknown_absence');
  await expect(page.getByRole('dialog', { name: '缺席与请假' })).toContainText('王五');
});

test('S06-E03 nobody is asked about once the absence is entered', async ({ page }) => {
  await start(page, event(5, (t) => { forfeit(t, WANG); absent(WANG)(t); }), { stored: ALWAYS });
  await expect(words(page, 'known_absence')).toHaveText('本轮 1 人已标记不来，不参加编排。');
  await expect(line(page, 'unknown_absence')).toHaveCount(0);
});

test('S06-N01 S06-B01 four absences are counted, and 36 players need no bye', async ({ page }) => {
  await start(page, event(5, absent(10, 11, 12, 13)), { stored: ALWAYS });
  await expect(words(page, 'known_absence')).toHaveText('本轮 4 人已标记不来，不参加编排。');
  await expect(line(page, 'odd_players')).toHaveCount(0);
  await fix(page, 'known_absence');
  await expect(page.locator('main tbody tr')).toHaveCount(4);
  await page.getByRole('button', { name: /^只显示 4 人/ }).click();
  await expect(page.locator('main tbody tr')).toHaveCount(40);
});

test('S06-B01 all 40 playing: no line about a bye or absences', async ({ page }) => {
  await start(page, event(5), { stored: ALWAYS });
  await expect(panel(page)).toBeVisible();
  await expect(line(page, 'odd_players')).toHaveCount(0);
  await expect(line(page, 'known_absence')).toHaveCount(0);
});

for (const [worth, shown] of [['win', '1'], ['draw', '½']] as const) {
  test(`S06-N02 39 players: a bye worth ${shown}`, async ({ page }) => {
    await start(page, event(5, (t) => { absent(20)(t); t.byeRules = { ...t.byeRules, pabPoints: worth }; }), { stored: ALWAYS });
    await expect(words(page, 'odd_players')).toHaveText(`本轮 39 人参赛，会有 1 人轮空（得 ${shown} 分）。`);
  });
}

/** FX-03 after five rounds, with the byes given to the players of `byes`. */
async function byes(numbers: number[]) {
  const made = await fx('FX-03');
  for (let round = 1; round <= 5; round++) {
    const bye = numbers[round - 1];
    const others = Array.from({ length: 11 }, (_, i) => i + 1).filter((n) => n !== bye);
    const boards = others.slice(0, 5).map((white, i) => [white, others[5 + ((i + round) % 5)]]);
    made.send('pair_by_hand', { index: 0, boards, byes: [[bye, 'pairing']] });
    // Player 6 wins twice, so the lowest five are 7 to 11.
    boards.forEach(([, black], i) => made.set(round, i + 1, black === 6 && round < 3 ? 'blackWins' : 'whiteWins'));
  }
  return made;
}
for (const [numbers, times] of [[[7, 8, 9, 10, 11], 1], [[1, 8, 9, 10, 11], 0]] as const) {
  test(`S06-E04 the five lowest have ${times ? 'all' : 'not all'} had the bye`, async ({ page }) => {
    await open(page, await byes([...numbers]), ALWAYS);
    await page.keyboard.press('F6');
    await confirmPair(page);
    await expect(line(page, 'odd_players')).toHaveCount(1);
    await expect(line(page, 'pab_candidates')).toHaveCount(times);
    if (times) await expect(words(page, 'pab_candidates')).toHaveText('所有低分棋手都已轮空过，编排会放宽条件。');
  });
}

test('S06-T04 S06-E05 one FIDE ID on two players holds the pairing back', async ({ page }) => {
  await start(page, event(5, (t) => { t.players[ZHANG - 1].fideId = 99000001; t.players[SHAN - 1].fideId = 99000001; }));
  await expect(words(page, 'duplicate_fide')).toHaveText('张三和张珊的 FIDE ID 相同。');
  await expect(go(page)).toBeDisabled();
  await fix(page, 'duplicate_fide');
  await expect(page.locator('main tbody tr')).toHaveCount(2);
});

test('S06-E06 five without a rating are listed alone', async ({ page }) => {
  await start(page, event(5, (t) => [6, 7, 8, 9, 10].forEach((n) => { t.players[n - 1].rating = null; })));
  await expect(words(page, 'missing_rating_source')).toHaveText('5 人没有等级分，按 0 分排在最后。');
  await fix(page, 'missing_rating_source');
  await expect(page.locator('main tbody tr')).toHaveCount(5);
});

for (const [k, times] of [[4, 1], [2, 0]] as const) {
  test(`S06-N03 after round ${k} the starting numbers are ${times ? '' : 'not '}locked`, async ({ page }) => {
    await start(page, event(k), { stored: ALWAYS });
    await expect(line(page, 'unprinted_prev')).toHaveCount(1);
    await expect(line(page, 'tpn_locked')).toHaveCount(times);
    if (times) await expect(words(page, 'tpn_locked')).toHaveText('起始编号已锁定（C.04.2 2.3）。');
  });
}

test('S06-E08 a player forbidden to meet everyone has no opponent', async ({ page }) => {
  const others = Array.from({ length: 40 }, (_, i) => i + 1).filter((n) => n !== LI);
  await start(page, event(5, (t) => { t.desk.forbidden = others.map((n) => [Math.min(n, LI), Math.max(n, LI)]); }));
  await expect(words(page, 'forbidden_conflict')).toHaveText('按禁止配对，李四本轮可能无人可配。');
  await fix(page, 'forbidden_conflict');
  await expect(page.getByRole('tab', { name: '设置' })).toHaveAttribute('aria-selected', 'true');
});

test('S06-N04 pairings not printed are mentioned until they are', async ({ page }) => {
  await page.addInitScript(() => { window.print = () => {}; });
  await start(page, event(5), { stored: ALWAYS });
  await expect(words(page, 'unprinted_prev')).toHaveText('第 5 轮对阵还没打印或发布。');
  await fix(page, 'unprinted_prev');
  const center = page.locator('.print-center');
  await center.getByRole('button', { name: '打印', exact: true }).click();
  await expect(center).toHaveCount(0);
  await page.keyboard.press('F6');
  await confirmPair(page);
  await expect(panel(page)).toBeVisible();
  await expect(line(page, 'unprinted_prev')).toHaveCount(0);
});

test('S06 the panel starts on the first thing to put right, and the setting is off', async ({ page }) => {
  await start(page, event(5, missing(1)));
  await expect(line(page, 'missing_result').getByRole('button')).toBeFocused();
  expect(json('FX-02').players).toHaveLength(40);
  expect(await page.evaluate(() => localStorage.getItem('showChecks'))).toBeNull();
});
