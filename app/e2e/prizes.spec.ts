import { readFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';
import type { GameResult, Player, Tournament } from '../src/lib/api';
import type { Prize, PrizeTable } from '../src/lib/prizes';
import { loadCore } from '../src/lib/core';
import { open } from './event';
import { at, fx } from './fx';

// Prize money and prizes (spec S12): the cases seen on screen. Invented players only.

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));
type Saved = Tournament & Record<string, unknown>;

/** The shared FX-02@R9, ranked by Buchholz and dated, so that ages can be told. */
async function fx02() {
  const event = at(9) as Saved;
  event.tieBreaks = [{ code: 'BH', modifier: 'NONE' }];
  event.info.startDate = '2027-03-01';
  const { set, send } = await fx(event);
  return { set, saved: () => [event] as object[], event, standings: () => send<Tournament[]>('load', { all: [event] })[0].standings };
}

/** S12-N02's own event: FX-02's players, every result drawn from a seed. */
async function played(rounds: number, seed: number) {
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: [] });
  send('create', { name: 'T', system: 'swiss', rounds });
  send('add_players', { index: 0, text: Array.from({ length: 40 }, (_, i) => `Player${String(i + 1).padStart(2, '0')}, ${2400 - 20 * i}`).join('\n') });
  let r = BigInt(seed);
  let all: Tournament[] = [];
  for (let round = 0; round < rounds; round++) {
    all = send('pair', { index: 0 });
    for (let board = 0; board < all[0].rounds[round].boards.length; board++) {
      r = (r * 1103515245n + 12345n) % (1n << 31n);
      const result = (['whiteWins', 'draw', 'blackWins'] satisfies GameResult[])[Number((r >> 16n) % 3n)];
      all = send('set_result', { index: 0, round, board, result });
    }
  }
  const saved = send<Saved[]>('save');
  Object.assign(saved[0], { tieBreaks: [{ code: 'BH', modifier: 'NONE' }] });
  saved[0].info.startDate = '2027-03-01';
  saved[0].players.forEach((p: Player, i) => Object.assign(p, { birth: String(2000 + ((i + 1) % 15)), sex: i % 2 ? 'f' : 'm', federation: 'CHN' }));
  const standings = () => { send('load', { all: saved }); return send<Tournament[]>('load', { all: saved })[0].standings; };
  return { set: () => [] as Tournament[], saved: () => saved as object[], event: saved[0], standings };
}

const prize = (id: number, place: number, amount: number, category = 'overall'): Prize => ({ id, category, place, amount, label: '', nonCash: false });
const table = (prizes: Prize[], change: Partial<PrizeTable> = {}): PrizeTable => ({
  currency: 'CNY', splitMode: 'noSplit', hortShare: 0.5, onePrizePerPlayer: true, conflictRule: 'higherValue', roundTo: 1, prizes, ...change,
});

const tab = (page: Page, name: string) => page.getByRole('tab', { name }).click();
async function prizePage(page: Page) {
  await tab(page, '排名');
  await page.getByRole('button', { name: '奖金', exact: true }).click();
}

test('S12-N01 with no prizes set the page says so and offers to set them', async ({ page }) => {
  await open(page, await fx02());
  await prizePage(page);
  await expect(page.getByText('还没有设置奖金。')).toBeVisible();
  await page.getByRole('button', { name: '去设置' }).click();
  await expect(page.getByRole('tab', { name: '设置' })).toHaveAttribute('aria-selected', 'true');
  await expect(page.getByRole('group', { name: '奖金' }).getByRole('button', { name: '批量填写…' })).toBeVisible();
});

test('S12-N02 the level player without a prize is listed with the deciding Buchholz', async ({ page }) => {
  // The seed gives two neighbours on 5 points with Buchholz 29 and 28.5.
  const made = await played(7, 8);
  const rows = made.standings();
  const at = rows.findIndex((r, i) => r.points === 5 && r.values[0] === 29 && rows[i + 1]?.points === 5 && rows[i + 1].values[0] === 28.5);
  expect(at).toBeGreaterThanOrEqual(0);
  const pair = rows.slice(at, at + 2);
  made.event.players[pair[0].number - 1].name = '王五';
  made.event.players[pair[1].number - 1].name = '李四';
  made.event.prizeTable = table(Array.from({ length: pair[0].rank }, (_, i) => prize(i + 1, i + 1, 100)));
  await open(page, made);
  await prizePage(page);
  await expect(page.getByText('李四 5 分，Buchholz 28.5，低于王五的 29.0', { exact: true })).toBeVisible();
});

test('S12-E01 players without a year of birth are counted out of the U12 prize, and the page says how many', async ({ page }) => {
  const made = await fx02();
  const rows = made.standings();
  const players = made.event.players;
  // The first three have no year of birth; the next two are under twelve.
  rows.slice(0, 3).forEach((r) => { players[r.number - 1].birth = ''; });
  rows.slice(3, 5).forEach((r) => { players[r.number - 1].birth = '2017'; });
  made.event.prizeTable = table([prize(1, 1, 200, 'age:U12'), prize(2, 2, 100, 'age:U12')]);
  await open(page, made);
  await prizePage(page);
  await expect(page.getByText('3 人没有出生年，未参加年龄组奖项')).toBeVisible();
  await expect(page.getByText('第 9 轮后（最终） · 分配方式：不均分')).toBeVisible();
  const list = page.locator('section table');
  await expect(list.getByRole('cell', { name: 'U12第 1' })).toBeVisible();
  for (const r of rows.slice(0, 3)) await expect(list.getByRole('cell', { name: players[r.number - 1].name, exact: true })).toHaveCount(0);
  await expect(list.getByRole('cell', { name: players[rows[3].number - 1].name, exact: true })).toBeVisible();
});

test('S12 the places filled at once are saved and show on the prize list, with their working', async ({ page }) => {
  await open(page, await fx02());
  await tab(page, '设置');
  const group = page.getByRole('group', { name: '奖金' });
  await group.getByRole('radio', { name: '霍特制' }).check();
  await group.getByRole('button', { name: '批量填写…' }).click();
  await group.getByRole('textbox', { name: '批量填写…' }).fill('1-10: 8000 5000 3000 2000 1500 1000 800 600 500 400');
  await group.getByRole('textbox', { name: '批量填写…' }).press('Enter');
  await expect(group.getByRole('textbox', { name: /^金额 / })).toHaveCount(10);
  await expect(group.getByRole('textbox', { name: '金额 10' })).toHaveValue('400');
  await expect(group.getByText('合计 22800 CNY（全部类别 22800）')).toBeVisible();
  await page.getByRole('button', { name: '保存' }).click();
  await prizePage(page);
  await expect(page.getByText('第 9 轮后（最终） · 分配方式：霍特制 50%')).toBeVisible();
  const list = page.locator('section table');
  // Three share first to third on 7 points: half of 8000, and a third of half of 16000.
  await expect(list.getByRole('cell', { name: '总排名第 1–3', exact: true })).toHaveCount(3);
  await expect(list.getByRole('cell', { name: '6666', exact: true })).toBeVisible();
  // A click on the note opens the whole reckoning.
  await list.locator('button.value').first().click();
  await expect(page.locator('.derivation')).toContainText('总排名第 1–3，名次奖金 8000 + 5000 + 3000 = 16000，3 人同分');
  const [file] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: '导出 Excel' }).click()]);
  expect(file.suggestedFilename()).toBe('FX-02 奖金表.xlsx');
});

test('S12 T-C-81 a player set aside is marked, and the prize goes to the next', async ({ page }) => {
  const made = await fx02();
  const rows = made.standings();
  const name = (i: number) => made.event.players[rows[i].number - 1].name;
  made.event.prizeTable = table([prize(1, 1, 300), prize(2, 2, 200)]);
  await open(page, made);
  await tab(page, '设置');
  const group = page.getByRole('group', { name: '奖金' });
  await group.getByRole('button', { name: '选择…' }).click();
  const dialog = page.getByRole('dialog', { name: '不参与奖金的选手' });
  await dialog.getByRole('checkbox', { name: name(1) }).check();
  await dialog.getByRole('button', { name: '返回' }).click();
  await page.getByRole('button', { name: '保存' }).click();
  await prizePage(page);
  const line = (who: string) => page.locator('section table tr').filter({ has: page.getByRole('cell', { name: who, exact: true }) });
  await expect(line(name(1))).toContainText('不参与');
  await expect(line(name(2)).getByRole('cell', { name: '200', exact: true })).toBeVisible();
});

test('S12 in the prize rows Enter goes to the next row and Esc takes typing back', async ({ page }) => {
  const made = await fx02();
  made.event.prizeTable = table([prize(1, 1, 300), prize(2, 2, 200)]);
  await open(page, made);
  await tab(page, '设置');
  const group = page.getByRole('group', { name: '奖金' });
  const amount = (row: number) => group.getByRole('textbox', { name: `金额 ${row}`, exact: true });
  await amount(1).click();
  await amount(1).press('ControlOrMeta+a');
  await amount(1).pressSequentially('350.5');
  await amount(1).press('Enter');
  await expect(amount(2)).toBeFocused();
  await amount(2).press('End');
  await amount(2).pressSequentially('9');
  await expect(amount(2)).toHaveValue('2009');
  await amount(2).press('Escape');
  await expect(amount(2)).toHaveValue('200');
  await expect(amount(1)).toHaveValue('350.5');
  // From the last row, Enter adds one.
  await amount(2).press('Enter');
  await expect(amount(3)).toBeFocused();
});

test('S12 the prize table and the prize audit are lists of the print window', async ({ page }) => {
  const made = await fx02();
  made.event.prizeTable = table([prize(1, 1, 300)]);
  await open(page, made);
  await prizePage(page);
  await page.getByRole('button', { name: '打印', exact: true }).click();
  const center = page.getByRole('dialog', { name: '打印与导出' });
  const sheet = center.frameLocator('iframe');
  await expect(sheet.locator('section[data-list="prizeList"]')).toContainText('总排名第 1');
  await center.getByLabel('列表', { exact: true }).selectOption('prizeAudit');
  await expect(sheet.locator('section[data-list="prizeAudit"]')).toContainText('分配方式：不均分');
});
