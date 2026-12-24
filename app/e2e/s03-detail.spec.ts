// The 12-24 detail cases of tie-breaks and standings (S03), on FX-02.
import { expect, test, type Page } from '@playwright/test';
import type { TieBreak } from '../src/lib/api';
import { PRESETS, sameList } from '../src/lib/ties';
import { open } from './event';
import { at, fx, json, openFx } from './fx';

const tab = (page: Page, name: string) => page.getByRole('tab', { name }).click();
const picker = (page: Page) => page.locator('fieldset.ties');
const chosen = (page: Page) => picker(page).locator('.chosen li b');
const offer = (page: Page, code: string) => picker(page).locator(`.available button[data-code="${code}"]`);
const save = (page: Page) => page.getByRole('button', { name: '保存', exact: true }).click();
const asked = (page: Page) => page.getByRole('alertdialog');
const rows = (page: Page) => page.locator('tbody tr');
/** A column of the ranking, by its heading. */
async function column(page: Page, heading: string) {
  const at = (await page.locator('thead th').allTextContents()).findIndex((h) => h.trim().startsWith(heading));
  return (await rows(page).locator(`td:nth-child(${at + 1})`).allTextContents()).map((v) => v.trim());
}
const numbers = async (page: Page) => (await column(page, '#')).map(Number);
const spec = (code: string, modifier = 'NONE') => ({ code, modifier });
const FOOTBALL = { win: 6, draw: 2, loss: 0 };

const TIE_WARNING = '比赛已开始。修改破同分会改变已公布的排名，正式比赛的破同分应在赛前公布（FIDE C.07 第 2 条）。确定修改吗？';
const SCORING_WARNING = '修改计分制会重算所有积分和排名，之后的编排按新分值进行。';

type Saved = { tieBreaks: { code: string; modifier: string }[]; rounds: object[] };
/** The event as the page has saved it. */
const saved = (page: Page) => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as unknown[])[0]) as Promise<Saved>;
const codes = async (page: Page) => (await saved(page)).tieBreaks.map((s) => s.code);

/** FX-02@Rk with a list of tie-breaks. */
const tied = (k: number, ...list: object[]) => ({ ...at(k), tieBreaks: list }) as unknown as ReturnType<typeof at>;

test('S03-N01 an emptied list says how level players are placed', async ({ page }) => {
  await openFx(page, 'FX-02');
  await tab(page, '设置');
  await picker(page).getByRole('button', { name: '全部清空' }).click();
  await expect(picker(page).locator('.empty p')).toHaveText('还没有选破同分，同分者将按抽签或并列。');
});

test('S03-N03 the recommended list replaces the chosen one after a question', async ({ page }) => {
  await openFx(page, tied(0, spec('WIN'), spec('BH'), spec('BH', 'C1'), spec('SB'), spec('DE')));
  await tab(page, '设置');
  const before = await chosen(page).allTextContents();
  expect(before).toHaveLength(5);
  const recommended = picker(page).getByRole('button', { name: '恢复推荐' });
  await recommended.click();
  await expect(picker(page)).toContainText('用推荐方案替换当前 5 项破同分？');
  await page.getByRole('button', { name: '返回' }).last().click();
  await expect(chosen(page)).toHaveText(before);
  await recommended.click();
  await page.getByRole('button', { name: '替换', exact: true }).click();
  await save(page);
  const preset = PRESETS.find((p) => p.key === 'presetSwiss')!.list;
  await expect.poll(async () => sameList((await saved(page)).tieBreaks as TieBreak[], preset)).toBe(true);
});

test('S03-N04 the round being played is offered with its count', async ({ page }) => {
  const made = await fx(at(5), { next: true });
  for (let board = 1; board <= 12; board++) made.set(6, board, 'draw');
  await open(page, made);
  await tab(page, '排名');
  await expect(page.locator('select[name=after] option').last()).toHaveText('第 6 轮（进行中，已录 12/20）');
});

test('S03-B01 an eleventh tie-break cannot be added', async ({ page }) => {
  const ten = [spec('BH'), spec('BH', 'C1'), spec('BH', 'C2'), spec('BH', 'M1'), spec('BH', 'M2'), spec('SB'), spec('SB', 'C1'), spec('DE'), spec('WIN'), spec('WON')];
  await openFx(page, tied(0, ...ten));
  await tab(page, '设置');
  await expect(chosen(page)).toHaveCount(10);
  for (const add of await picker(page).locator('.available button[data-code]').all()) await expect(add).toBeDisabled();
  await expect(chosen(page)).toHaveCount(10);
  // With one taken out there is room again.
  await picker(page).getByRole('button', { name: '移除' }).click();
  await expect(offer(page, 'PS')).toBeEnabled();
});

test('S03-B03 points of 3-1-0 are shown as whole numbers', async ({ page }) => {
  const made = await fx({ ...json('FX-02'), scoring: FOOTBALL } as unknown as ReturnType<typeof at>, { next: true });
  for (let board = 1; board <= 20; board++) made.set(1, board, board <= 10 ? 'whiteWins' : board <= 15 ? 'draw' : 'blackWins');
  await open(page, made);
  await tab(page, '排名');
  const points = await column(page, '积分');
  expect(points).toEqual([...Array(15).fill('3'), ...Array(10).fill('1'), ...Array(15).fill('0')]);
});

test('S03-E01 S03-E02 a change of tie-breaks under way asks, then counts again', async ({ page }) => {
  await openFx(page, tied(1, spec('BH'), spec('SB'), spec('WIN')));
  await tab(page, '设置');
  await picker(page).locator('.chosen li').first().click();
  await picker(page).getByRole('button', { name: '移除' }).click();
  await save(page);
  await expect(asked(page)).toContainText(TIE_WARNING);
  await asked(page).getByRole('button', { name: '返回' }).click();
  expect(await codes(page)).toEqual(['BH', 'SB', 'WIN']);
  await save(page);
  await asked(page).getByRole('button', { name: '修改', exact: true }).click();
  await expect(asked(page)).toHaveCount(0);
  await expect.poll(() => codes(page)).toEqual(['SB', 'WIN']);
  await page.getByRole('button', { name: '撤销列表' }).click();
  await expect(page.getByRole('dialog', { name: '撤销列表' }).locator('li > span')).toHaveCount(1);
  await page.keyboard.press('Escape');
  // The table is the one the core makes of the new list.
  const [expected] = (await fx(tied(1, spec('SB'), spec('WIN')))).send('list') as unknown as { standings: { number: number }[] }[];
  await tab(page, '排名');
  expect(await numbers(page)).toEqual(expected.standings.map((s) => s.number));
});

test('S03-E03 a change of scoring asks, and leaves the pairings alone', async ({ page }) => {
  await openFx(page, at(3));
  const { rounds } = await saved(page);
  await tab(page, '设置');
  await page.locator('select[name=scoring]').selectOption({ label: '3 / 1 / 0' });
  await save(page);
  await expect(asked(page)).toContainText(SCORING_WARNING);
  await asked(page).getByRole('button', { name: '修改', exact: true }).click();
  await expect(asked(page)).toHaveCount(0);
  const [expected] = (await fx({ ...at(3), scoring: FOOTBALL } as unknown as ReturnType<typeof at>)).send('list') as unknown as { standings: { number: number; points: number }[] }[];
  expect((await saved(page)).rounds).toEqual(rounds);
  await tab(page, '排名');
  expect(await numbers(page)).toEqual(expected.standings.map((s) => s.number));
  expect(await column(page, '积分')).toEqual(expected.standings.map((s) => String(s.points)));
});

test('S03-E04 the same tie-break twice is refused', async ({ page }) => {
  await openFx(page, tied(0, spec('BH')));
  await tab(page, '设置');
  await offer(page, 'BH').click();
  await page.getByRole('dialog').getByLabel('全部计入').check();
  await page.getByRole('dialog').getByRole('button', { name: '确定' }).click();
  await expect(picker(page).getByRole('alert')).toHaveText('已选过完全相同的破同分');
  await expect(chosen(page)).toHaveText(['BH']);
});

test('S03-N02 the arbiter orders two level players by hand, and the file keeps it', async ({ page }) => {
  type Row = { number: number; tied: boolean; points: number; values: number[] };
  const [event] = (await fx(tied(9, spec('WIN')))).send('list') as unknown as { standings: Row[] }[];
  const level = (a: Row, b: Row) => a.points === b.points && a.values.join() === b.values.join();
  // Two who are level with each other and with nobody else.
  const first = event.standings.findIndex((r, i, all) => all[i + 1] && all.filter((o) => level(o, r)).length === 2 && level(r, all[i + 1]));
  expect(first).toBeGreaterThanOrEqual(0);
  const [ahead, behind] = [event.standings[first].number, event.standings[first + 1].number];
  await openFx(page, tied(9, spec('WIN'), spec('MANUAL')));
  for (const [number, place] of [[behind, 1], [ahead, 2]]) {
    await tab(page, '棋手');
    await page.locator('tbody tr').filter({ has: page.locator(`td:text-is("${number}")`) }).first().getByRole('button', { name: '编辑' }).click();
    await page.getByLabel('手工名次').fill(String(place));
    await save(page);
    await expect(page.locator('form.editor')).toHaveCount(0);
  }
  await page.reload();
  await tab(page, '排名');
  const order = await numbers(page);
  expect(order.indexOf(ahead)).toBe(order.indexOf(behind) + 1);
});
